use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum LogSource {
    #[serde(rename = "pan_gpa", alias = "pan_g_p_a")]
    PanGPA,
    #[serde(rename = "pan_gps", alias = "pan_g_p_s")]
    PanGPS,
    #[serde(rename = "pan_gp_hip", alias = "pan_g_p_hip")]
    PanGPHip,
    WindowsEvent,
    System,
}

impl std::fmt::Display for LogSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::PanGPA => write!(f, "PanGPA"),
            Self::PanGPS => write!(f, "PanGPS"),
            Self::PanGPHip => write!(f, "PanGPHip"),
            Self::WindowsEvent => write!(f, "WinEvent"),
            Self::System => write!(f, "System"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum LogSeverity {
    Debug,
    Info,
    Warning,
    Error,
    Critical,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntry {
    pub id: Uuid,
    pub timestamp: DateTime<Utc>,
    pub source: LogSource,
    pub severity: LogSeverity,
    pub message: String,
    pub raw_line: String,
    pub metadata: LogMetadata,
    pub line_number: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LogMetadata {
    pub ip_addresses: Vec<String>,
    pub error_codes: Vec<String>,
    pub component: Option<String>,
    pub pid: Option<u32>,
    pub tid: Option<u32>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LogFilter {
    pub sources: Option<Vec<LogSource>>,
    pub min_severity: Option<LogSeverity>,
    pub search_text: Option<String>,
    pub regex_mode: Option<bool>,
    pub start_time: Option<DateTime<Utc>>,
    pub end_time: Option<DateTime<Utc>>,
    pub limit: Option<usize>,
}
