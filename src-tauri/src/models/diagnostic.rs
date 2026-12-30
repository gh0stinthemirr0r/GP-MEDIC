use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticStatus {
    Pass,
    Warning,
    Fail,
    Error,
    Skipped,
    Running,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VpnContext {
    OnVpn,
    OffVpn,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PingTarget {
    pub host: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LatencyResult {
    pub target: PingTarget,
    pub samples: Vec<f64>,
    pub min_ms: f64,
    pub max_ms: f64,
    pub avg_ms: f64,
    pub median_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub jitter_ms: f64,
    pub packet_loss_pct: f64,
    pub packets_sent: u32,
    pub packets_received: u32,
    pub status: DiagnosticStatus,
    pub vpn_context: VpnContext,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LatencyComparison {
    pub on_vpn: Option<LatencyResult>,
    pub off_vpn: Option<LatencyResult>,
    pub overhead_ms: Option<f64>,
    pub overhead_pct: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsQueryResult {
    pub query_name: String,
    pub record_type: String,
    pub resolver: String,
    pub resolver_label: String,
    pub answers: Vec<String>,
    pub latency_ms: f64,
    pub status: DiagnosticStatus,
    pub error: Option<String>,
    pub vpn_context: VpnContext,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsAnalysisResult {
    pub queries: Vec<DnsQueryResult>,
    pub dns_leak_detected: bool,
    pub nrpt_rules: Vec<NrptRule>,
    pub mismatches: Vec<DnsMismatch>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NrptRule {
    pub namespace: String,
    pub dns_servers: Vec<String>,
    pub is_direct_access: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsMismatch {
    pub domain: String,
    pub gp_result: Vec<String>,
    pub system_result: Vec<String>,
    pub severity: DiagnosticStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteEntry {
    pub destination: String,
    pub netmask: String,
    pub gateway: String,
    pub interface_addr: String,
    pub interface_name: Option<String>,
    pub metric: u32,
    pub is_gp_route: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteAnalysisResult {
    pub routes: Vec<RouteEntry>,
    pub gp_route_count: usize,
    pub system_route_count: usize,
    pub default_gateway: Option<String>,
    pub vpn_gateway: Option<String>,
    pub conflicts: Vec<RouteConflict>,
    pub vpn_context: VpnContext,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteConflict {
    pub destination: String,
    pub gp_route: RouteEntry,
    pub system_route: RouteEntry,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MtuResult {
    pub target: String,
    pub interface_name: String,
    pub discovered_mtu: u16,
    pub system_mtu: u16,
    pub fragmentation_detected: bool,
    pub recommended_mtu: u16,
    pub status: DiagnosticStatus,
    pub test_log: Vec<MtuProbe>,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MtuProbe {
    pub size: u16,
    pub success: bool,
    pub latency_ms: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CertificateInfo {
    pub subject: String,
    pub issuer: String,
    pub serial: String,
    pub not_before: String,
    pub not_after: String,
    pub days_until_expiry: i64,
    pub san_entries: Vec<String>,
    pub is_expired: bool,
    pub is_self_signed: bool,
    pub signature_algorithm: String,
    pub key_usage: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CertValidationResult {
    pub target: String,
    pub port: u16,
    pub chain: Vec<CertificateInfo>,
    pub chain_valid: bool,
    pub hostname_match: bool,
    pub revocation_checked: bool,
    pub revocation_status: Option<String>,
    pub tls_version: String,
    pub cipher_suite: String,
    pub status: DiagnosticStatus,
    pub warnings: Vec<String>,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TracerouteHop {
    pub ttl: u8,
    pub ip: Option<String>,
    pub hostname: Option<String>,
    pub rtt_samples: Vec<f64>,
    pub avg_rtt_ms: Option<f64>,
    pub timed_out: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TracerouteResult {
    pub target: String,
    pub hops: Vec<TracerouteHop>,
    pub reached_target: bool,
    pub total_hops: u8,
    pub vpn_context: VpnContext,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticSnapshot {
    pub id: Uuid,
    pub name: String,
    pub vpn_context: VpnContext,
    pub latency: Vec<LatencyResult>,
    pub dns: Option<DnsAnalysisResult>,
    pub routes: Option<RouteAnalysisResult>,
    pub mtu: Option<MtuResult>,
    pub certificates: Vec<CertValidationResult>,
    pub traceroutes: Vec<TracerouteResult>,
    pub started_at: DateTime<Utc>,
    pub completed_at: DateTime<Utc>,
    pub overall_status: DiagnosticStatus,
}
