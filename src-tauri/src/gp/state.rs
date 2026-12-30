use crate::gp::process::{detect_gp_processes, GpProcessStatus};
use crate::gp::registry::{read_gp_registry_state, GpRegistryState};
use crate::models::connection::*;
use crate::services::network_watcher::{read_adapters, Adapter};
use chrono::DateTime;
use parking_lot::RwLock;
use std::net::IpAddr;
use std::time::Instant;

fn is_gp_adapter(adapter: &Adapter) -> bool {
    // Windows often calls the interface "Ethernet 2". Match the driver
    // description before considering a user-supplied friendly name.
    let name = if adapter.description.is_empty() {
        &adapter.name
    } else {
        &adapter.description
    };
    let normalized = name.to_ascii_lowercase();
    normalized.contains("pangp")
        || normalized.contains("globalprotect")
        || normalized.contains("palo alto networks")
}

fn active_address(adapter: &Adapter) -> Option<String> {
    if !adapter.is_up {
        return None;
    }
    adapter
        .ip_addresses
        .iter()
        .filter_map(|ip| ip.parse::<IpAddr>().ok())
        .filter(|ip| !ip.is_loopback() && !ip.is_unspecified() && !ip.is_multicast())
        .filter(|ip| match ip {
            IpAddr::V4(v4) => !v4.is_link_local() && !v4.is_broadcast(),
            IpAddr::V6(v6) => !v6.is_unicast_link_local(),
        })
        .min_by_key(IpAddr::is_ipv6)
        .map(|ip| ip.to_string())
}

#[derive(Default)]
pub struct GpStateEngine {
    current: RwLock<GpConnectionInfo>,
}

impl GpStateEngine {
    pub fn new() -> Self {
        Self::default()
    }

    /// Collect on a blocking worker, then swap the whole snapshot atomically.
    pub async fn poll(&self) -> Option<ConnectionStateChange> {
        let info = match tokio::task::spawn_blocking(capture).await {
            Ok(info) => info,
            Err(error) => {
                tracing::error!(%error, "Connection snapshot worker failed");
                GpConnectionInfo::default()
            }
        };
        let mut current = self.current.write();
        let previous = current.state.clone();
        *current = info;
        if current.state == previous {
            return None;
        }
        tracing::info!(%previous, state = %current.state, "GP state transition");
        Some(ConnectionStateChange {
            previous,
            current: current.state.clone(),
            timestamp: current.captured_at,
            info: current.clone(),
        })
    }

    pub fn current(&self) -> GpConnectionInfo {
        self.current.read().clone()
    }

    pub fn state(&self) -> ConnectionState {
        self.current.read().state.clone()
    }
}

fn capture() -> GpConnectionInfo {
    let started = Instant::now();
    let processes = detect_gp_processes();
    let registry = read_gp_registry_state();
    let adapters = read_adapters()
        .map_err(|e| tracing::warn!(%e, "Network adapter probe failed"))
        .ok();
    let mut info = resolve(processes, registry, adapters);
    if let Some(details) = info.detection_details.as_mut() {
        details.detection_duration_ms = started.elapsed().as_millis() as u64;
    }
    info
}

fn resolve(
    processes: GpProcessStatus,
    registry: GpRegistryState,
    adapters: Option<Vec<Adapter>>,
) -> GpConnectionInfo {
    let adapter_scan_failed = adapters.is_none();
    let adapter = adapters
        .unwrap_or_default()
        .into_iter()
        .filter(is_gp_adapter)
        .max_by_key(|adapter| (active_address(adapter).is_some(), adapter.is_up));
    let adapter_ip = adapter.as_ref().and_then(active_address);
    let adapter_name = adapter.as_ref().map(|a| a.name.clone());
    let (state, method, confidence) = correlate_state(
        &processes,
        &registry,
        adapter.is_some(),
        adapter_ip.as_deref(),
        adapter_scan_failed,
    );
    let known_gateways: Vec<_> = registry
        .gateway_entries
        .iter()
        .map(|entry| GatewayInfo {
            hash: entry.hash.clone(),
            ipv4: entry.ipv4.clone(),
            ipv6: entry.ipv6.clone(),
        })
        .collect();
    let details = ConnectionDetectionDetails {
        agent_pid: processes.agent_pid,
        service_pid: processes.service_pid,
        agent_running: processes.agent_running,
        service_running: processes.service_running,
        pangp_adapter_active: adapter_ip.is_some(),
        pangp_adapter_ip: adapter_ip.clone(),
        pangp_adapter_name: adapter_name.clone(),
        registry_is_connected: registry.is_connected,
        registry_portal: registry.portal.clone(),
        registry_gateway: registry.gateway.clone(),
        registry_username: registry.username.clone(),
        registry_domain: registry.domain.clone(),
        registry_vpn_ip: registry.vpn_ip.clone(),
        registry_dns_servers: registry.dns_servers.clone(),
        registry_dns_suffixes: registry.dns_suffixes.clone(),
        registry_gateways: known_gateways.clone(),
        registry_disabled: registry.disabled,
        registry_last_hip_time: registry.last_hip_send_time,
        registry_last_logout_time: registry.last_logout_time,
        gp_version: registry.gp_version.clone(),
        gp_previous_version: registry.previous_version.clone(),
        install_path: registry.install_path.clone(),
        install_history: registry.install_history,
        detection_method: method,
        detection_confidence: confidence,
        detection_duration_ms: 0,
    };
    let mut info = GpConnectionInfo {
        state,
        portal: registry.portal,
        gateway: registry.gateway,
        username: registry.username,
        domain: registry.domain,
        tunnel_interface: adapter_name,
        known_gateways,
        gp_version: registry.gp_version,
        gp_previous_version: registry.previous_version,
        install_path: registry.install_path,
        agent_running: processes.agent_running,
        service_running: processes.service_running,
        last_hip_send: registry
            .last_hip_send_time
            .and_then(|t| DateTime::from_timestamp(t, 0)),
        last_logout: registry
            .last_logout_time
            .and_then(|t| DateTime::from_timestamp(t, 0)),
        detection_details: Some(details),
        ..Default::default()
    };
    // Keep cached DNS, cached IP and stale assignments in the evidence layer.
    // Active fields describe only the live interface.
    if info.state.is_tunnel_active() {
        if let Some(adapter) = adapter {
            info.vpn_ip = adapter_ip;
            info.dns_servers = adapter.dns_servers;
            info.dns_suffixes = adapter.dns_suffix.into_iter().collect();
        }
    }
    info
}

