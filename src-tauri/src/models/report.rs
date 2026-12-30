use serde::{Deserialize, Serialize};

use crate::diagnostics::{
    clock_skew::ClockSkewResult,
    competing_vpn::CompetingVpnResult,
    credential_guard::CredentialGuardInfo,
    firewall_rules::FirewallAnalysis,
    pangp_adapter::PangpAdapterInfo,
    power_management::NicPowerSettings,
    proxy::ProxyConfig,
    wfp::WfpAnalysisResult,
};
use crate::models::diagnostic::{
    CertValidationResult, DnsAnalysisResult, LatencyResult, MtuResult, RouteAnalysisResult,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticReport {
    pub hostname: String,
    pub generated_at: String,
    pub gp_medic_version: String,
    pub vpn_context: Option<String>,
    // Core diagnostics
    pub latency: Option<Vec<LatencyResult>>,
    pub dns: Option<DnsAnalysisResult>,
    pub routes: Option<RouteAnalysisResult>,
    pub mtu: Option<MtuResult>,
    pub certificates: Option<CertValidationResult>,
    // Extended diagnostics
    pub wfp: Option<WfpAnalysisResult>,
    pub proxy: Option<ProxyConfig>,
    pub nic_power: Option<Vec<NicPowerSettings>>,
    pub pangp_adapter: Option<PangpAdapterInfo>,
    pub credential_guard: Option<CredentialGuardInfo>,
    pub firewall: Option<FirewallAnalysis>,
    pub clock_skew: Option<ClockSkewResult>,
    pub competing_vpns: Option<CompetingVpnResult>,
}
