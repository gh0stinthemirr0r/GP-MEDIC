use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

// ─── Connection State ────────────────────────────────────────────────────────

/// GlobalProtect connection states mirroring the GP state machine
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionState {
    Disconnected,
    Connecting,
    Connected,
    Disconnecting,
    Reconnecting,
    NotInstalled,
    ServiceOnly,
    Unknown,
}

impl ConnectionState {
    /// Whether this state implies an active VPN tunnel.
    pub fn is_tunnel_active(&self) -> bool {
        matches!(self, Self::Connected)
    }

    /// Whether this state implies GP processes should be running.
    pub fn expects_processes(&self) -> bool {
        !matches!(self, Self::NotInstalled | Self::Unknown)
    }
}

impl std::fmt::Display for ConnectionState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Disconnected => write!(f, "Disconnected"),
            Self::Connecting => write!(f, "Connecting"),
            Self::Connected => write!(f, "Connected"),
            Self::Disconnecting => write!(f, "Disconnecting"),
            Self::Reconnecting => write!(f, "Reconnecting"),
            Self::NotInstalled => write!(f, "Not Installed"),
            Self::ServiceOnly => write!(f, "Service Only"),
            Self::Unknown => write!(f, "Unknown"),
        }
    }
}

// ─── Detection Method ────────────────────────────────────────────────────────

/// How the connection state was determined.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DetectionMethod {
    /// Process scan — definitive for not-installed / service-only
    ProcessScan,
    /// Registry + Adapter agree — highest confidence
    Corroborated,
    /// Adapter IP detected (registry may disagree)
    NetworkAdapter,
    /// Registry data only (adapter may disagree)
    Registry,
}

impl std::fmt::Display for DetectionMethod {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ProcessScan => write!(f, "process_scan"),
            Self::Corroborated => write!(f, "corroborated"),
            Self::NetworkAdapter => write!(f, "network_adapter"),
            Self::Registry => write!(f, "registry"),
        }
    }
}

// ─── Gateway Info ────────────────────────────────────────────────────────────

/// Per-gateway IP data discovered from registry PreferredIP entries.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GatewayInfo {
    pub hash: String,
    pub ipv4: Option<String>,
    pub ipv6: Option<String>,
}

// ─── Detection Details ───────────────────────────────────────────────────────

/// Full 3-layer detection telemetry. Exposed to the frontend for the
/// connection diagnostics tooltip.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectionDetectionDetails {
    // ── Process layer ──
    pub agent_pid: Option<u32>,
    pub service_pid: Option<u32>,
    pub agent_running: bool,
    pub service_running: bool,

    // ── Adapter layer ──
    pub pangp_adapter_active: bool,
    pub pangp_adapter_ip: Option<String>,
    pub pangp_adapter_name: Option<String>,

    // ── Registry layer ──
    pub registry_is_connected: Option<bool>,
    pub registry_portal: Option<String>,
    pub registry_gateway: Option<String>,
    pub registry_username: Option<String>,
    pub registry_domain: Option<String>,
    pub registry_vpn_ip: Option<String>,
    pub registry_dns_servers: Vec<String>,
    pub registry_dns_suffixes: Vec<String>,
    pub registry_gateways: Vec<GatewayInfo>,
    pub registry_disabled: bool,
    pub registry_last_hip_time: Option<i64>,
    pub registry_last_logout_time: Option<i64>,

    // ── Installation info ──
    pub gp_version: Option<String>,
    pub gp_previous_version: Option<String>,
    pub install_path: Option<String>,
    pub install_history: Option<String>,

    // ── Correlation results ──
    pub detection_method: DetectionMethod,
    pub detection_confidence: f32,
    pub detection_duration_ms: u64,
}

// ─── Connection Info ─────────────────────────────────────────────────────────

/// Unified GP connection info assembled from all detection sources.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GpConnectionInfo {
    pub state: ConnectionState,

    // ── Network identity ──
    pub portal: Option<String>,
    pub gateway: Option<String>,
    pub username: Option<String>,
    pub domain: Option<String>,
    pub vpn_ip: Option<String>,

    // ── DNS ──
    pub dns_servers: Vec<String>,
    pub dns_suffixes: Vec<String>,
    pub tunnel_interface: Option<String>,

    // ── Multi-gateway awareness ──
    pub known_gateways: Vec<GatewayInfo>,

    // ── Version & installation ──
    pub gp_version: Option<String>,
    pub gp_previous_version: Option<String>,
    pub install_path: Option<String>,

    // ── Process state ──
    pub agent_running: bool,
    pub service_running: bool,

    // ── Timestamps ──
    pub last_hip_send: Option<DateTime<Utc>>,
    pub last_logout: Option<DateTime<Utc>>,
    pub captured_at: DateTime<Utc>,

    // ── Diagnostic telemetry ──
    pub detection_details: Option<ConnectionDetectionDetails>,
}

impl Default for GpConnectionInfo {
    fn default() -> Self {
        Self {
            state: ConnectionState::Unknown,
            portal: None,
            gateway: None,
            username: None,
            domain: None,
            vpn_ip: None,
            dns_servers: Vec::new(),
            dns_suffixes: Vec::new(),
            tunnel_interface: None,
            known_gateways: Vec::new(),
            gp_version: None,
            gp_previous_version: None,
            install_path: None,
            agent_running: false,
            service_running: false,
            last_hip_send: None,
            last_logout: None,
            captured_at: Utc::now(),
            detection_details: None,
        }
    }
}

// ─── State Change ────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectionStateChange {
    pub previous: ConnectionState,
    pub current: ConnectionState,
    pub timestamp: DateTime<Utc>,
    pub info: GpConnectionInfo,
}
