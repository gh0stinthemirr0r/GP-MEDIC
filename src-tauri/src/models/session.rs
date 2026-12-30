use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SessionStatus {
    Created,
    Active,
    Paused,
    Completed,
    Archived,
    Monitoring,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionPriority {
    Low,
    Medium,
    High,
    Critical,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: Uuid,
    pub name: String,
    pub ticket_id: Option<String>,
    pub affected_user: Option<String>,
    pub description: Option<String>,
    pub priority: SessionPriority,
    pub status: SessionStatus,
    pub tags: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionAttachment {
    pub id: Uuid,
    pub session_id: Uuid,
    pub attachment_type: AttachmentType,
    pub data: serde_json::Value,
    pub timestamp: DateTime<Utc>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttachmentType {
    DiagnosticSnapshot,
    LogSnapshot,
    ConnectionState,
    RouteTable,
    DnsAnalysis,
    PatternMatches,
    DisconnectAnalysis,
    MonitoringSummary,
    Note,
}

// --- Monitoring Session Types ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitoringSessionInfo {
    pub session_id: Uuid,
    pub session_name: String,
    pub started_at: DateTime<Utc>,
    pub stopped_at: Option<DateTime<Utc>>,
    pub initial_connection_state: String,
    pub state_transition_count: u64,
    pub log_entry_count: u64,
    pub disconnect_count: u64,
    pub is_active: bool,
}

/// Raw DB row for monitoring session queries
#[derive(Debug, Clone)]
pub struct MonitoringSessionRow {
    pub session_id: Uuid,
    pub session_name: String,
    pub started_at: String,
    pub stopped_at: Option<String>,
    pub initial_connection_state: String,
    pub state_transition_count: u64,
    pub log_entry_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StateTransitionRecord {
    pub id: u64,
    pub previous_state: String,
    pub current_state: String,
    pub portal: Option<String>,
    pub gateway: Option<String>,
    pub vpn_ip: Option<String>,
    pub timestamp: String,
}
