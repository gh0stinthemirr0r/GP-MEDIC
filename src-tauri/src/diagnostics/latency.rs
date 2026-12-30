use super::probe;
use crate::models::diagnostic::*;
use chrono::Utc;
use serde::Deserialize;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct LatencyConfig {
    pub count: u32,
    pub interval: Duration,
    pub timeout: Duration,
    pub payload_size: usize,
}

impl Default for LatencyConfig {
    fn default() -> Self {
        Self {
            count: 20,
            interval: Duration::from_millis(200),
            timeout: Duration::from_millis(1200),
            payload_size: 56,
        }
    }
}

#[derive(Deserialize)]
struct Observations {
    sent: u32,
    samples: Vec<f64>,
}

// Use Windows' ICMP APIs for IPv4 and IPv6, without opening a raw socket
// (which would require elevating the whole desktop app).
pub async fn profile(
    target: &PingTarget,
    config: &LatencyConfig,
    vpn_context: VpnContext,
) -> Result<LatencyResult, String> {
    probe::check_host(&target.host)?;
    if !(1..=100).contains(&config.count) || config.payload_size > 1400 {
        return Err("Choose 1–100 samples with a payload of up to 1400 bytes.".into());
    }
    let result: Observations = probe::powershell(
        include_str!("latency.ps1"),
        &[
            ("GP_HOST", &target.host),
            ("GP_COUNT", &config.count.to_string()),
            ("GP_SIZE", &config.payload_size.to_string()),
            (
                "GP_INTERVAL",
                &config.interval.as_millis().min(1000).to_string(),
            ),
            (
                "GP_TIMEOUT",
                &config.timeout.as_millis().clamp(100, 3000).to_string(),
            ),
        ],
        40,
    )
    .await?;
    let mut summary = calculate_latency_result(target, &result.samples, result.sent, vpn_context);
    if result.sent < config.count && summary.status == DiagnosticStatus::Pass {
        summary.status = DiagnosticStatus::Warning;
    }
    Ok(summary)
}

pub async fn run_latency_profile(
    target: &PingTarget,
    config: &LatencyConfig,
    vpn_context: VpnContext,
) -> LatencyResult {
    profile(target, config, vpn_context.clone())
        .await
        .unwrap_or_else(|_| unavailable(target, vpn_context))
}

pub(crate) fn unavailable(target: &PingTarget, context: VpnContext) -> LatencyResult {
    calculate_latency_result(target, &[], 0, context)
}

fn calculate_latency_result(
    target: &PingTarget,
    samples: &[f64],
    packets_sent: u32,
    vpn_context: VpnContext,
) -> LatencyResult {
    let mut sorted = samples.to_vec();
    sorted.sort_by(f64::total_cmp);
    let n = sorted.len();
    let packets_received = n as u32;
    let avg = sorted.iter().sum::<f64>() / n.max(1) as f64;
    let median = if n == 0 {
        0.0
    } else {
        (sorted[(n - 1) / 2] + sorted[n / 2]) / 2.0
    };
    let percentile = |p: usize| {
        sorted
            .get((n * p).div_ceil(100).saturating_sub(1))
            .copied()
            .unwrap_or(0.0)
    };
    // Mean absolute change in successive RTTs. Sorting first would mask spikes.
    let jitter = samples
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .sum::<f64>()
        / n.saturating_sub(1).max(1) as f64;
    let loss =
        100.0 * packets_sent.saturating_sub(packets_received) as f64 / packets_sent.max(1) as f64;
    let status = if packets_sent == 0 {
        DiagnosticStatus::Error
    } else if loss > 20.0 {
        DiagnosticStatus::Fail
    } else if loss > 5.0 || avg > 200.0 || jitter > 50.0 {
        DiagnosticStatus::Warning
    } else {
        DiagnosticStatus::Pass
    };

    LatencyResult {
        target: target.clone(),
        samples: samples.to_vec(),
        min_ms: sorted.first().copied().unwrap_or(0.0),
        max_ms: sorted.last().copied().unwrap_or(0.0),
        avg_ms: avg,
        median_ms: median,
        p95_ms: percentile(95),
        p99_ms: percentile(99),
        jitter_ms: jitter,
        packet_loss_pct: loss,
        packets_sent,
        packets_received,
        status,
        vpn_context,
        timestamp: Utc::now(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summarize(samples: &[f64], sent: u32) -> LatencyResult {
        calculate_latency_result(
            &PingTarget {
                host: "localhost".into(),
                label: "local".into(),
            },
            samples,
            sent,
            VpnContext::Unknown,
        )
    }

    #[test]
    fn distinguishes_unavailable_probe_and_lost_packets() {
        assert_eq!(summarize(&[], 0).status, DiagnosticStatus::Error);
        let result = summarize(&[], 5);
        assert_eq!(result.packet_loss_pct, 100.0);
        assert_eq!(result.status, DiagnosticStatus::Fail);
        assert_eq!(summarize(&[1.0], 1).jitter_ms, 0.0);
    }

    #[test]
    fn percentiles_and_jitter_use_the_correct_order() {
        let result = summarize(&[2.0, 8.0, 3.0, 10.0], 5);
        assert_eq!(result.avg_ms, 5.75);
        assert_eq!(result.median_ms, 5.5);
        assert_eq!(result.p95_ms, 10.0);
        assert_eq!(result.jitter_ms, 6.0);
        assert_eq!(result.packet_loss_pct, 20.0);
        assert_eq!(result.status, DiagnosticStatus::Warning);
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn loopback_ping() {
        let target = PingTarget {
            host: "127.0.0.1".into(),
            label: "local".into(),
        };
        let config = LatencyConfig {
            count: 1,
            ..Default::default()
        };
        let result = profile(&target, &config, VpnContext::OffVpn).await.unwrap();
        assert_eq!(result.packets_received, 1);
    }
}
