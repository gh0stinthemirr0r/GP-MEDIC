use super::probe;
use crate::models::diagnostic::*;
use chrono::Utc;
use serde::Deserialize;
use std::net::IpAddr;

#[derive(Deserialize)]
struct Answer {
    name: String,
    answers: Vec<String>,
    latency_ms: f64,
    error: Option<String>,
}

async fn query_resolver(
    domains: &[String],
    server: &str,
    gp: bool,
    context: VpnContext,
) -> Vec<DnsQueryResult> {
    // Batch by resolver to amortize PowerShell startup. No fallback to a public resolver.
    let response = probe::powershell::<Vec<Answer>>(
        include_str!("dns.ps1"),
        &[("GP_SERVER", server), ("GP_DOMAINS", &domains.join(","))],
        30,
    )
    .await;
    let failed = response.is_err();
    let answers = response.unwrap_or_else(|error| {
        domains
            .iter()
            .map(|domain| Answer {
                name: domain.clone(),
                answers: vec![],
                latency_ms: 0.0,
                error: Some(error.clone()),
            })
            .collect()
    });
    answers
        .into_iter()
        .map(|answer| {
            let status = if failed {
                DiagnosticStatus::Error
            } else if answer.error.is_some() {
                DiagnosticStatus::Fail
            } else if answer.answers.is_empty() {
                DiagnosticStatus::Warning
            } else {
                DiagnosticStatus::Pass
            };
            DnsQueryResult {
                query_name: answer.name,
                record_type: "A".into(),
                resolver: if server.is_empty() {
                    "Windows default".into()
                } else {
                    server.to_string()
                },
                resolver_label: if gp {
                    "GP DNS".into()
                } else {
                    "System DNS".into()
                },
                answers: answer.answers,
                latency_ms: answer.latency_ms,
                status,
                error: answer.error,
                vpn_context: context.clone(),
                timestamp: Utc::now(),
            }
        })
        .collect()
}

pub async fn run_dns_analysis(
    domains: &[String],
    gp_dns_servers: &[String],
    system_dns_servers: &[String],
    vpn_context: VpnContext,
) -> Result<DnsAnalysisResult, String> {
    if !(1..=10).contains(&domains.len())
        || gp_dns_servers.len() + system_dns_servers.len().max(1) > 6
    {
        return Err("Choose 1–10 domains and up to six resolvers.".into());
    }
    for name in domains {
        probe::check_host(name)?;
        if name.parse::<IpAddr>().is_ok() {
            return Err("Provide a DNS name for the A record lookup.".into());
        }
    }
    let mut servers = Vec::new();
    for (gp, group) in [(true, gp_dns_servers), (false, system_dns_servers)] {
        for server in group {
            let ip = server
                .parse::<IpAddr>()
                .map_err(|_| "DNS server must be a single IP address.")?;
            if !servers.contains(&(gp, ip.to_string())) {
                servers.push((gp, ip.to_string()));
            }
        }
    }
    if system_dns_servers.is_empty() {
        servers.push((false, String::new()));
    }
    let jobs = servers
        .iter()
        .map(|(gp, server)| query_resolver(domains, server, *gp, vpn_context.clone()));
    let batches = futures::future::join_all(jobs).await;
    let queries: Vec<_> = batches.into_iter().flatten().collect();
    if queries.iter().all(|q| q.status == DiagnosticStatus::Error) {
        return Err(queries
            .first()
            .and_then(|q| q.error.clone())
            .unwrap_or_else(|| "No DNS results available.".into()));
    }
    let mismatches = domains
        .iter()
        .filter_map(|name| {
            let addresses = |label| {
                queries
                    .iter()
                    .filter(|q| q.query_name == *name && q.resolver_label == label)
                    .flat_map(|q| q.answers.clone())
                    .collect()
            };
            compare(name, addresses("GP DNS"), addresses("System DNS"))
        })
        .collect();
    Ok(DnsAnalysisResult {
        queries,
        // An explicit comparison cannot prove where the system sends real app traffic.
        // Only an observed unintended query on the wrong interface would prove a leak.
        dns_leak_detected: false,
        nrpt_rules: read_nrpt_rules(),
        mismatches,
    })
}

fn compare(domain: &str, mut gp: Vec<String>, mut system: Vec<String>) -> Option<DnsMismatch> {
    for answers in [&mut gp, &mut system] {
        answers.sort();
        answers.dedup();
    }
    if gp.is_empty() || system.is_empty() || gp == system {
        return None;
    }
    Some(DnsMismatch {
        domain: domain.into(),
        gp_result: gp,
        system_result: system,
        severity: DiagnosticStatus::Warning,
    })
}

fn read_nrpt_rules() -> Vec<NrptRule> {
    let mut rules = Vec::new();
    let root = winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE);
    for path in [
        r"SOFTWARE\Policies\Microsoft\Windows NT\DNSClient\DnsPolicyConfig",
        r"SYSTEM\CurrentControlSet\Services\Dnscache\Parameters\DnsPolicyConfig",
    ] {
        let Ok(key) = root.open_subkey(path) else {
            continue;
        };
        for name in key.enum_keys().flatten() {
            let Ok(item) = key.open_subkey(name) else {
                continue;
            };
            let names = item
                .get_value::<Vec<String>, _>("Name")
                .or_else(|_| item.get_value::<String, _>("Name").map(|s| vec![s]))
                .unwrap_or_default();
            let servers: String = item.get_value("GenericDNSServers").unwrap_or_default();
            for namespace in names.into_iter().filter(|s| !s.is_empty()) {
                rules.push(NrptRule {
                    namespace,
                    dns_servers: servers
                        .split([';', ',', ' '])
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .collect(),
                    is_direct_access: item.get_value::<u32, _>("DirectAccessEnabled").unwrap_or(0)
                        == 1,
                });
            }
        }
    }
    rules
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_robin_and_duplicates_are_not_mismatches() {
        assert!(compare(
            "a",
            vec!["a".into(), "b".into()],
            vec!["b".into(), "a".into(), "a".into()]
        )
        .is_none());
        assert!(compare("a", vec!["a".into()], vec![]).is_none());
        assert!(compare("a", vec!["10.1.2.3".into()], vec!["192.0.2.1".into()]).is_some());
    }

    #[tokio::test]
    async fn invalid_resolver_fails_before_queries() {
        let result = run_dns_analysis(
            &["vpn.test".into()],
            &["dns.test".into()],
            &[],
            VpnContext::Unknown,
        )
        .await;
        assert!(result.is_err());
    }
}
