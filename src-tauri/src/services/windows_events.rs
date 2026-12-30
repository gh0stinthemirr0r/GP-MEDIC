use crate::diagnostics::probe;
use crate::models::log_entry::{LogEntry, LogMetadata, LogSeverity, LogSource};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use uuid::Uuid;

// One local, read-only process. Use numeric levels and UTC timestamps to avoid
// dependencies on localized event descriptions or language-specific dates.
// https://learn.microsoft.com/powershell/module/microsoft.powershell.diagnostics/get-winevent
const QUERY: &str = r#"
$since = (Get-Date).AddHours(-[int]$env:GP_EVENT_HOURS)
$channels = @(
    'System', 'Application',
    'Microsoft-Windows-NCSI/Operational',
    'Microsoft-Windows-NetworkProfile/Operational',
    'Microsoft-Windows-Dhcp-Client/Admin',
    'Microsoft-Windows-DNS-Client/Operational',
    'Microsoft-Windows-WLAN-AutoConfig/Operational'
)
$failed = @()
$read = 0
$events = @(foreach ($channel in $channels) {
    $label = ($channel -replace '^Microsoft-Windows-', '' -split '/')[0]
    try {
        $log = Get-WinEvent -ListLog $channel -ErrorAction Stop
        if (-not $log.IsEnabled) {
            $failed += "$label (disabled)"
            continue
        }
        $rows = @(Get-WinEvent -FilterHashtable @{ LogName=$channel; StartTime=$since } -MaxEvents 200 -ErrorAction Stop)
    } catch {
        if ($_.FullyQualifiedErrorId -like 'NoMatchingEventsFound*') {
            $read++
        } else {
            $failed += $label
        }
        continue
    }
    $read++
    foreach ($row in $rows) {
        $provider = [string]$row.ProviderName
        $text = [string]$row.Message
        if ($channel -eq 'System' -or $channel -eq 'Application') {
            $gp = ($provider + ' ' + $text) -match 'PanGP|GlobalProtect|Palo Alto Networks'
            $power = $channel -eq 'System' -and (
                ($provider -eq 'Microsoft-Windows-Kernel-Power' -and $row.Id -in 41,42,107,506,507) -or
                ($provider -eq 'Microsoft-Windows-Power-Troubleshooter' -and $row.Id -eq 1) -or
                ($provider -eq 'EventLog' -and $row.Id -in 6005,6006,6008)
            )
            if (-not ($gp -or $power)) { continue }
        }
        $text = ($text -replace '\s+', ' ').Trim()
        if ($text.Length -gt 500) { $text = $text.Substring(0,500) + '...' }
        if (-not $text) { $text = 'Description unavailable' }
        @{
            id = [int]$row.Id
            record = [long]$row.RecordId
            level = [int]$row.Level
            channel = $label
            provider = $provider
            timestamp = $row.TimeCreated.ToUniversalTime().ToString('o')
            message = $text
        }
    }
})
ConvertTo-Json -InputObject @{read=$read; failed=$failed; events=$events} -Depth 4 -Compress
"#;

#[derive(Debug, Deserialize)]
struct WindowsEvent {
    id: u32,
    record: u64,
    channel: String,
    provider: String,
    level: u8,
    timestamp: DateTime<Utc>,
    message: String,
}

#[derive(Debug, Deserialize)]
struct ResultSet {
    read: usize,
    failed: Vec<String>,
    events: Vec<WindowsEvent>,
}

pub async fn query_recent_events(hours_back: u32) -> Result<Vec<LogEntry>, String> {
    if !(1..=168).contains(&hours_back) {
        return Err("Choose a lookback between 1 and 168 hours.".into());
    }
    let hours = hours_back.to_string();
    let result = probe::powershell(QUERY, &[("GP_EVENT_HOURS", &hours)], 15).await?;
    decode(result)
}

fn decode(result: ResultSet) -> Result<Vec<LogEntry>, String> {
    if result.read == 0 {
        return Err(
            "Could not read any event channels. Check Windows Event Log access and service status."
                .into(),
        );
    }
    let mut entries: Vec<_> = result
        .events
        .into_iter()
        .map(|event| LogEntry {
            id: Uuid::new_v4(),
            timestamp: event.timestamp,
            source: LogSource::WindowsEvent,
            severity: match event.level {
                1 => LogSeverity::Critical,
                2 => LogSeverity::Error,
                3 => LogSeverity::Warning,
                5 => LogSeverity::Debug,
                _ => LogSeverity::Info,
            },
            message: format!("[{}:{}] {}", event.channel, event.id, event.message),
            raw_line: event.message,
            metadata: LogMetadata {
                component: Some(event.provider),
                ..Default::default()
            },
            line_number: event.record,
        })
        .collect();
    if !result.failed.is_empty() {
        let warning = format!(
            "Partial Windows event history. Unavailable channels include {}.",
            result.failed.join(", ")
        );
        entries.push(LogEntry {
            id: Uuid::new_v4(),
            timestamp: Utc::now(),
            source: LogSource::System,
            severity: LogSeverity::Warning,
            message: warning.clone(),
            raw_line: warning,
            metadata: LogMetadata::default(),
            line_number: 0,
        });
    }
    entries.sort_by_key(|entry| entry.timestamp);
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn rejects_unbounded_event_windows() {
        for hours in [0, 169, u32::MAX] {
            assert!(query_recent_events(hours)
                .await
                .unwrap_err()
                .contains("168"));
        }
    }

    #[test]
    fn empty_channel_and_total_failure_are_distinct() {
        let result = |read| ResultSet {
            read,
            failed: vec![],
            events: vec![],
        };
        assert!(decode(result(1)).unwrap().is_empty());
        assert!(decode(result(0)).is_err());
    }

    #[test]
    fn partial_event_coverage_preserves_timestamp_and_provider() {
        let data: ResultSet = serde_json::from_str(
            r#"{"read":1,"failed":["WLAN"],"events":[
            {"channel":"System","id":42,"record":9001,"provider":"Kernel-Power","level":3,
             "timestamp":"2025-06-07T00:14:55.1234567Z","message":"Sleep"}
        ]}"#,
        )
        .unwrap();
        let entries = decode(data).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].severity, LogSeverity::Warning);
        assert_eq!(entries[0].timestamp.timestamp_subsec_millis(), 123);
        assert_eq!(
            entries[0].metadata.component.as_deref(),
            Some("Kernel-Power")
        );
        assert_eq!(entries[0].message, "[System:42] Sleep");
        assert_eq!(entries[1].source, LogSource::System);
        assert!(entries[1].message.contains("WLAN"));
    }

    #[tokio::test]
    #[ignore = "explicit local Windows Event Log integration test"]
    async fn local_windows_event_query_round_trips() {
        let entries = query_recent_events(1).await.unwrap();
        assert!(entries.len() <= 7 * 200 + 1);
        assert!(entries
            .windows(2)
            .all(|rows| rows[0].timestamp <= rows[1].timestamp));
    }
}
