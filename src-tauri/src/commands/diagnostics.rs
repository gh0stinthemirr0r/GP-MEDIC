use crate::diagnostics::{
    certificates, clock_skew, competing_vpn, credential_guard, dns, firewall_rules, latency, mtu,
    packet_capture, pangp_adapter, power_management, proxy, routes, wfp,
};
use crate::models::diagnostic::*;
use crate::models::report::DiagnosticReport;
use crate::services::report_generator;
use std::path::Path;

#[tauri::command]
pub async fn run_latency_test(
    targets: Vec<PingTarget>,
    count: Option<u32>,
    vpn_context: String,
) -> Result<Vec<LatencyResult>, String> {
    if !(1..=8).contains(&targets.len()) {
        return Err("Provide 1–8 hosts for the latency test.".into());
    }
    for target in &targets {
        crate::diagnostics::probe::check_host(&target.host)?;
    }
    let config = latency::LatencyConfig {
        count: count.unwrap_or(20),
        ..Default::default()
    };
    let ctx = parse_vpn_context(&vpn_context);
    // Limit parallelism but preserve target order for comparisons and exports.
    let mut observations = Vec::with_capacity(targets.len());
    for batch in targets.chunks(4) {
        let jobs = batch
            .iter()
            .map(|target| latency::profile(target, &config, ctx.clone()));
        observations.extend(futures::future::join_all(jobs).await);
    }
    if observations.iter().all(Result::is_err) {
        return Err(observations
            .into_iter()
            .find_map(Result::err)
            .unwrap_or_else(|| "Latency test unavailable.".into()));
    }
    Ok(observations
        .into_iter()
        .zip(&targets)
        .map(|(result, target)| {
            result.unwrap_or_else(|_| latency::unavailable(target, ctx.clone()))
        })
        .collect())
}

#[tauri::command]
pub async fn run_dns_analysis(
    domains: Vec<String>,
    gp_dns_servers: Vec<String>,
    system_dns_servers: Vec<String>,
    vpn_context: String,
) -> Result<DnsAnalysisResult, String> {
    dns::run_dns_analysis(
        &domains,
        &gp_dns_servers,
        &system_dns_servers,
        parse_vpn_context(&vpn_context),
    )
    .await
}

#[tauri::command]
pub async fn capture_routes(vpn_context: String) -> Result<RouteAnalysisResult, String> {
    routes::capture_route_table(parse_vpn_context(&vpn_context)).await
}

#[tauri::command]
pub async fn run_mtu_discovery(
    target: String,
    interface_name: String,
) -> Result<MtuResult, String> {
    mtu::discover_mtu(&target, &interface_name).await
}

#[tauri::command]
pub async fn validate_cert(
    target: String,
    port: Option<u16>,
) -> Result<CertValidationResult, String> {
    certificates::validate_certificate(&target, port.unwrap_or(443)).await
}

fn parse_vpn_context(s: &str) -> VpnContext {
    match s {
        "on_vpn" => VpnContext::OnVpn,
        "off_vpn" => VpnContext::OffVpn,
        _ => VpnContext::Unknown,
    }
}

#[tauri::command]
pub async fn analyze_wfp() -> Result<wfp::WfpAnalysisResult, String> {
    wfp::analyze_wfp_filters().await
}

#[tauri::command]
pub async fn start_packet_capture(
    config: Option<packet_capture::CaptureConfig>,
    label: Option<String>,
    max_duration_secs: Option<u32>,
    max_size_mb: Option<u32>,
    scenario: Option<String>,
) -> Result<String, String> {
    // Accept both the structured UI payload and the previous flat IPC arguments.
    let config = config.unwrap_or_else(|| packet_capture::CaptureConfig {
        label: label.unwrap_or_else(|| "capture".into()),
        max_duration_secs: max_duration_secs.unwrap_or(120),
        max_size_mb: max_size_mb.unwrap_or(100),
        scenario: match scenario.as_deref() {
            Some("vpn") => packet_capture::CaptureScenario::VpnDiagnostic,
            Some("full") => packet_capture::CaptureScenario::FullDiagnostic,
            Some("minimal") => packet_capture::CaptureScenario::NetConnection,
            _ => packet_capture::CaptureScenario::InternetClient,
        },
        ..Default::default()
    });
    packet_capture::start_capture(&config).await
}

#[tauri::command]
pub async fn stop_packet_capture() -> Result<packet_capture::CaptureResult, String> {
    packet_capture::stop_capture().await
}

#[tauri::command]
pub async fn get_capture_status() -> bool {
    packet_capture::is_capture_running().await
}

#[tauri::command]
pub async fn convert_capture_to_pcapng(etl_path: String) -> Result<String, String> {
    packet_capture::convert_etl_to_pcapng(&etl_path).await
}

#[tauri::command]
pub async fn detect_proxy() -> Result<proxy::ProxyConfig, String> {
    proxy::detect_proxy_config().await
}

#[tauri::command]
pub async fn check_nic_power() -> Result<Vec<power_management::NicPowerSettings>, String> {
    power_management::check_nic_power_management().await
}

#[tauri::command]
pub async fn inspect_pangp_adapter() -> Result<pangp_adapter::PangpAdapterInfo, String> {
    pangp_adapter::inspect_pangp_adapter().await
}

#[tauri::command]
pub async fn detect_credential_guard() -> Result<credential_guard::CredentialGuardInfo, String> {
    credential_guard::detect_credential_guard().await
}

#[tauri::command]
pub async fn scan_firewall() -> Result<firewall_rules::FirewallAnalysis, String> {
    firewall_rules::scan_firewall_rules().await
}

#[tauri::command]
pub async fn check_clock_skew() -> Result<clock_skew::ClockSkewResult, String> {
    clock_skew::check_clock_skew().await
}

#[tauri::command]
pub async fn detect_competing_vpns() -> Result<competing_vpn::CompetingVpnResult, String> {
    tokio::task::spawn_blocking(competing_vpn::detect_competing_vpns)
        .await
        .map_err(|_| "Process inventory failed.".into())
}

#[tauri::command]
pub async fn export_diagnostic_report(
    report: DiagnosticReport,
    format: String,
    output_path: String,
) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        let path = Path::new(&output_path);
        if !path.is_absolute()
            || !path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case(&format))
            || path.is_symlink()
        {
            return Err("Choose a destination with the matching report extension.".to_string());
        }
        let bytes = match format.as_str() {
            "pdf" => report_generator::generate_pdf(&report)?,
            "xlsx" => report_generator::generate_xlsx(&report)?,
            _ => return Err(format!("Unsupported format: {format}")),
        };
        std::fs::write(path, &bytes).map_err(|e| format!("Failed to write report: {e}"))?;
        Ok(output_path)
    })
    .await
    .map_err(|_| "Report generation did not complete.")?
}
