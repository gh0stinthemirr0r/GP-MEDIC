use crate::models::log_entry::*;
use chrono::{DateTime, Local, NaiveDate, TimeZone, Utc};
use regex::Regex;
use std::net::IpAddr;
use std::sync::LazyLock;
use uuid::Uuid;

// Windows has used both severity-before-time and time-before-severity layouts.
// https://knowledgebase.paloaltonetworks.com/KCSArticleDetail?id=kA14u000000HEL4CAO
// https://knowledgebase.paloaltonetworks.com/KCSArticleDetail?id=kA14u000000sdPhCAI
static FORMATS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    let clock = r"(?P<month>[0-9]{1,2})/(?P<day>[0-9]{1,2})/(?P<year>[0-9]{2}|[0-9]{4})\s+
        (?P<hour>[0-9]{1,2}):(?P<min>[0-9]{2}):(?P<sec>[0-9]{2})(?:[:.](?P<ms>[0-9]{1,3}))?";
    let process = r"\(?(?:P(?P<pid>[0-9]+)-)?T(?P<tid>[0-9]+)\)?\s*";
    let level = r"(?P<severity>[a-zA-Z]+)\s*\(\s*[0-9]+\s*\)\s*:\s*";
    [
        format!(r"{process}{level}{clock}\s+"),
        format!(r"{process}{clock}\s+{level}"),
        format!(
            r"\((?P<severity>[DIWECF])\)\s+{clock}\s+
            (?P<component>\w+)?(?:\((?P<pid>[0-9]+):(?P<tid>[0-9]+)\))?\s*[-–]\s*"
        ),
        format!(r"{clock}\s+\[(?P<severity>\w+)\s*\]\s+"),
    ]
    .into_iter()
    .map(|prefix| Regex::new(&format!(r"(?x)^{prefix}(?P<message>.*)$")).expect("GP log layout"))
    .collect()
});

static IP_REGEX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:\b(?:[0-9]{1,3}\.){3}[0-9]{1,3}\b|[0-9a-f:]*:[0-9a-f:]*:[0-9a-f:]*)")
        .expect("IP token")
});

static ERROR_CODE_REGEX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\b(?:(0x[0-9a-f]{1,16})|(?:error|err|errno|winerror)\s*(?:code\s*)?[:=>]?\s*(-?[0-9]+))\b",
    )
    .expect("error code")
});

/// Parse an incoming live line. Disk snapshots supply the file timestamp
/// explicitly so old unrecognized lines are not reported as new events.
pub fn parse_gp_log_line(line: &str, source: LogSource, line_number: u64) -> Option<LogEntry> {
    parse_gp_log_line_at(line, source, line_number, Utc::now())
}

pub(crate) fn parse_gp_log_line_at(
    line: &str,
    source: LogSource,
    line_number: u64,
    fallback: DateTime<Utc>,
) -> Option<LogEntry> {
    let raw_line = line
        .trim_end_matches(['\r', '\n'])
        .trim_start_matches('\u{feff}');
    let line = raw_line.trim();
    if line.is_empty() {
        return None;
    }
    let parsed = FORMATS.iter().find_map(|re| re.captures(line));
    let (timestamp, severity, message, metadata) = if let Some(caps) = parsed {
        let severity = match caps["severity"].to_ascii_lowercase().as_str() {
            "d" | "debug" | "debuglevel" | "dump" | "trace" => LogSeverity::Debug,
            "w" | "warn" | "warning" => LogSeverity::Warning,
            "e" | "error" => LogSeverity::Error,
            "c" | "f" | "critical" | "fatal" => LogSeverity::Critical,
            _ => LogSeverity::Info,
        };
        let message = caps.name("message")?.as_str();
        let mut metadata = extract_metadata(message);
        metadata.pid = numeric(&caps, "pid");
        metadata.tid = numeric(&caps, "tid");
        metadata.component = caps.name("component").map(|m| m.as_str().into());
        let timestamp = parse_time(&caps).unwrap_or_else(|| {
            metadata.component = Some("Timestamp unavailable".into());
            fallback
        });
        (timestamp, severity, message, metadata)
    } else {
        let mut metadata = extract_metadata(line);
        metadata.component = Some("Unparsed line".into());
        (fallback, LogSeverity::Debug, line, metadata)
    };
    Some(LogEntry {
        id: Uuid::new_v4(),
        timestamp,
        source,
        severity,
        message: message.to_owned(),
        raw_line: raw_line.to_owned(),
        metadata,
        line_number,
    })
}

fn numeric(caps: &regex::Captures, field: &str) -> Option<u32> {
    caps.name(field)?.as_str().parse().ok()
}

