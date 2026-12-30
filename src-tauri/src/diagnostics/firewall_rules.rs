use super::probe;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FirewallAnalysis {
    pub gp_rules: Vec<FirewallRule>,
    pub blocking_rules: Vec<FirewallRule>,
    pub esp_allowed: bool,
    pub udp_4501_allowed: bool,
    pub tcp_443_allowed: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FirewallRule {
    pub name: String,
    pub direction: String,
    pub action: String,
    pub protocol: String,
    pub local_port: String,
    pub remote_port: String,
    pub program: Option<String>,
    pub enabled: bool,
}

pub async fn scan_firewall_rules() -> Result<FirewallAnalysis, String> {
    let output = probe::run(
        "netsh.exe",
        &[
            "advfirewall",
            "firewall",
            "show",
            "rule",
            "name=all",
            "dir=out",
            "verbose",
        ],
        &[],
        15,
    )
    .await?;
    summarize(&output)
}

fn summarize(output: &str) -> Result<FirewallAnalysis, String> {
    let mut analysis = FirewallAnalysis::default();
    let mut parsed = 0;
    for block in output.split("Rule Name:").skip(1) {
        let mut lines = block.lines();
        let mut rule = FirewallRule {
            name: lines.next().unwrap_or("").trim().into(),
            direction: "Out".into(),
            ..Default::default()
        };
        for line in lines {
            let Some((key, value)) = line.split_once(':') else {
                continue;
            };
            let value = value.trim();
            match key.trim() {
                "Action" => rule.action = value.into(),
                "Protocol" => rule.protocol = value.into(),
                "LocalPort" => rule.local_port = value.into(),
                "RemotePort" => rule.remote_port = value.into(),
                "Program" if !value.is_empty() && !value.eq_ignore_ascii_case("Any") => {
                    rule.program = Some(value.to_lowercase())
                }
                "Enabled" => rule.enabled = value.eq_ignore_ascii_case("yes"),
                _ => {}
            }
        }
        if !rule.action.is_empty() {
            parsed += 1;
            consider(rule, &mut analysis);
        }
    }
    if parsed == 0 {
        return Err(
            "Windows did not return readable outbound firewall rules in the supported format."
                .into(),
        );
    }
    analysis.warnings.push("Flags indicate matching outbound allow rules only. Verify active profiles, addresses and policy precedence separately.".into());
    if !analysis.blocking_rules.is_empty() {
        analysis.warnings.push(format!(
            "{} potential block rules need review against the affected endpoint.",
            analysis.blocking_rules.len()
        ));
    }
    Ok(analysis)
}

fn port_match(spec: &str, port: u16) -> bool {
    spec.split(',').map(str::trim).any(|part| {
        if part.eq_ignore_ascii_case("any") || part.parse::<u16>() == Ok(port) {
            return true
        }
        part.split_once('-').is_some_and(|(start,end)| {
            matches!((start.trim().parse::<u16>(),end.trim().parse::<u16>()),(Ok(a),Ok(b)) if (a..=b).contains(&port))
        })
    })
}

fn consider(rule: FirewallRule, analysis: &mut FirewallAnalysis) {
    if !rule.enabled {
        return;
    }
    let is_gp = |name: &str| {
        ["palo alto networks", "globalprotect", "pangp"]
            .iter()
            .any(|needle| name.to_lowercase().contains(needle))
    };
    let gp_program = rule.program.as_deref().is_some_and(is_gp);
    if gp_program || is_gp(&rule.name) {
        analysis.gp_rules.push(rule.clone());
    }
    if rule.program.is_some() && !gp_program {
        return;
    }
    let proto = rule.protocol.to_ascii_lowercase();
    let any = proto == "any";
    let esp = any || matches!(proto.as_str(), "esp" | "50");
    let tcp = any || matches!(proto.as_str(), "tcp" | "6") && port_match(&rule.remote_port, 443);
    let udp = any || matches!(proto.as_str(), "udp" | "17") && port_match(&rule.remote_port, 4501);
    if rule.action.eq_ignore_ascii_case("allow") {
        analysis.esp_allowed |= esp;
        analysis.tcp_443_allowed |= tcp;
        analysis.udp_4501_allowed |= udp;
    } else if rule.action.eq_ignore_ascii_case("block") && (esp || tcp || udp) {
        analysis.blocking_rules.push(rule);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_ports_ranges_and_protocols_matter() {
        assert!(port_match("80,440-445", 443));
        assert!(!port_match("1443,4430", 443));
        let rules = "Rule Name: unrelated\nEnabled: Yes\nAction: Allow\nProtocol: UDP\nRemotePort: 443\n\
                     Rule Name: GP\nEnabled: Yes\nAction: Block\nProtocol: TCP\nRemotePort: 440-445\n\
                     Rule Name: unrelated\nEnabled: Yes\nAction: Block\nProtocol: Any\nProgram: other.exe";
        let data = summarize(rules).unwrap();
        assert_eq!(data.blocking_rules.len(), 1);
        assert!(!data.tcp_443_allowed);
        assert!(!data.udp_4501_allowed);
        assert!(!data.esp_allowed);
        assert!(summarize("unrecognized output").is_err());
    }
}
