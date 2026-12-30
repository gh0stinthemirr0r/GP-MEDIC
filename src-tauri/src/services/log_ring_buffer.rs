use crate::models::log_entry::LogEntry;
use std::collections::VecDeque;

/// Bound the number of entries and the raw/message string bytes. A debug dump
/// containing long XML lines must not pin hundreds of MiB in the viewer.
const MAX_TEXT_BYTES: usize = 16 * 1024 * 1024;

pub struct LogRingBuffer {
    buffer: VecDeque<LogEntry>,
    text_bytes: usize,
    capacity: usize,
}

impl LogRingBuffer {
    pub fn new(capacity: usize) -> Self {
        Self {
            buffer: VecDeque::new(),
            text_bytes: 0,
            capacity,
        }
    }

    pub fn push(&mut self, entry: LogEntry) {
        let bytes = entry.raw_line.len() + entry.message.len();
        if self.capacity == 0 || bytes > MAX_TEXT_BYTES {
            return;
        }
        while self.len() >= self.capacity || self.text_bytes + bytes > MAX_TEXT_BYTES {
            if let Some(old) = self.buffer.pop_front() {
                self.text_bytes -= old.raw_line.len() + old.message.len();
            }
        }
        self.text_bytes += bytes;
        self.buffer.push_back(entry);
    }

    pub fn len(&self) -> usize {
        self.buffer.len()
    }

    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }

    /// Iterate over the most recent `count` entries, oldest first.
    pub fn iter_recent(&self, count: usize) -> Vec<&LogEntry> {
        self.buffer
            .iter()
            .skip(self.len().saturating_sub(count))
            .collect()
    }

    /// Iterate over all entries, oldest first.
    pub fn iter_all(&self) -> Vec<&LogEntry> {
        self.iter_recent(self.len())
    }

    /// Search entries by predicate, returning up to `max_results`, most recent first.
    pub fn search<F>(&self, predicate: F, max_results: usize) -> Vec<LogEntry>
    where
        F: Fn(&LogEntry) -> bool,
    {
        self.buffer
            .iter()
            .rev()
            .filter(|entry| predicate(entry))
            .take(max_results)
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::log_entry::{LogEntry, LogMetadata, LogSeverity, LogSource};
    use chrono::Utc;
    use uuid::Uuid;

    fn make_entry(msg: &str) -> LogEntry {
        LogEntry {
            id: Uuid::new_v4(),
            timestamp: Utc::now(),
            source: LogSource::PanGPA,
            severity: LogSeverity::Info,
            message: msg.to_string(),
            raw_line: msg.to_string(),
            metadata: LogMetadata {
                ip_addresses: vec![],
                error_codes: vec![],
                component: None,
                pid: None,
                tid: None,
            },
            line_number: 0,
        }
    }

    #[test]
    fn zero_capacity_and_limit_are_safe() {
        let mut buf = LogRingBuffer::new(0);
        buf.push(make_entry("ignored"));
        assert!(buf.is_empty());
        let mut buf = LogRingBuffer::new(3);
        buf.push(make_entry("a"));
        assert!(buf.search(|_| true, 0).is_empty());
    }

    #[test]
    fn test_push_and_len() {
        let mut buf = LogRingBuffer::new(5);
        assert_eq!(buf.len(), 0);
        buf.push(make_entry("a"));
        buf.push(make_entry("b"));
        assert_eq!(buf.len(), 2);
    }

    #[test]
    fn test_overflow_wraps() {
        let mut buf = LogRingBuffer::new(3);
        buf.push(make_entry("a"));
        buf.push(make_entry("b"));
        buf.push(make_entry("c"));
        buf.push(make_entry("d")); // overwrites "a"
        assert_eq!(buf.len(), 3);

        let recent: Vec<String> = buf
            .iter_recent(3)
            .iter()
            .map(|e| e.message.clone())
            .collect();
        assert_eq!(recent, vec!["b", "c", "d"]);
    }

    #[test]
    fn test_iter_recent_partial() {
        let mut buf = LogRingBuffer::new(10);
        for i in 0..5 {
            buf.push(make_entry(&format!("msg{}", i)));
        }
        let recent: Vec<String> = buf
            .iter_recent(3)
            .iter()
            .map(|e| e.message.clone())
            .collect();
        assert_eq!(recent, vec!["msg2", "msg3", "msg4"]);
    }

    #[test]
    fn test_search() {
        let mut buf = LogRingBuffer::new(10);
        buf.push(make_entry("hello world"));
        buf.push(make_entry("foo bar"));
        buf.push(make_entry("hello again"));

        let results = buf.search(|e| e.message.contains("hello"), 10);
        assert_eq!(results.len(), 2);
        // Most recent first
        assert_eq!(results[0].message, "hello again");
        assert_eq!(results[1].message, "hello world");
    }
}
