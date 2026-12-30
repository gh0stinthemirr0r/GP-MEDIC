use crate::gp::log_parser::parse_gp_log_line_at;
use crate::models::log_entry::{LogEntry, LogSource};
use crate::services::event_bus::EventBus;
use crate::services::log_ring_buffer::LogRingBuffer;
use crate::services::session_recorder::SessionRecorder;
use chrono::{DateTime, Utc};
use notify::{Config, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf, Prefix};
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use tokio::sync::mpsc;

const MAX_RING_BUFFER_SIZE: usize = 10_000;
const STARTUP_BYTES: u64 = 512 * 1024;
const READ_BYTES: u64 = 128 * 1024;
const LINE_BYTES: usize = 16 * 1024;
const BATCH_LINES: usize = 256;
const SIGNATURE_BYTES: usize = 32;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogFileStatus {
    pub path: String,
    pub exists: bool,
    pub size_bytes: Option<u64>,
    pub source: String,
    pub error: Option<String>,
}

// https://knowledgebase.paloaltonetworks.com/KCSArticleDetail?id=kA10g000000ClUkCAK
// Watch paths even when the client has not created its directory yet. Avoid
// connecting to UNC share paths or falling back to the process working directory.
fn gp_log_paths() -> Vec<(PathBuf, LogSource)> {
    use LogSource::*;
    let mut paths = Vec::new();
    let mut add = |root: &str, parent: &str, names: &[(&str, LogSource)]| {
        let Some(base) = std::env::var_os(root).map(PathBuf::from) else {
            return;
        };
        if !base.is_absolute()
            || !matches!(base.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_)))
        {
            return;
        }
        for (name, source) in names {
            paths.push((base.join(parent).join(name), source.clone()));
        }
    };
    for root in ["ProgramFiles", "ProgramData"] {
        add(
            root,
            r"Palo Alto Networks\GlobalProtect",
            &[
                ("PanGPS.log", PanGPS),
                ("PanGPHip.log", PanGPHip),
                ("PanGPA.log", PanGPA),
            ],
        );
    }
    for parent in [
        r"Palo Alto Networks\GlobalProtect",
        r"PaloAltoNetworks\GlobalProtect",
    ] {
        add("LOCALAPPDATA", parent, &[("PanGPA.log", PanGPA)]);
    }
    add(
        "LOCALAPPDATA",
        r"Packages\PaloAltoNetworks.GlobalProtect_rn9aeerfb38dg\LocalState\DiagOutputDir",
        &[("PanGPS.log", PanGPS)],
    );
    paths
}

/// State belongs to a single file generation. The short suffix preceding the
/// cursor also catches truncate-and-refill at the same size between events.
#[derive(Default)]
struct Cursor {
    created: Option<SystemTime>,
    offset: u64,
    signature: Vec<u8>,
    pending: Vec<u8>,
    truncated: bool,
    discard: bool,
    // One-based within the observed tail, never a byte offset.
    line: u64,
}

impl Cursor {
    fn matches(&self, file: &mut File) -> io::Result<bool> {
        if self.signature.is_empty() {
            return Ok(true);
        }
        let bytes = self.signature.len();
        let mut check = [0; SIGNATURE_BYTES];
        file.seek(SeekFrom::Start(self.offset - bytes as u64))?;
        file.read_exact(&mut check[..bytes])?;
        Ok(check[..bytes] == self.signature)
    }

