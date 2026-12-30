use winreg::enums::*;
use winreg::RegKey;

// ─── Registry Paths ──────────────────────────────────────────────────────────

const GP_PANSETUP: &str = r"SOFTWARE\Palo Alto Networks\GlobalProtect\PanSetup";
const GP_PANGPS: &str = r"SOFTWARE\Palo Alto Networks\GlobalProtect\PanGPS";
const GP_SETTINGS: &str = r"SOFTWARE\Palo Alto Networks\GlobalProtect\Settings";

// ─── Registry State ──────────────────────────────────────────────────────────

/// Per-gateway IP assignment discovered from PreferredIP_<hash> registry values.
#[derive(Debug, Clone, Default)]
pub struct RegistryGatewayEntry {
    pub hash: String,
    pub ipv4: Option<String>,
    pub ipv6: Option<String>,
}

/// Optional metadata. Keys vary by release and some survive a disconnect.
#[derive(Debug, Clone, Default)]
pub struct GpRegistryState {
    pub installed: bool,
    pub installation_probe_failed: bool,
    // ── PanSetup (installation metadata) ──
    pub portal: Option<String>,
    pub gp_version: Option<String>,
    pub previous_version: Option<String>,
    pub install_path: Option<String>,
    pub install_history: Option<String>,
    pub product_code: Option<String>,

    // ── PanGPS (runtime state) ──
    pub is_connected: Option<bool>,
    pub gateway: Option<String>,
    pub username: Option<String>,
    pub domain: Option<String>,
    pub disabled: bool,
    pub modern_standby_mode: bool,
    pub last_hip_send_time: Option<i64>,
    pub last_logout_time: Option<i64>,

    // ── PanGPS gateway entries (PreferredIP_<hash>) ──
    pub gateway_entries: Vec<RegistryGatewayEntry>,

    // ── PanGPS DNS info ──
    pub dns_suffixes: Vec<String>,

    // ── PanGPS\Network (active tunnel) ──
    pub vpn_ip: Option<String>,
    pub dns_servers: Vec<String>,

    // ── Settings ──
    pub settings_version: Option<String>,
}

impl GpRegistryState {
    /// A registry hint only. PreferredIP values survive a disconnect.
    pub fn appears_connected(&self) -> bool {
        self.is_connected
            .unwrap_or_else(|| self.gateway.is_some() && self.effective_vpn_ip().is_some())
    }

    /// Return the network key only. There is no reliable ordering of cached gateway entries.
    pub fn effective_vpn_ip(&self) -> Option<&str> {
        self.vpn_ip.as_deref().filter(|ip| {
            self.is_connected != Some(false)
                && ip.parse::<std::net::IpAddr>().is_ok_and(|address| {
                    !address.is_unspecified() && !address.is_loopback() && !address.is_multicast()
                })
        })
    }
}

// ─── Registry Reader ─────────────────────────────────────────────────────────

/// Reads the full GlobalProtect registry state in a single pass.
/// This function never fails — missing keys/values yield None/defaults.
pub fn read_gp_registry_state() -> GpRegistryState {
    let mut state = GpRegistryState::default();
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);

    // ── PanSetup: Installation metadata ──
    let setup = hklm.open_subkey_with_flags(GP_PANSETUP, KEY_READ);
    let service =
        hklm.open_subkey_with_flags(r"SYSTEM\CurrentControlSet\Services\PanGPS", KEY_READ);
    state.installed = setup.is_ok() || service.is_ok();
    state.installation_probe_failed = !state.installed
        && [&setup, &service].iter().any(|probe| {
            probe
                .as_ref()
                .is_err_and(|e| e.kind() != std::io::ErrorKind::NotFound)
        });
    if let Ok(key) = setup {
        state.portal = get_string(&key, "Portal");
        state.gp_version = get_string(&key, "CurrentVersion");
        state.previous_version = get_string(&key, "PreviousVersion");
        state.install_path = get_string(&key, "Installfolder");
        state.install_history = get_string(&key, "InstallHistory");
        state.product_code = get_string(&key, "ProductCode");
    }

    // ── PanGPS: Runtime state + gateway enumeration ──
    if let Ok(key) = hklm.open_subkey_with_flags(GP_PANGPS, KEY_READ) {
        state.username = get_string(&key, "LastUser");
        state.domain = get_string(&key, "LastDomain");
        state.gateway = get_string(&key, "Gateway");

        // IsConnected: DWORD, 0 = disconnected, 1 = connected
        state.is_connected = get_dword(&key, "IsConnected")
            .filter(|v| *v <= 1)
            .map(|v| v == 1);

        state.disabled = get_dword(&key, "disable-globalprotect").unwrap_or(0) != 0;
        state.modern_standby_mode = get_dword(&key, "modern_standby_mode").unwrap_or(0) != 0;

        state.last_hip_send_time = get_dword(&key, "LastHipSendTime")
            .filter(|v| *v > 0)
            .map(i64::from);
        state.last_logout_time = get_dword(&key, "LastLogoutTime")
            .filter(|v| *v > 0)
            .map(i64::from);

        state.gateway_entries = enumerate_gateway_entries(&key);

        if let Some(raw) = get_string(&key, "PreviousDNSInfo") {
            state.dns_suffixes = parse_dns_suffixes(&raw);
        }
    }

    // ── PanGPS\Network: Active tunnel details ──
    let network_path = format!(r"{}\Network", GP_PANGPS);
    if let Ok(key) = hklm.open_subkey_with_flags(&network_path, KEY_READ) {
        state.vpn_ip = get_string(&key, "IPAddress");

        if let Some(dns) = get_string(&key, "DNSServers") {
            state.dns_servers = dns
                .split(|c: char| c == ',' || c == ';' || c.is_whitespace())
                .map(|s| s.trim().to_string())
                .filter(|s| s.parse::<std::net::IpAddr>().is_ok())
                .collect();
        }
    }

    // ── Settings: Version crosscheck ──
    if let Ok(key) = hklm.open_subkey_with_flags(GP_SETTINGS, KEY_READ) {
        state.settings_version = get_string(&key, "Version");
    }
    if state.installed && state.gp_version.is_none() {
        state.gp_version = state.settings_version.clone();
    }

    state
}

