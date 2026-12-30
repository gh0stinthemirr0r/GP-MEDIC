use super::probe;
use chrono::Utc;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClockSkewResult {
    pub local_time: String,
    pub ntp_time: Option<String>,
    pub skew_seconds: Option<f64>,
    pub skew_acceptable: bool,
    pub ntp_server: String,
    pub domain_controller_time: Option<String>,
    pub dc_skew_seconds: Option<f64>,
    pub warnings: Vec<String>,
}

pub async fn check_clock_skew() -> Result<ClockSkewResult, String> {
    // Use the endpoint's configured Windows time source, never an implicit
    // public NTP server or a loopback self-comparison.
    let source = probe::run("w32tm.exe", &["/query", "/source"], &[], 6).await?;
    let server = source.trim().split(',').next().unwrap_or("").trim();
    probe::check_host(server).map_err(|_|"Windows Time has no usable network source. Verify the time service and synchronization policy.")?;
    if server.eq_ignore_ascii_case("localhost")
        || server
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
    {
        return Err("Clock drift cannot be measured against a local source.".into());
    }
    let output = probe::run(
        "w32tm.exe",
        &[
            "/stripchart",
            &format!("/computer:{server}"),
            "/samples:3",
            "/dataonly",
        ],
        &[],
        15,
    )
    .await?;
    let skew =
        median_skew(&output).ok_or("No usable time samples. Check Windows Time and NTP access.")?;
    let now = Utc::now();
    let mut warnings = vec![];
    if skew.abs() >= 60.0 {
        warnings.push(format!("Clock offset is {skew:.1} seconds. Check the allowed sign-in window and synchronize Windows Time through the approved source."));
    }
    Ok(ClockSkewResult {
        local_time: now.to_rfc3339(),
        ntp_time: now
            .checked_add_signed(chrono::Duration::milliseconds((skew * 1000.0) as i64))
            .map(|t| t.to_rfc3339()),
        skew_seconds: Some(skew),
        skew_acceptable: skew.abs() < 300.0,
        ntp_server: server.into(),
        domain_controller_time: None,
        dc_skew_seconds: None,
        warnings,
    })
}

fn median_skew(text: &str) -> Option<f64> {
    let mut samples: Vec<f64> = text
        .lines()
        .filter_map(|line| {
            let value = line.split_once(',')?.1.trim().strip_suffix('s')?.trim();
            if !value.starts_with(['+', '-']) {
                return None;
            }
            let sample: f64 = value.replace(',', ".").parse().ok()?;
            sample.is_finite().then_some(sample)
        })
        .collect();
    samples.sort_by(f64::total_cmp);
    let n = samples.len();
    (n > 0).then(|| (samples[(n - 1) / 2] + samples[n / 2]) / 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_time_offsets_and_excludes_errors() {
        assert_eq!(
            median_skew("13:30, error: 0x1\n13:31, +00.45s\n13:32, -0,10s\n13:33, +30.1s"),
            Some(0.45)
        );
        assert_eq!(median_skew("time service unavailable"), None);
    }
}
