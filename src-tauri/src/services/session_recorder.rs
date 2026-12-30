use crate::gp::disconnect_classifier::{
    classify_disconnects, compute_disconnect_stats, enrich_with_durations, DisconnectEvent,
    DisconnectStats,
};
use crate::models::connection::ConnectionStateChange;
use crate::models::log_entry::LogEntry;
use crate::models::session::MonitoringSessionInfo;
use crate::services::db::Database;
use crate::services::event_bus::EventBus;
use crate::services::network_watcher::NetworkChangeEvent;
use anyhow::{ensure, Context, Result};
use chrono::Utc;
use serde::Serialize;
use std::sync::Arc;
use tokio::sync::RwLock;
use uuid::Uuid;

struct ActiveSession {
    session_id: Uuid,
    _lease: std::fs::File,
}

#[derive(Debug, Serialize)]
pub struct SessionDisconnectAnalysis {
    pub events: Vec<DisconnectEvent>,
    pub stats: DisconnectStats,
    pub analyzed_log_count: usize,
    pub analyzed_transition_count: usize,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct MonitoringEvent {
    pub session_id: String,
    pub session_name: String,
}

pub struct SessionRecorder {
    active: RwLock<Option<ActiveSession>>,
    db: Arc<Database>,
    event_bus: EventBus,
}

impl SessionRecorder {
    pub fn new(db: Arc<Database>, event_bus: EventBus) -> Self {
        Self {
            active: RwLock::new(None),
            db,
            event_bus,
        }
    }

    pub async fn start(&self, session_id: Uuid, initial_state: String) -> Result<()> {
        let mut active = self.active.write().await;
        ensure!(active.is_none(), "Another session is already recording");
        let lease = self.db.acquire_recorder()?;
        let name = self
            .db
            .create_monitoring_session(&session_id, &initial_state)
            .await?;
        *active = Some(ActiveSession {
            session_id,
            _lease: lease,
        });
        self.event_bus.emit(
            "gp://monitoring-started",
            &MonitoringEvent {
                session_id: session_id.to_string(),
                session_name: name,
            },
        );
        Ok(())
    }

    pub async fn stop(&self) -> Result<Option<MonitoringSessionInfo>> {
        // Readers hold their lease until each batch is written. A stop waits
        // for those writes, and a failed summary or commit leaves us recording.
        let mut active = self.active.write().await;
        let Some(session) = active.as_ref() else {
            return Ok(None);
        };
        let mut info = self.recording_info(&session.session_id).await?;
        let stopped_at = Utc::now();
        let analysis = self.analyze(&info).await?;
        info.stopped_at = Some(stopped_at);
        info.disconnect_count = analysis.stats.total_disconnects as u64;
        info.is_active = false;
        let summary = serde_json::json!({
            "interrupted": false,
            "started_at": info.started_at,
            "stopped_at": stopped_at,
            "log_entry_count": info.log_entry_count,
            "state_transition_count": info.state_transition_count,
            "disconnect_count": info.disconnect_count,
            "disconnect_events": analysis.events,
            "disconnect_stats": analysis.stats,
            "analyzed_log_count": analysis.analyzed_log_count,
            "analyzed_transition_count": analysis.analyzed_transition_count,
            "truncated": analysis.truncated,
        });
        self.db
            .stop_monitoring_session(&info.session_id, stopped_at, &summary)
            .await?;
        *active = None;
        self.event_bus.emit(
            "gp://monitoring-stopped",
            &MonitoringEvent {
                session_id: info.session_id.to_string(),
                session_name: info.session_name.clone(),
            },
        );
        Ok(Some(info))
    }

    pub async fn disconnect_analysis(&self, id: &Uuid) -> Result<SessionDisconnectAnalysis> {
        let info = self.recording_info(id).await?;
        self.analyze(&info).await
    }