    /// Read up to a fixed snapshot boundary. Only advance for bytes consumed.
    /// Returns true if there is additional work ready without waiting for a notification.
    fn drain(
        &mut self,
        path: &Path,
        source: &LogSource,
        startup: bool,
        batch: &mut Vec<LogEntry>,
    ) -> io::Result<bool> {
        let mut file = match File::open(path) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                *self = Self::default();
                return Ok(false);
            }
            Err(e) => return Err(e),
        };
        let meta = file.metadata()?;
        let len = meta.len();
        let created = meta.created().ok();
        if self.created != created || len < self.offset || !self.matches(&mut file)? {
            *self = Self {
                created,
                ..Self::default()
            };
        }
        if len == self.offset {
            return Ok(false);
        }
        let modified = DateTime::<Utc>::from(meta.modified()?);
        let start = if startup {
            len.saturating_sub(STARTUP_BYTES)
        } else {
            self.offset
        };
        file.seek(SeekFrom::Start(start))?;
        let size = if startup {
            len - start
        } else {
            (len - start).min(READ_BYTES)
        };
        let mut bytes = Vec::with_capacity(size as usize);
        file.take(size).read_to_end(&mut bytes)?;
        if bytes.is_empty() {
            return Ok(false);
        }

        let mut consumed = 0;
        if startup {
            self.offset = start;
            // Find the last N complete lines without parsing the entire log.
            let boundary = bytes
                .iter()
                .enumerate()
                .rev()
                .filter(|(_, b)| **b == b'\n')
                .nth(BATCH_LINES);
            if let Some((index, _)) = boundary {
                consumed = index + 1;
            } else {
                self.discard = start > 0;
            }
        }
        let mut lines = 0;
        for fragment in bytes[consumed..].split_inclusive(|b| *b == b'\n') {
            consumed += fragment.len();
            let complete = fragment.ends_with(b"\n");
            if self.discard {
                self.discard = !complete;
                continue;
            }
            let content = fragment.strip_suffix(b"\n").unwrap_or(fragment);
            let keep = (LINE_BYTES - self.pending.len()).min(content.len());
            self.pending.extend_from_slice(&content[..keep]);
            self.truncated |= keep < content.len();
            if !complete {
                continue;
            }
            self.line += 1;
            if self.truncated {
                self.pending.extend_from_slice(b" [truncated]");
            }
            let line = String::from_utf8_lossy(&self.pending);
            if let Some(entry) = parse_gp_log_line_at(&line, source.clone(), self.line, modified) {
                batch.push(entry);
            }
            self.pending.clear();
            self.truncated = false;
            lines += 1;
            if lines >= BATCH_LINES && !startup {
                break;
            }
        }
        self.offset += consumed as u64;
        self.signature
            .extend_from_slice(&bytes[consumed.saturating_sub(SIGNATURE_BYTES)..consumed]);
        self.signature
            .drain(..self.signature.len().saturating_sub(SIGNATURE_BYTES));
        Ok(self.offset < len)
    }
}

struct Input {
    path: PathBuf,
    source: LogSource,
    cursor: Cursor,
    error: Option<String>,
}

fn read_inputs(mut inputs: Vec<Input>, startup: bool) -> (Vec<Input>, Vec<LogEntry>, bool) {
    let mut entries = Vec::new();
    let mut more = false;
    for input in &mut inputs {
        match input
            .cursor
            .drain(&input.path, &input.source, startup, &mut entries)
        {
            Ok(pending) => {
                more |= pending;
                input.error = None;
            }
            Err(error) => {
                let message = error.to_string();
                if input.error.as_ref() != Some(&message) {
                    tracing::warn!(source = %input.source, %error, "Unable to read GP log");
                }
                input.error = Some(message);
            }
        }
    }
    entries.sort_by_key(|entry| entry.timestamp);
    (inputs, entries, more)
}

/// Notifications are hints. A single pending wakeup suffices, and periodic
/// reconciliation covers dropped events, rotated files and new installations.
fn watch_directories(inputs: &[Input], tx: mpsc::Sender<()>) -> notify::Result<RecommendedWatcher> {
    let mut watcher = RecommendedWatcher::new(
        move |event: Result<notify::Event, notify::Error>| {
            if !matches!(
                event,
                Ok(notify::Event {
                    kind: EventKind::Access(_),
                    ..
                })
            ) {
                let _ = tx.try_send(());
            }
        },
        Config::default(),
    )?;
    let dirs: std::collections::BTreeSet<_> = inputs
        .iter()
        .filter_map(|input| input.path.parent())
        .collect();
    for dir in dirs {
        if dir.is_dir() {
            if let Err(error) = watcher.watch(dir, RecursiveMode::NonRecursive) {
                tracing::warn!(%error, "GP log notifications unavailable, using polling");
            }
        }
    }
    Ok(watcher)
}

pub struct LogWatcher {
    event_bus: EventBus,
    buffer: RwLock<LogRingBuffer>,
    session_recorder: Arc<SessionRecorder>,
    errors: RwLock<std::collections::BTreeMap<PathBuf, String>>,
}

impl LogWatcher {
    pub fn new(event_bus: EventBus, session_recorder: Arc<SessionRecorder>) -> Self {
        Self {
            event_bus,
            buffer: RwLock::new(LogRingBuffer::new(MAX_RING_BUFFER_SIZE)),
            session_recorder,
            errors: RwLock::new(Default::default()),
        }
    }