/// Check if GlobalProtect is installed by probing for the PanSetup key.
pub fn is_gp_installed() -> bool {
    RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(GP_PANSETUP, KEY_READ)
        .is_ok()
}

// ─── Gateway Entry Enumeration ───────────────────────────────────────────────

fn enumerate_gateway_entries(key: &RegKey) -> Vec<RegistryGatewayEntry> {
    use std::collections::BTreeMap;

    let mut gateways: BTreeMap<String, RegistryGatewayEntry> = BTreeMap::new();

    for (name, _value) in key.enum_values().filter_map(|v| v.ok()) {
        if let Some(hash) = name.strip_prefix("PreferredIP_") {
            if let Ok(ip) = key.get_value::<String, _>(&name) {
                let ip = ip.trim().to_string();
                let entry =
                    gateways
                        .entry(hash.to_string())
                        .or_insert_with(|| RegistryGatewayEntry {
                            hash: hash.to_string(),
                            ..Default::default()
                        });
                if ip.parse::<std::net::Ipv4Addr>().is_ok() {
                    entry.ipv4 = Some(ip);
                }
            }
        } else if let Some(hash) = name.strip_prefix("PreferredIPV6_") {
            if let Ok(ip) = key.get_value::<String, _>(&name) {
                let ip = ip.trim().to_string();
                let entry =
                    gateways
                        .entry(hash.to_string())
                        .or_insert_with(|| RegistryGatewayEntry {
                            hash: hash.to_string(),
                            ..Default::default()
                        });
                if ip.parse::<std::net::Ipv6Addr>().is_ok() {
                    entry.ipv6 = Some(ip);
                }
            }
        }
    }

    gateways.into_values().collect()
}

// ─── DNS Suffix Parser ───────────────────────────────────────────────────────

fn parse_dns_suffixes(raw: &str) -> Vec<String> {
    raw.split("dnsSuffix:")
        .skip(1)
        .filter_map(|segment| {
            let suffix = segment
                .trim_matches(|c: char| c == '{' || c == '}' || c == ',' || c.is_whitespace());
            if suffix.is_empty() {
                None
            } else {
                Some(suffix.to_string())
            }
        })
        .collect()
}

// ─── Helper Functions ────────────────────────────────────────────────────────

fn get_string(key: &RegKey, name: &str) -> Option<String> {
    key.get_value::<String, _>(name)
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.trim().is_empty())
}

fn get_dword(key: &RegKey, name: &str) -> Option<u32> {
    key.get_value::<u32, _>(name).ok()
}

// ─── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_dns_suffixes_standard() {
        let raw = "{dnsSuffix:example.org, dnsSuffix:lab.test}";
        let result = parse_dns_suffixes(raw);
        assert_eq!(result, vec!["example.org", "lab.test"]);
    }

    #[test]
    fn test_parse_dns_suffixes_empty() {
        assert!(parse_dns_suffixes("").is_empty());
        assert!(parse_dns_suffixes("{}").is_empty());
    }

    #[test]
    fn test_parse_dns_suffixes_single() {
        let raw = "{dnsSuffix:example.com}";
        let result = parse_dns_suffixes(raw);
        assert_eq!(result, vec!["example.com"]);
    }

    #[test]
    fn test_appears_connected() {
        let mut state = GpRegistryState::default();
        assert!(!state.appears_connected());

        state.gateway = Some("gw.example.com".into());
        assert!(!state.appears_connected());

        state.vpn_ip = Some("10.0.0.1".into());
        assert!(state.appears_connected());
    }

    #[test]
    fn test_effective_vpn_ip_prefers_network() {
        let mut state = GpRegistryState::default();
        state.vpn_ip = Some("10.0.0.1".into());
        state.gateway_entries.push(RegistryGatewayEntry {
            hash: "abc123".into(),
            ipv4: Some("10.0.0.99".into()),
            ipv6: None,
        });
        assert_eq!(state.effective_vpn_ip(), Some("10.0.0.1"));
    }

    #[test]
    fn cached_addresses_cannot_revive_a_disconnected_tunnel() {
        let mut state = GpRegistryState::default();
        state.gateway = Some("gw.example.org".into());
        state.gateway_entries.push(RegistryGatewayEntry {
            hash: "abc123".into(),
            ipv4: Some("10.0.0.99".into()),
            ipv6: None,
        });
        assert_eq!(state.effective_vpn_ip(), None);
        assert!(!state.appears_connected());
        state.vpn_ip = Some("10.0.0.1".into());
        state.is_connected = Some(false);
        assert_eq!(state.effective_vpn_ip(), None);
        assert!(!state.appears_connected());
    }
}