    async fn analyze(&self, info: &MonitoringSessionInfo) -> Result<SessionDisconnectAnalysis> {
        let entries = self.db.analysis_logs(&info.session_id).await?;
        let transitions = self
            .db
            .get_session_state_transitions(&info.session_id)
            .await?;
        let truncated = info.log_entry_count > entries.len() as u64
            || info.state_transition_count > transitions.len() as u64;
        Ok(tokio::task::spawn_blocking(move || {
            let mut events = classify_disconnects(&entries);
            enrich_with_durations(&mut events, &transitions);
            let stats = compute_disconnect_stats(&events);
            SessionDisconnectAnalysis {
                events,
                stats,
                analyzed_log_count: entries.len(),
                analyzed_transition_count: transitions.len(),
                truncated,
            }
        })
        .await?)
    }

    pub async fn record_state_change(&self, change: &ConnectionStateChange) {
        let active = self.active.read().await;
        let Some(session) = active.as_ref() else {
            return;
        };
        let session_id = session.session_id;

        let prev = serde_json::to_string(&change.previous)
            .unwrap_or_default()
            .trim_matches('"')
            .to_string();
        let curr = serde_json::to_string(&change.current)
            .unwrap_or_default()
            .trim_matches('"')
            .to_string();

        if let Err(e) = self
            .db
            .insert_state_transition(
                &session_id,
                &prev,
                &curr,
                change.info.portal.as_deref(),
                change.info.gateway.as_deref(),
                change.info.vpn_ip.as_deref(),
                &change.timestamp.to_rfc3339(),
            )
            .await
        {
            tracing::error!("Failed to record state transition: {e}");
        }
    }

    pub async fn record_log_entry(&self, entry: &LogEntry) {
        self.record_log_entries(std::slice::from_ref(entry)).await;
    }

    pub async fn record_log_entries(&self, entries: &[LogEntry]) {
        let active = self.active.read().await;
        let Some(session) = active.as_ref() else {
            return;
        };
        let session_id = session.session_id;

        if let Err(e) = self
            .db
            .insert_session_log_entries_batch(&session_id, entries)
            .await
        {
            tracing::error!("Failed to record log entries batch: {e}");
        }
    }

    pub async fn record_network_change(&self, change: &NetworkChangeEvent) {
        // Network changes are recorded as state transitions with "network_" prefix
        let active = self.active.read().await;
        let Some(session) = active.as_ref() else {
            return;
        };
        let session_id = session.session_id;

        if let Err(e) = self
            .db
            .insert_state_transition(
                &session_id,
                &format!("network:{}", change.old_value.as_deref().unwrap_or("none")),
                &format!("network:{}", change.new_value.as_deref().unwrap_or("none")),
                None,
                None,
                None,
                &change.timestamp,
            )
            .await
        {
            tracing::error!("Failed to record network change: {e}");
        }
    }

    pub async fn get_active_with_counts(&self) -> Result<Option<MonitoringSessionInfo>> {
        let active = self.active.read().await;
        let Some(session) = active.as_ref() else {
            return Ok(None);
        };
        Ok(Some(self.recording_info(&session.session_id).await?))
    }

    async fn recording_info(&self, id: &Uuid) -> Result<MonitoringSessionInfo> {
        let row = self
            .db
            .get_monitoring_session_info(id)
            .await?
            .context("Recording not found")?;
        let started_at = chrono::DateTime::parse_from_rfc3339(&row.started_at)?.with_timezone(&Utc);
        let stopped_at = row
            .stopped_at
            .as_deref()
            .map(chrono::DateTime::parse_from_rfc3339)
            .transpose()?
            .map(|time| time.with_timezone(&Utc));
        Ok(MonitoringSessionInfo {
            session_id: row.session_id,
            session_name: row.session_name,
            started_at,
            stopped_at,
            initial_connection_state: row.initial_connection_state,
            state_transition_count: row.state_transition_count,
            log_entry_count: row.log_entry_count,
            disconnect_count: 0,
            is_active: stopped_at.is_none(),
        })
    }

    pub async fn recover_interrupted_session(&self) {
        match self.db.mark_orphaned_monitoring_sessions().await {
            Ok(count) if count > 0 => {
                tracing::info!("Recovered {} orphaned monitoring session(s)", count);
            }
            Err(e) => {
                tracing::error!("Failed to recover orphaned sessions: {e}");
            }
            _ => {}
        }
    }
}
