use super::probe;
use crate::models::diagnostic::*;
use chrono::Utc;
use serde::Deserialize;

#[derive(Deserialize)]
struct Path {
    interface_name: String,
    system_mtu: u16,
    probes: Vec<MtuProbe>,
}

pub async fn discover_mtu(target: &str, interface_name: &str) -> Result<MtuResult, String> {
    probe::check_host(target)?;
    if interface_name.len() > 256 || interface_name.chars().any(char::is_control) {
        return Err("Invalid interface name.".into());
    }
    let path = probe::powershell::<Path>(
        include_str!("mtu.ps1"),
        &[("GP_HOST", target), ("GP_INTERFACE", interface_name)],
        25,
    )
    .await?;
    summarize(target, path)
}

fn summarize(target: &str, path: Path) -> Result<MtuResult, String> {
    // Every probe size is the complete IP packet. A negative observation is
    // recorded only when the OS explicitly reports PacketTooBig.
    let discovered = path
        .probes
        .iter()
        .filter(|p| p.success)
        .map(|p| p.size)
        .max()
        .ok_or("No successful IPv4 echo response. The path MTU is unknown.")?;
    let rejected = path
        .probes
        .iter()
        .filter(|p| !p.success)
        .map(|p| p.size)
        .min();
    if rejected.is_some_and(|size| discovered.checked_add(1) != Some(size))
        || (rejected.is_none() && discovered != path.system_mtu)
    {
        return Err("Inconsistent MTU responses. Retest on a stable route.".into());
    }
    let fragmented = rejected.is_some();
    Ok(MtuResult {
        target: target.into(),
        interface_name: path.interface_name,
        discovered_mtu: discovered,
        system_mtu: path.system_mtu,
        fragmentation_detected: fragmented,
        recommended_mtu: discovered,
        status: if fragmented {
            DiagnosticStatus::Warning
        } else {
            DiagnosticStatus::Pass
        },
        test_log: path.probes,
        timestamp: Utc::now(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn result(sizes: &[(u16, bool)]) -> Result<MtuResult, String> {
        summarize(
            "vpn.test",
            Path {
                interface_name: "Ethernet".into(),
                system_mtu: 1500,
                probes: sizes
                    .iter()
                    .map(|(size, success)| MtuProbe {
                        size: *size,
                        success: *success,
                        latency_ms: None,
                    })
                    .collect(),
            },
        )
    }

    #[test]
    fn only_reports_a_measured_boundary() {
        assert_eq!(result(&[(1500, true)]).unwrap().discovered_mtu, 1500);
        assert!(result(&[(1500, false)]).is_err());
        assert!(result(&[(1500, false), (1400, true)]).is_err());
        let lower = result(&[(1500, false), (1400, true), (1401, false)]).unwrap();
        assert_eq!(lower.recommended_mtu, 1400);
        assert!(lower.fragmentation_detected);
    }
}
