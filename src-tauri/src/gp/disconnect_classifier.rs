use crate::models::log_entry::LogEntry;
use crate::models::session::StateTransitionRecord;
use chrono::{DateTime, TimeDelta, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DisconnectCause {
    IdleTimeout,
    CredentialExpiry,
    NetworkChange,
    SleepWakeFailure,
    GatewayUnreachable,
    AdminDisconnect,
    HipFailure,
    KeepaliveFailure,
    TunnelRekeyFailure,
    UserInitiated,
    Unknown,
}

impl std::fmt::Display for DisconnectCause {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::IdleTimeout => write!(f, "IdleTimeout"),
            Self::CredentialExpiry => write!(f, "CredentialExpiry"),
            Self::NetworkChange => write!(f, "NetworkChange"),
            Self::SleepWakeFailure => write!(f, "SleepWakeFailure"),
            Self::GatewayUnreachable => write!(f, "GatewayUnreachable"),
            Self::AdminDisconnect => write!(f, "AdminDisconnect"),
            Self::HipFailure => write!(f, "HipFailure"),
            Self::KeepaliveFailure => write!(f, "KeepaliveFailure"),
            Self::TunnelRekeyFailure => write!(f, "TunnelRekeyFailure"),
            Self::UserInitiated => write!(f, "UserInitiated"),
            Self::Unknown => write!(f, "Unknown"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DisconnectEvent {
    pub timestamp: DateTime<Utc>,
    pub cause: DisconnectCause,
    pub confidence: f64,
    pub contributing_logs: Vec<String>,
    pub description: String,
    pub duration_connected_secs: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DisconnectStats {
    pub total_disconnects: usize,
    pub by_cause: Vec<(String, usize)>,
    pub mtbf_secs: Option<f64>,
    pub clusters: Vec<DisconnectCluster>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DisconnectCluster {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub count: usize,
    pub primary_cause: String,
}

/// Sort by event time once. A cause must have evidence in a single line.
/// Preserve only the actual disconnect and the nearest supporting line,
/// even when thousands of debug messages have the same timestamp.
pub fn classify_disconnects(entries: &[LogEntry]) -> Vec<DisconnectEvent> {
    let mut ordered: Vec<_> = entries.iter().collect();
    ordered.sort_by_key(|e| e.timestamp);
    let mut disconnects = Vec::new();
    let mut hints = Vec::new();
    for (index, entry) in ordered.iter().enumerate() {
        let msg = entry.message.to_ascii_lowercase();
        let disconnect = is_disconnect(&msg);
        if let Some(cause) = cause_hint(&msg, disconnect) {
            hints.push((index, cause));
        }
        if disconnect {
            disconnects.push(index);
        }
    }

    disconnects
        .into_iter()
        .map(|index| {
            let entry = ordered[index];
            let next = hints.partition_point(|(hint, _)| *hint <= index);
            let before = next
                .checked_sub(1)
                .map(|n| &hints[n])
                .filter(|(i, _)| entry.timestamp - ordered[*i].timestamp <= TimeDelta::seconds(30));
            let after = hints
                .get(next)
                .filter(|(i, _)| ordered[*i].timestamp - entry.timestamp <= TimeDelta::seconds(5));
            let mut contributing_logs = vec![entry.id.to_string()];
            let (cause, confidence) = if let Some((i, evidence)) = before.or(after) {
                if *i != index {
                    contributing_logs.push(ordered[*i].id.to_string());
                }
                evidence.clone()
            } else {
                (DisconnectCause::Unknown, 0.3)
            };

            DisconnectEvent {
                timestamp: entry.timestamp,
                cause,
                confidence,
                contributing_logs,
                description: entry.message.clone(),
                duration_connected_secs: None,
            }
        })
        .collect()
}

fn is_disconnect(msg: &str) -> bool {
    if [
        "disconnect button",
        "disconnect option",
        "disconnect timeout",
        "allow disconnect",
        "allow user to disconnect",
        "disconnect reason setting",
        "not disconnected",
        "already disconnected",
        "disconnected state",
        "do not disconnect",
        "disconnect is disabled",
        "disconnect failed",
        "failed to disconnect",
        "no disconnect",
        "disconnected -> connected",
        "from disconnected to",
        "from disconnected ->",
    ]
    .iter()
    .any(|fragment| msg.contains(fragment))
    {
        return false;
    }
    [
        "disconnected",
        "vpn disconnect",
        "gateway disconnect",
        "tunnel disconnect",
        "disconnect initiated",
        "disconnect requested",
        "disconnect from",
        "disconnecting",
        "connection lost",
        "tunnel down",
        "vpn connection terminated",
        "disconnect due to",
        "disconnect reason",
        "user disconnect",
        "admin disconnect",
    ]
    .iter()
    .any(|fragment| msg.contains(fragment))
        || msg.trim() == "disconnect"
}

fn cause_hint(msg: &str, disconnect: bool) -> Option<(DisconnectCause, f64)> {
    use DisconnectCause::*;
    let failure = msg.contains("fail") || msg.contains("timeout") || msg.contains("timed out");
    let hint = if disconnect && (msg.contains("admin disconnect") || msg.contains("by admin")) {
        (AdminDisconnect, 0.9)
    } else if disconnect
        && (msg.contains("user disconnect")
            || msg.contains("by user")
            || msg.contains("user initiated"))
    {
        (UserInitiated, 0.9)
    } else if msg.contains("hip ") && (failure || msg.contains("non-compliant")) {
        (HipFailure, 0.85)
    } else if msg.contains("idle timeout") || msg.contains("idle time expired") {
        (IdleTimeout, 0.95)
    } else if (msg.contains("credential") || msg.contains("token")) && msg.contains("expir") {
        (CredentialExpiry, 0.9)
    } else if (msg.contains("keepalive") || msg.contains("keep-alive")) && failure {
        (KeepaliveFailure, 0.8)
    } else if msg.contains("rekey") && failure {
        (TunnelRekeyFailure, 0.85)
    } else if msg.contains("gateway")
        && (msg.contains("unreachable") || msg.contains("unavailable"))
    {
        (GatewayUnreachable, 0.8)
    } else if msg.contains("sleep")
        || msg.contains("hibernate")
        || msg.contains("resume")
        || msg.contains("wake")
    {
        (SleepWakeFailure, 0.75)
    } else if msg.contains("adapter change")
        || msg.contains("network change")
        || msg.contains("interface change")
    {
        (NetworkChange, 0.8)
    } else {
        return None;
    };
    Some(hint)
}

/// Compute disconnect statistics including MTBF and clusters
pub fn compute_disconnect_stats(events: &[DisconnectEvent]) -> DisconnectStats {
    let mut by_cause = std::collections::BTreeMap::<String, usize>::new();
    for event in events {
        *by_cause.entry(event.cause.to_string()).or_insert(0) += 1;
    }

    // Compute MTBF (Mean Time Between Failures)
    let mtbf = if events.len() >= 2 {
        let total_span = (events.last().unwrap().timestamp - events.first().unwrap().timestamp)
            .num_seconds() as f64;
        Some(total_span / (events.len() - 1) as f64)
    } else {
        None
    };

    // Detect clusters: 3+ disconnects within 10 minutes
    let clusters = detect_clusters(events, TimeDelta::minutes(10), 3);

    DisconnectStats {
        total_disconnects: events.len(),
        by_cause: by_cause.into_iter().collect(),
        mtbf_secs: mtbf,
        clusters,
    }
}

fn detect_clusters(
    events: &[DisconnectEvent],
    window: TimeDelta,
    min_count: usize,
) -> Vec<DisconnectCluster> {
    let mut clusters = Vec::new();
    let mut i = 0;

    while i < events.len() {
        let start = events[i].timestamp;
        let mut j = i + 1;

        while j < events.len() && events[j].timestamp - start <= window {
            j += 1;
        }

        let count = j - i;
        if count >= min_count {
            clusters.push(DisconnectCluster {
                start,
                end: events[j - 1].timestamp,
                count,
                primary_cause: events[i].cause.to_string(),
            });
            i = j;
        } else {
            i += 1;
        }
    }

    clusters
}

/// Enrich disconnect events with connection duration by cross-referencing state transitions.
/// For each disconnect, find the most recent "connected" transition before it and compute the duration.
pub fn enrich_with_durations(
    disconnects: &mut [DisconnectEvent],
    transitions: &[StateTransitionRecord],
) {
    // Find timestamps when state transitioned TO "connected"
    let mut connected_times: Vec<DateTime<Utc>> = transitions
        .iter()
        .filter(|t| t.current_state == "connected")
        .filter_map(|t| {
            chrono::DateTime::parse_from_rfc3339(&t.timestamp)
                .map(|dt| dt.with_timezone(&Utc))
                .ok()
        })
        .collect();

    connected_times.sort_unstable();
    for disconnect in disconnects.iter_mut() {
        let index = connected_times.partition_point(|ct| *ct < disconnect.timestamp);
        if let Some(previous) = index.checked_sub(1) {
            let duration = (disconnect.timestamp - connected_times[previous]).num_seconds();
            if duration > 0 {
                disconnect.duration_connected_secs = Some(duration as u64);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::log_entry::{LogEntry, LogMetadata, LogSeverity, LogSource};
    use uuid::Uuid;

    fn make_entry(timestamp: DateTime<Utc>, message: &str) -> LogEntry {
        LogEntry {
            id: Uuid::new_v4(),
            timestamp,
            source: LogSource::PanGPA,
            severity: LogSeverity::Error,
            message: message.to_string(),
            raw_line: message.to_string(),
            metadata: LogMetadata::default(),
            line_number: 0,
        }
    }

    #[test]
    fn test_classify_idle_timeout() {
        let now = Utc::now();
        let entries = vec![
            make_entry(now - TimeDelta::seconds(5), "idle timeout reached"),
            make_entry(now, "VPN disconnect initiated"),
        ];
        let result = classify_disconnects(&entries);
        assert_eq!(result.len(), 1);
        assert!(matches!(result[0].cause, DisconnectCause::IdleTimeout));
        assert!(result[0].confidence > 0.9);
    }

    #[test]
    fn test_classify_network_change() {
        let now = Utc::now();
        let entries = vec![
            make_entry(
                now - TimeDelta::seconds(2),
                "network change detected on adapter",
            ),
            make_entry(now, "tunnel down - disconnect"),
        ];
        let result = classify_disconnects(&entries);
        assert_eq!(result.len(), 1);
        assert!(matches!(result[0].cause, DisconnectCause::NetworkChange));
    }

    #[test]
    fn test_disconnect_stats() {
        let now = Utc::now();
        let events = vec![
            DisconnectEvent {
                timestamp: now - TimeDelta::minutes(30),
                cause: DisconnectCause::IdleTimeout,
                confidence: 0.95,
                contributing_logs: vec![],
                description: "idle disconnect".to_string(),
                duration_connected_secs: None,
            },
            DisconnectEvent {
                timestamp: now - TimeDelta::minutes(15),
                cause: DisconnectCause::NetworkChange,
                confidence: 0.8,
                contributing_logs: vec![],
                description: "network change disconnect".to_string(),
                duration_connected_secs: None,
            },
            DisconnectEvent {
                timestamp: now,
                cause: DisconnectCause::IdleTimeout,
                confidence: 0.95,
                contributing_logs: vec![],
                description: "idle disconnect".to_string(),
                duration_connected_secs: None,
            },
        ];
        let stats = compute_disconnect_stats(&events);
        assert_eq!(stats.total_disconnects, 3);
        assert!(stats.mtbf_secs.is_some());
    }

    #[test]
    fn reversed_logs_use_local_evidence_and_positive_intervals() {
        let now = Utc::now();
        let entries = vec![
            make_entry(now, "User disconnected"),
            make_entry(now - TimeDelta::seconds(5), "allow user to disconnect"),
            make_entry(now - TimeDelta::seconds(12), "Disconnect button enabled"),
            make_entry(now - TimeDelta::minutes(2), "Tunnel down"),
            make_entry(now - TimeDelta::minutes(2), "Keepalive failed"),
            make_entry(now - TimeDelta::minutes(3), "Admin signed in"),
        ];
        let events = classify_disconnects(&entries);
        assert_eq!(events.len(), 2);
        assert!(matches!(events[0].cause, DisconnectCause::KeepaliveFailure));
        assert!(matches!(events[1].cause, DisconnectCause::UserInitiated));
        assert_eq!(compute_disconnect_stats(&events).mtbf_secs, Some(120.0));
    }

    #[test]
    fn unrelated_context_cannot_manufacture_a_cause() {
        let now = Utc::now();
        let entries = vec![
            make_entry(now - TimeDelta::seconds(31), "Idle timeout reached"),
            make_entry(now, "HIP sent"),
            make_entry(now, "DNS lookup failed"),
            make_entry(now, "User signed in"),
            make_entry(now, "Tunnel down"),
        ];
        let events = classify_disconnects(&entries);
        assert!(matches!(events[0].cause, DisconnectCause::Unknown));
        assert_eq!(events[0].contributing_logs.len(), 1);
    }

    #[test]
    fn evidence_size_stays_bounded_in_a_dense_burst() {
        let now = Utc::now();
        let entries: Vec<_> = (0..2_000).map(|_| make_entry(now, "Tunnel down")).collect();
        let events = classify_disconnects(&entries);
        assert!(events
            .iter()
            .all(|event| event.contributing_logs.len() <= 2));
    }
}
