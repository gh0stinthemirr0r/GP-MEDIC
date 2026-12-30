use serde::{Deserialize, Serialize};
use sysinfo::System;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompetingVpnResult {
    pub detected: Vec<CompetingVpn>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompetingVpn {
    pub name: String,
    pub process_name: String,
    pub pid: Option<u32>,
    pub running: bool,
    pub adapter_present: bool,
    pub conflict_level: String,
    pub description: String,
}

const CLIENTS: &[(&str, &str, &str)] = &[
    (
        "Cisco Secure Client / AnyConnect",
        "vpnagent",
        "route and filter ownership",
    ),
    ("Cisco Secure Client", "csc_ui", "active VPN profiles"),
    ("Zscaler", "ZSATunnel", "split DNS and domain exclusions"),
    (
        "Pulse Secure / Ivanti",
        "dsAccessService",
        "active adapter routes",
    ),
    ("Fortinet FortiClient", "FortiClient", "traffic filters"),
    ("WireGuard", "wireguard", "overlapping network prefixes"),
    ("OpenVPN", "openvpn", "TAP or TUN routes"),
    ("NordVPN", "NordVPN", "active tunnels"),
    ("ExpressVPN", "ExpressVPN", "active tunnels"),
    ("Netskope", "stAgentSvc", "split DNS and proxy handling"),
    ("Cisco Umbrella", "umbrella", "DNS policy"),
];

pub fn detect_competing_vpns() -> CompetingVpnResult {
    let mut system = System::new();
    system.refresh_processes();
    let mut detected = vec![];
    for (name, process_name, detail) in CLIENTS {
        let executable = format!("{process_name}.exe");
        let Some((pid, process)) = system.processes().iter().find(|(_, p)| {
            p.name().eq_ignore_ascii_case(&executable)
                || p.name().eq_ignore_ascii_case(process_name)
        }) else {
            continue;
        };
        detected.push(CompetingVpn {
            name: name.to_string(),
            process_name: process.name().into(),
            pid: Some(pid.as_u32()),
            running: true,
            adapter_present: false,
            conflict_level: "review".into(),
            description: format!("Verify {detail} before attributing a conflict to this process."),
        });
    }
    let mut warnings = vec![];
    if system.processes().is_empty() {
        warnings.push("Process inventory unavailable.".into());
    } else if !detected.is_empty() {
        warnings.push("A running client does not establish an active tunnel. Check adapter and route evidence independently.".into());
    }
    CompetingVpnResult { detected, warnings }
}