    pub async fn start(&self) {
        let mut inputs: Vec<_> = gp_log_paths()
            .into_iter()
            .map(|(path, source)| Input {
                path,
                source,
                cursor: Cursor::default(),
                error: None,
            })
            .collect();
        let (tx, mut rx) = mpsc::channel(1);
        let _watcher = watch_directories(&inputs, tx.clone()).map_err(|error| {
            tracing::warn!(%error, "GP log notifications unavailable, using polling");
        });
        let mut startup = true;
        loop {
            let Ok((updated, entries, more)) =
                tokio::task::spawn_blocking(move || read_inputs(inputs, startup)).await
            else {
                tracing::error!("GP log reader stopped unexpectedly");
                return;
            };
            inputs = updated;
            *self.errors.write() = inputs
                .iter()
                .filter_map(|i| i.error.as_ref().map(|e| (i.path.clone(), e.clone())))
                .collect();
            for batch in entries.chunks(128) {
                {
                    let mut buffer = self.buffer.write();
                    for entry in batch {
                        buffer.push(entry.clone());
                    }
                }
                if batch.len() == 1 {
                    self.event_bus.emit_log_entry(&batch[0]);
                } else {
                    self.event_bus.emit_log_batch(batch);
                }
                // Do not mix historical startup tails into an active session.
                if !startup {
                    self.session_recorder.record_log_entries(batch).await;
                }
            }
            startup = false;
            if !more {
                tokio::select! {
                    Some(()) = rx.recv() => tokio::time::sleep(Duration::from_millis(80)).await,
                    _ = tokio::time::sleep(Duration::from_secs(3)) => (),
                }
            }
        }
    }

    pub fn get_recent(&self, count: usize) -> Vec<LogEntry> {
        self.buffer.read().search(|_| true, count)
    }

    pub fn get_log_file_status(&self) -> Vec<LogFileStatus> {
        let errors = self.errors.read();
        gp_log_paths()
            .into_iter()
            .map(|(path, source)| {
                let metadata = path.metadata();
                let error = errors.get(&path).cloned().or_else(|| {
                    metadata
                        .as_ref()
                        .err()
                        .filter(|e| e.kind() != io::ErrorKind::NotFound)
                        .map(ToString::to_string)
                });
                LogFileStatus {
                    path: path.display().to_string(),
                    exists: metadata.is_ok(),
                    size_bytes: metadata.ok().map(|m| m.len()),
                    source: source.to_string(),
                    error,
                }
            })
            .collect()
    }

    pub fn search(&self, query: &str, max_results: usize) -> Vec<LogEntry> {
        let query = query.to_lowercase();
        self.buffer
            .read()
            .search(|e| e.raw_line.to_lowercase().contains(&query), max_results)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            Self(std::env::temp_dir().join(format!("gp-medic-{}.log", uuid::Uuid::new_v4())))
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    #[test]
    fn reader_handles_split_writes_and_equal_size_rotation() {
        let path = Fixture::new();
        let mut cursor = Cursor::default();
        let mut batch = vec![];
        std::fs::write(&path.0, b"first\npart").unwrap();
        cursor
            .drain(&path.0, &LogSource::PanGPS, true, &mut batch)
            .unwrap();
        assert_eq!(batch.len(), 1);
        File::options()
            .append(true)
            .open(&path.0)
            .unwrap()
            .write_all(b"ial\n")
            .unwrap();
        cursor
            .drain(&path.0, &LogSource::PanGPS, false, &mut batch)
            .unwrap();
        cursor
            .drain(&path.0, &LogSource::PanGPS, false, &mut batch)
            .unwrap();
        assert_eq!(batch.len(), 2);
        assert_eq!(batch[1].message, "partial");
        assert_eq!(batch[1].line_number, 2);
        std::fs::write(&path.0, b"equal\nreplace\n").unwrap();
        cursor
            .drain(&path.0, &LogSource::PanGPS, false, &mut batch)
            .unwrap();
        assert_eq!(batch[2].message, "equal");
        assert_eq!(batch[3].line_number, 2);
    }

    #[test]
    fn startup_tail_and_bursts_are_bounded() {
        let path = Fixture::new();
        std::fs::write(&path.0, "hello\n".repeat(BATCH_LINES * 3)).unwrap();
        let mut cursor = Cursor::default();
        let mut batch = vec![];
        assert!(!cursor
            .drain(&path.0, &LogSource::PanGPA, true, &mut batch)
            .unwrap());
        assert_eq!(batch.len(), BATCH_LINES);
        let mut file = File::options().append(true).open(&path.0).unwrap();
        writeln!(file, "{}", "x".repeat(LINE_BYTES + 1)).unwrap();
        file.write_all("new\n".repeat(BATCH_LINES).as_bytes())
            .unwrap();
        assert!(cursor
            .drain(&path.0, &LogSource::PanGPA, false, &mut batch)
            .unwrap());
        assert_eq!(batch.len(), 2 * BATCH_LINES);
        assert!(batch[BATCH_LINES].message.ends_with("[truncated]"));
        assert!(!cursor
            .drain(&path.0, &LogSource::PanGPA, false, &mut batch)
            .unwrap());
        assert_eq!(batch.len(), 2 * BATCH_LINES + 1);
    }
}
