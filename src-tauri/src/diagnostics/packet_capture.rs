//! A capture is owned by a single named Windows trace session. The small
//! watchdog outlives the webview and stops that session if the app exits.
use super::probe;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::{Child, Command},
    sync::Mutex,
    time::timeout,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CaptureConfig {
    pub max_size_mb: u32,
    pub max_duration_secs: u32,
    pub scenario: CaptureScenario,
    pub extra_providers: Vec<String>,
    pub interface_filter: Option<String>,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CaptureScenario {
    InternetClient,
    VpnDiagnostic,
    NetConnection,
    FullDiagnostic,
}

impl CaptureScenario {
    fn as_netsh_arg(&self) -> &str {
        match self {
            Self::InternetClient => "InternetClient",
            Self::VpnDiagnostic => "WFP-IPsec",
            Self::NetConnection => "NetConnection",
            Self::FullDiagnostic => "InternetClient,NetConnection,WFP-IPsec",
        }
    }
}

impl Default for CaptureConfig {
    fn default() -> Self {
        Self {
            max_size_mb: 100,
            max_duration_secs: 120,
            scenario: CaptureScenario::InternetClient,
            extra_providers: vec![],
            interface_filter: None,
            label: "capture".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaptureResult {
    pub label: String,
    pub etl_path: String,
    pub cab_path: Option<String>,
    pub duration_secs: u64,
    pub file_size_bytes: u64,
    pub started_at: String,
    pub completed_at: String,
    pub vpn_state_during: String,
}

struct Capture {
    child: Child,
    label: String,
    path: PathBuf,
    start: DateTime<Utc>,
    timer: Instant,
    seconds: u64,
}

static CAPTURE: Mutex<Option<Capture>> = Mutex::const_new(None);

fn validate(config: &CaptureConfig) -> Result<(), String> {
    if !(1..=600).contains(&config.max_duration_secs) || !(1..=512).contains(&config.max_size_mb) {
        return Err("Choose a 1–600 second capture up to 512 MB.".into());
    }
    if !config.extra_providers.is_empty() {
        return Err("Only the predefined Windows diagnostic scenarios are supported.".into());
    }
    if config.interface_filter.as_ref().is_some_and(|name| {
        name.len() > 128 || name.starts_with('!') || name.chars().any(char::is_control)
    }) {
        return Err("Choose one valid network interface.".into());
    }
    if config.label.len() > 100 || config.label.chars().any(char::is_control) {
        return Err("Choose a short capture label.".into());
    }
    Ok(())
}

fn directory() -> PathBuf {
    std::env::temp_dir().join("gp-medic-captures")
}

pub async fn start_capture(config: &CaptureConfig) -> Result<String, String> {
    validate(config)?;
    let mut slot = CAPTURE.lock().await;
    if let Some(active) = slot.as_mut() {
        if active
            .child
            .try_wait()
            .map_err(|e| e.to_string())?
            .is_none()
        {
            return Err("A GP/MEDIC capture is already running.".into());
        }
    }

    let root = directory();
    tokio::fs::create_dir_all(&root)
        .await
        .map_err(|e| e.to_string())?;
    let session = format!("GP-Medic-{}", uuid::Uuid::new_v4());
    let path = root.join(format!("{session}.etl"));
    let exe = PathBuf::from(std::env::var_os("SystemRoot").ok_or("Windows unavailable.")?)
        .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let mut cmd = Command::new(exe);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    let mut child = cmd
        .args([
            "-NonInteractive",
            "-NoProfile",
            "-Command",
            include_str!("capture.ps1"),
        ])
        .env("GP_PARENT", std::process::id().to_string())
        .env("GP_SESSION", &session)
        .env("GP_ETL", &path)
        .env("GP_MB", config.max_size_mb.to_string())
        .env("GP_DURATION", config.max_duration_secs.to_string())
        .env("GP_SCENARIO", config.scenario.as_netsh_arg())
        .env(
            "GP_INTERFACE",
            config.interface_filter.as_deref().unwrap_or_default(),
        )
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut line = String::new();
    let mut ready = BufReader::new(child.stdout.take().ok_or("Missing capture status.")?);
    let started = timeout(Duration::from_secs(20), ready.read_line(&mut line)).await;
    if !matches!(started, Ok(Ok(_))) || line.trim() != "STARTED" {
        let _ = tokio::fs::write(path.with_extension("stop"), b"").await;
        return Err(
            "Capture did not start. Verify administrator rights and Windows trace availability."
                .into(),
        );
    }
    let etl = path.to_string_lossy().into_owned();
    *slot = Some(Capture {
        child,
        label: config.label.clone(),
        path,
        start: Utc::now(),
        timer: Instant::now(),
        seconds: config.max_duration_secs.into(),
    });
    Ok(etl)
}

pub async fn stop_capture() -> Result<CaptureResult, String> {
    let mut slot = CAPTURE.lock().await;
    let capture = slot.as_mut().ok_or("No GP/MEDIC capture to stop.")?;
    let duration = capture.timer.elapsed().as_secs().min(capture.seconds);
    if capture
        .child
        .try_wait()
        .map_err(|e| e.to_string())?
        .is_none()
    {
        tokio::fs::write(capture.path.with_extension("stop"), b"")
            .await
            .map_err(|e| e.to_string())?;
    }
    let status = timeout(Duration::from_secs(45), capture.child.wait())
        .await
        .map_err(|_| "Windows is still finalizing this trace. Retry shortly.")?
        .map_err(|e| e.to_string())?;
    if !status.success() {
        return Err(
            "Windows did not confirm the named trace stopped. Review netsh trace status.".into(),
        );
    }
    let metadata = tokio::fs::metadata(&capture.path)
        .await
        .map_err(|e| e.to_string())?;
    if metadata.len() == 0 {
        return Err("The trace file is empty.".into());
    }
    let result = CaptureResult {
        label: capture.label.clone(),
        etl_path: capture.path.to_string_lossy().into_owned(),
        cab_path: None,
        duration_secs: duration,
        file_size_bytes: metadata.len(),
        started_at: capture.start.to_rfc3339(),
        completed_at: metadata
            .modified()
            .map(DateTime::<Utc>::from)
            .unwrap_or_else(|_| Utc::now())
            .to_rfc3339(),
        vpn_state_during: "unknown".into(),
    };
    *slot = None;
    Ok(result)
}

pub async fn is_capture_running() -> bool {
    CAPTURE
        .lock()
        .await
        .as_mut()
        .is_some_and(|active| matches!(active.child.try_wait(), Ok(None)))
}

pub async fn convert_etl_to_pcapng(etl_path: &str) -> Result<String, String> {
    let path = Path::new(etl_path);
    let root = directory();
    let name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .and_then(|s| s.strip_prefix("GP-Medic-"));
    if path.parent() != Some(root.as_path())
        || path.extension().is_none_or(|s| s != "etl")
        || name.is_none_or(|s| uuid::Uuid::parse_str(s).is_err())
        || path.is_symlink()
        || !path.is_file()
    {
        return Err("Choose a completed GP/MEDIC ETL capture.".into());
    }
    let output = path.with_extension("pcapng");
    if output.exists() || output.is_symlink() {
        return Err("The PCAPNG destination already exists.".into());
    }
    let destination = output.to_string_lossy();
    probe::run(
        "pktmon.exe",
        &["etl2pcap", etl_path, "--out", &destination],
        &[],
        60,
    )
    .await?;
    if !std::fs::metadata(&output).is_ok_and(|m| m.len() > 0) {
        return Err("Windows did not produce a packet file from this ETL.".into());
    }
    Ok(destination.into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_unbounded_or_custom_capture_options() {
        for config in [
            CaptureConfig {
                max_size_mb: 0,
                ..Default::default()
            },
            CaptureConfig {
                max_duration_secs: 601,
                ..Default::default()
            },
            CaptureConfig {
                extra_providers: vec!["custom".into()],
                ..Default::default()
            },
        ] {
            assert!(validate(&config).is_err());
        }
        assert!(validate(&CaptureConfig::default()).is_ok());
    }
}