fn parse_time(caps: &regex::Captures) -> Option<DateTime<Utc>> {
    let year = numeric(caps, "year")? as i32;
    let year = if caps["year"].len() == 2 {
        2000 + year
    } else {
        year
    };
    let date = NaiveDate::from_ymd_opt(year, numeric(caps, "month")?, numeric(caps, "day")?)?;
    let ms = caps.name("ms").map(|s| s.as_str()).unwrap_or("0");
    let ms = ms.parse::<u32>().ok()? * 10u32.pow(3 - ms.len() as u32);
    let time = date.and_hms_milli_opt(
        numeric(caps, "hour")?,
        numeric(caps, "min")?,
        numeric(caps, "sec")?,
        ms,
    )?;
    // GP text logs omit a UTC offset. Interpret these as endpoint wall time
    // and use the earlier occurrence for a repeated autumn hour.
    Local
        .from_local_datetime(&time)
        .earliest()
        .map(|stamp| stamp.with_timezone(&Utc))
}

fn extract_metadata(message: &str) -> LogMetadata {
    LogMetadata {
        ip_addresses: IP_REGEX
            .find_iter(message)
            .filter_map(|m| m.as_str().parse::<IpAddr>().ok())
            .take(32)
            .map(|ip| ip.to_string())
            .collect(),
        error_codes: ERROR_CODE_REGEX
            .captures_iter(message)
            .filter_map(|capture| capture.get(1).or_else(|| capture.get(2)))
            .take(32)
            .map(|m| m.as_str().to_string())
            .collect(),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Datelike, Timelike};

    #[test]
    fn parse_standard_format() {
        let line =
            "(I) 07/15/2024 14:32:01:456 PanTunnel(1234:5678) - Tunnel established to 10.0.0.1";
        let entry = parse_gp_log_line(line, LogSource::PanGPS, 1).unwrap();
        assert_eq!(entry.severity, LogSeverity::Info);
        assert_eq!(entry.metadata.component.as_deref(), Some("PanTunnel"));
        assert!(entry
            .metadata
            .ip_addresses
            .contains(&"10.0.0.1".to_string()));
    }

    #[test]
    fn parse_error_line() {
        let line = "(E) 03/20/2024 09:15:33:102 PanAuth(4567:8901) - Authentication failed with error code: 0x80070005";
        let entry = parse_gp_log_line(line, LogSource::PanGPA, 42).unwrap();
        assert_eq!(entry.severity, LogSeverity::Error);
        assert_eq!(entry.metadata.error_codes, vec!["0x80070005"]);
        let xml = extract_metadata("<error>2064</error>");
        assert_eq!(xml.error_codes, vec!["2064"]);
    }

    #[test]
    fn windows_formats_preserve_identity_time_and_level() {
        for prefix in [
            "(P102-T305)Error( 187): 02/15/25 12:34:56:007",
            "P102-T305 02/15/2025 12:34:56.007 Error(12):",
        ] {
            let line = format!("\u{feff}{prefix} DNS lookup failed with error 11001\r\n");
            let entry = parse_gp_log_line(&line, LogSource::PanGPS, 2).unwrap();
            assert_eq!(entry.severity, LogSeverity::Error);
            assert_eq!(entry.metadata.pid, Some(102));
            assert_eq!(entry.metadata.tid, Some(305));
            assert_eq!(entry.message, "DNS lookup failed with error 11001");
            assert_eq!(entry.metadata.error_codes, vec!["11001"]);
            let local = entry.timestamp.with_timezone(&Local);
            assert_eq!(
                (local.year(), local.hour(), local.nanosecond()),
                (2025, 12, 7_000_000)
            );
        }
        let warning = "(T42)Warn( 39): 12/31/23 17:22:30:000 Tunnel lost";
        let entry = parse_gp_log_line(warning, LogSource::PanGPA, 4).unwrap();
        assert_eq!(entry.severity, LogSeverity::Warning);
        assert_eq!(entry.metadata.pid, None);
        assert_eq!(entry.metadata.tid, Some(42));
    }

    #[test]
    fn parse_alternate_and_malformed_messages() {
        let line = "07/15/2024 14:32:01:456 [WARNING] IPs [2001:db8::1] 999.0.0.1 port 10443";
        let entry = parse_gp_log_line(line, LogSource::PanGPA, 1).unwrap();
        assert_eq!(entry.severity, LogSeverity::Warning);
        assert_eq!(entry.metadata.ip_addresses, vec!["2001:db8::1"]);
        assert!(entry.metadata.error_codes.is_empty());
        let fallback = DateTime::<Utc>::UNIX_EPOCH;
        let invalid = "(T1)Error(1): 13/34/25 99:00:00:000 Bad calendar";
        let entry = parse_gp_log_line_at(invalid, LogSource::PanGPS, 5, fallback).unwrap();
        assert_eq!(entry.timestamp, fallback);
        assert_eq!(
            entry.metadata.component.as_deref(),
            Some("Timestamp unavailable")
        );
        assert_eq!(entry.severity, LogSeverity::Error);
        assert!(parse_gp_log_line(" \r\n", LogSource::PanGPHip, 0).is_none());
    }
}