/// Confidence values are evidence-strength heuristics, not probabilities.
/// A stale IsConnected flag alone cannot establish a live tunnel.
fn correlate_state(
    processes: &GpProcessStatus,
    registry: &GpRegistryState,
    has_adapter: bool,
    adapter_ip: Option<&str>,
    adapter_scan_failed: bool,
) -> (ConnectionState, DetectionMethod, f32) {
    use ConnectionState::*;
    use DetectionMethod::*;
    if processes.scan_failed || adapter_scan_failed {
        return (
            Unknown,
            if processes.scan_failed {
                ProcessScan
            } else {
                NetworkAdapter
            },
            0.0,
        );
    }
    if !processes.service_running {
        if !processes.agent_running
            && !registry.installed
            && !has_adapter
            && registry.gp_version.is_none()
            && registry.is_connected.is_none()
        {
            if registry.installation_probe_failed {
                return (Unknown, Registry, 0.0);
            }
            return (NotInstalled, Corroborated, 0.95);
        }
        if adapter_ip.is_some() {
            return (Unknown, NetworkAdapter, 0.3);
        }
        return (Disconnected, ProcessScan, 0.9);
    }
    if let Some(ip) = adapter_ip {
        // PanGPS can own a pre-logon tunnel before the user agent starts.
        if registry.is_connected == Some(false) || registry.disabled {
            return (Unknown, NetworkAdapter, 0.4);
        }
        if registry.is_connected == Some(true) || registry.effective_vpn_ip() == Some(ip) {
            return (Connected, Corroborated, 0.95);
        }
        return (Connected, NetworkAdapter, 0.8);
    }
    if registry.is_connected == Some(true) {
        return (Unknown, Registry, 0.3);
    }
    if !processes.agent_running {
        return (ServiceOnly, ProcessScan, 0.9);
    }
    (Disconnected, NetworkAdapter, 0.9)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn service() -> GpProcessStatus {
        GpProcessStatus {
            service_running: true,
            ..Default::default()
        }
    }
    fn tunnel(ip: &str) -> Adapter {
        Adapter {
            name: "Ethernet 2".into(),
            description: "PANGP Virtual Ethernet Adapter #2".into(),
            ip_addresses: vec![ip.into()],
            is_up: true,
            dns_servers: vec!["192.0.2.53".into()],
            ..Default::default()
        }
    }
    #[test]
    fn stopped_agent_is_distinct_from_missing_installation_and_failed_scan() {
        let absent = resolve(Default::default(), Default::default(), Some(vec![]));
        assert_eq!(absent.state, ConnectionState::NotInstalled);
        let installed = GpRegistryState {
            installed: true,
            ..Default::default()
        };
        let stopped = resolve(Default::default(), installed, Some(vec![]));
        assert_eq!(stopped.state, ConnectionState::Disconnected);
        let failed = resolve(Default::default(), Default::default(), None);
        assert_eq!(failed.state, ConnectionState::Unknown);
    }
    #[test]
    fn prelogon_tunnel_uses_driver_description_and_measured_dns() {
        let registry = GpRegistryState {
            is_connected: Some(true),
            ..Default::default()
        };
        let info = resolve(
            service(),
            registry,
            Some(vec![tunnel("169.254.2.1"), tunnel("2001:db8::8")]),
        );
        assert_eq!(info.state, ConnectionState::Connected);
        assert_eq!(info.vpn_ip.as_deref(), Some("2001:db8::8"));
        assert_eq!(info.dns_servers, vec!["192.0.2.53"]);
        assert_eq!(info.tunnel_interface.as_deref(), Some("Ethernet 2"));
    }
    #[test]
    fn conflicting_or_link_local_evidence_does_not_confirm_tunnel() {
        for ip in [
            "0.0.0.0",
            "169.254.0.1",
            "fe80::1",
            "127.0.0.1",
            "::",
            "invalid",
        ] {
            assert_eq!(active_address(&tunnel(ip)), None);
        }
        let registry = GpRegistryState {
            is_connected: Some(true),
            vpn_ip: Some("10.0.0.1".into()),
            ..Default::default()
        };
        let info = resolve(service(), registry, Some(vec![]));
        assert_eq!(info.state, ConnectionState::Unknown);
        assert!(info.vpn_ip.is_none());
        let registry = GpRegistryState {
            is_connected: Some(false),
            ..Default::default()
        };
        let info = resolve(service(), registry, Some(vec![tunnel("10.0.0.1")]));
        assert_eq!(info.state, ConnectionState::Unknown);
        assert!(info.dns_servers.is_empty());
    }
}
