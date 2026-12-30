use crate::models::log_entry::LogEntry;
use crate::models::session::*;
use anyhow::{ensure, Context, Result};
use chrono::Utc;
use sqlx::sqlite::{
    SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions, SqliteRow,
};
use sqlx::Row;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::AppHandle;
use tauri::Manager;
use uuid::Uuid;

// Raw rows remain stored for the lifetime of the case. Analysis reads only
// the recent interval, since the disconnect classifier builds context windows.
pub const LOG_WINDOW: i64 = 2_000;
pub const TRANSITION_WINDOW: i64 = 2_000;

pub struct Database {
    pub pool: SqlitePool,
    recorder_lock: PathBuf,
}

impl Database {
    pub async fn init(app_handle: &AppHandle) -> Result<Self> {
        let app_dir = app_handle.path().app_data_dir()?;
        std::fs::create_dir_all(&app_dir)?;
        Self::open(&app_dir.join("gp-medic.db")).await
    }

    async fn open(path: &Path) -> Result<Self> {
        // Pass the OS path directly. URL parsing can reinterpret '#' and '%'.
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .foreign_keys(true)
            .journal_mode(SqliteJournalMode::Wal)
            .busy_timeout(Duration::from_secs(5));
        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect_with(options)
            .await?;
        Self::migrate(&pool).await?;
        Ok(Self {
            pool,
            recorder_lock: path.with_extension("recorder.lock"),
        })
    }

    // The OS releases the lock when the recording owner exits, even on a crash.
    // A second window must not mark the running recorder's session as interrupted.
    pub(super) fn acquire_recorder(&self) -> Result<std::fs::File> {
        let file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&self.recorder_lock)?;
        file.try_lock()
            .context("Recording is already active in another instance of GP/MEDIC")?;
        Ok(file)
    }

    async fn migrate(pool: &SqlitePool) -> Result<()> {
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS sessions (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                ticket_id TEXT,
                affected_user TEXT,
                description TEXT,
                priority TEXT DEFAULT 'medium',
                status TEXT DEFAULT 'created',
                tags TEXT DEFAULT '[]',
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            )",
        )
        .execute(pool)
        .await?;

        sqlx::query(
            "CREATE TABLE IF NOT EXISTS session_events (
                id TEXT PRIMARY KEY,
                session_id TEXT NOT NULL,
                event_type TEXT NOT NULL,
                data TEXT NOT NULL,
                timestamp TEXT NOT NULL,
                FOREIGN KEY (session_id) REFERENCES sessions(id)
            )",
        )
        .execute(pool)
        .await?;

        sqlx::query(
            "CREATE TABLE IF NOT EXISTS connection_history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                state TEXT NOT NULL,
                portal TEXT,
                gateway TEXT,
                vpn_ip TEXT,
                timestamp TEXT NOT NULL
            )",
        )
        .execute(pool)
        .await?;

        sqlx::query(
            "CREATE TABLE IF NOT EXISTS metric_series (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                metric_name TEXT NOT NULL,
                value REAL NOT NULL,
                timestamp TEXT NOT NULL
            )",
        )
        .execute(pool)
        .await?;

        sqlx::query(
            "CREATE INDEX IF NOT EXISTS idx_metric_series_name_ts
             ON metric_series(metric_name, timestamp)",
        )
        .execute(pool)
        .await?;

        // --- Monitoring Session Tables ---

        sqlx::query(
            "CREATE TABLE IF NOT EXISTS monitoring_sessions (
                session_id TEXT PRIMARY KEY,
                started_at TEXT NOT NULL,
                stopped_at TEXT,
                initial_connection_state TEXT NOT NULL,
                FOREIGN KEY (session_id) REFERENCES sessions(id)
            )",
        )
        .execute(pool)
        .await?;

        sqlx::query(
            "CREATE TABLE IF NOT EXISTS session_state_transitions (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                session_id TEXT NOT NULL,
                previous_state TEXT NOT NULL,
                current_state TEXT NOT NULL,
                portal TEXT,
                gateway TEXT,
                vpn_ip TEXT,
                timestamp TEXT NOT NULL,
                FOREIGN KEY (session_id) REFERENCES monitoring_sessions(session_id)
            )",
        )
        .execute(pool)
        .await?;

        sqlx::query(
            "CREATE INDEX IF NOT EXISTS idx_state_transitions_session_ts
             ON session_state_transitions(session_id, timestamp)",
        )
        .execute(pool)
        .await?;

        sqlx::query(
            "CREATE TABLE IF NOT EXISTS session_log_entries (
                id TEXT PRIMARY KEY,
                session_id TEXT NOT NULL,
                timestamp TEXT NOT NULL,
                source TEXT NOT NULL,
                severity TEXT NOT NULL,
                message TEXT NOT NULL,
                raw_line TEXT NOT NULL,
                metadata TEXT DEFAULT '{}',
                line_number INTEGER DEFAULT 0,
                FOREIGN KEY (session_id) REFERENCES monitoring_sessions(session_id)
            )",
        )
        .execute(pool)
        .await?;

        sqlx::query(
            "CREATE INDEX IF NOT EXISTS idx_session_log_entries_session_ts
             ON session_log_entries(session_id, timestamp)",
        )
        .execute(pool)
        .await?;

        sqlx::query(
            "CREATE INDEX IF NOT EXISTS idx_session_events_session_ts
             ON session_events(session_id, timestamp)",
        )
        .execute(pool)
        .await?;
        sqlx::query(
            "CREATE INDEX IF NOT EXISTS idx_monitoring_open
             ON monitoring_sessions(session_id) WHERE stopped_at IS NULL",
        )
        .execute(pool)
        .await?;
        tracing::info!("Database migrations complete");
        Ok(())
    }

    // ── Session CRUD ──────────────────────────────────────────────

    pub async fn create_session(
        &self,
        name: &str,
        ticket_id: Option<&str>,
        affected_user: Option<&str>,
        description: Option<&str>,
        priority: &str,
    ) -> Result<Session> {
        let name = name.trim();
        ensure!(!name.is_empty(), "Enter a session name");
        let parsed_priority: SessionPriority =
            serde_json::from_value(priority.into()).context("Invalid session priority")?;
        let id = Uuid::new_v4();
        let created_at = Utc::now();
        let now = created_at.to_rfc3339();

        sqlx::query(
            "INSERT INTO sessions (id, name, ticket_id, affected_user, description, priority, status, tags, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, 'created', '[]', ?, ?)",
        )
        .bind(id.to_string())
        .bind(name)
        .bind(ticket_id)
        .bind(affected_user)
        .bind(description)
        .bind(priority)
        .bind(&now)
        .bind(&now)
        .execute(&self.pool)
        .await?;

        Ok(Session {
            id,
            name: name.into(),
            ticket_id: ticket_id.map(Into::into),
            affected_user: affected_user.map(Into::into),
            description: description.map(Into::into),
            priority: parsed_priority,
            status: SessionStatus::Created,
            tags: vec![],
            created_at,
            updated_at: created_at,
        })
    }

    pub async fn list_sessions(&self) -> Result<Vec<Session>> {
        let rows = sqlx::query(
            "SELECT id, name, ticket_id, affected_user, description, priority, status, tags, created_at, updated_at FROM sessions ORDER BY updated_at DESC",
        )
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter().map(Self::read_session).collect()
    }

    pub async fn session_snapshot(&self, id: &Uuid) -> Result<(Session, Vec<SessionAttachment>)> {
        // The metadata and evidence for a report must share a SQLite snapshot
        // even if the operator stops or deletes the case while exporting.
        let mut tx = self.pool.begin().await?;
        let session = Self::find_session(&mut tx, id).await?;
        let events = Self::read_events(&mut tx, id).await?;
        tx.commit().await?;
        Ok((session, events))
    }

    async fn find_session(conn: &mut sqlx::SqliteConnection, id: &Uuid) -> Result<Session> {
        let row = sqlx::query("SELECT * FROM sessions WHERE id = ?")
            .bind(id.to_string())
            .fetch_optional(conn)
            .await?
            .context("Session not found")?;
        Self::read_session(row)
    }

    fn read_session(row: SqliteRow) -> Result<Session> {
        Ok(Session {
            id: Uuid::parse_str(row.try_get("id")?)?,
            name: row.try_get("name")?,
            ticket_id: row.try_get("ticket_id")?,
            affected_user: row.try_get("affected_user")?,
            description: row.try_get("description")?,
            priority: serde_json::from_value(row.try_get::<String, _>("priority")?.into())
                .unwrap_or(SessionPriority::Medium),
            status: serde_json::from_value(row.try_get::<String, _>("status")?.into())
                .unwrap_or(SessionStatus::Created),
            tags: serde_json::from_str(row.try_get("tags")?).unwrap_or_default(),
            created_at: chrono::DateTime::parse_from_rfc3339(row.try_get("created_at")?)?
                .with_timezone(&Utc),
            updated_at: chrono::DateTime::parse_from_rfc3339(row.try_get("updated_at")?)?
                .with_timezone(&Utc),
        })
    }

    pub async fn update_session_status(&self, id: &Uuid, status: &str) -> Result<()> {
        let parsed: SessionStatus =
            serde_json::from_value(status.into()).context("Invalid status")?;
        ensure!(
            parsed != SessionStatus::Monitoring,
            "Use Start monitoring to begin a recording"
        );
        let result = sqlx::query(
            "UPDATE sessions SET status = ?, updated_at = ? WHERE id = ?
             AND NOT EXISTS (SELECT 1 FROM monitoring_sessions m
                             WHERE m.session_id = sessions.id AND m.stopped_at IS NULL)",
        )
        .bind(status)
        .bind(Utc::now().to_rfc3339())
        .bind(id.to_string())
        .execute(&self.pool)
        .await?;
        ensure!(
            result.rows_affected() == 1,
            "Session unavailable or currently recording"
        );
        Ok(())
    }

    pub async fn add_session_event(
        &self,
        session_id: &Uuid,
        event_type: &str,
        data: &serde_json::Value,
    ) -> Result<()> {
        let _: AttachmentType =
            serde_json::from_value(event_type.into()).context("Invalid session event type")?;
        let now = Utc::now().to_rfc3339();
        let sid = session_id.to_string();
        let mut tx = self.pool.begin().await?;
        Self::insert_event(&mut tx, &sid, event_type, data, &now).await?;
        sqlx::query("UPDATE sessions SET updated_at = ? WHERE id = ?")
            .bind(now)
            .bind(sid)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn insert_event(
        conn: &mut sqlx::SqliteConnection,
        sid: &str,
        event_type: &str,
        data: &serde_json::Value,
        timestamp: &str,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO session_events (id, session_id, event_type, data, timestamp) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(Uuid::new_v4().to_string())
        .bind(sid)
        .bind(event_type)
        .bind(serde_json::to_string(data)?)
        .bind(timestamp)
        .execute(conn)
        .await?;
        Ok(())
    }

    pub async fn get_session_events(&self, id: &Uuid) -> Result<Vec<SessionAttachment>> {
        let mut conn = self.pool.acquire().await?;
        Self::read_events(&mut conn, id).await
    }

    async fn read_events(
        conn: &mut sqlx::SqliteConnection,
        id: &Uuid,
    ) -> Result<Vec<SessionAttachment>> {
        let rows = sqlx::query(
            "SELECT id, event_type, data, timestamp FROM session_events
             WHERE session_id = ? ORDER BY timestamp ASC, rowid ASC",
        )
        .bind(id.to_string())
        .fetch_all(conn)
        .await?;

        rows.into_iter()
            .map(|row| {
                let kind: String = row.try_get("event_type")?;
                Ok(SessionAttachment {
                    id: Uuid::parse_str(row.try_get("id")?)?,
                    session_id: *id,
                    attachment_type: serde_json::from_value(kind.into())
                        .unwrap_or(AttachmentType::Note),
                    data: serde_json::from_str(row.try_get("data")?)
                        .context("Unreadable session event")?,
                    timestamp: chrono::DateTime::parse_from_rfc3339(row.try_get("timestamp")?)?
                        .with_timezone(&Utc),
                    notes: None,
                })
            })
            .collect()
    }

    pub async fn delete_session(&self, id: &Uuid) -> Result<()> {
        let sid = id.to_string();
        let mut tx = self.pool.begin().await?;
        // Acquire SQLite's writer slot before checking the session. Every
        // child delete then succeeds or rolls back as part of this transaction.
        let present = sqlx::query(
            "UPDATE sessions SET updated_at = updated_at WHERE id = ?
             AND NOT EXISTS (SELECT 1 FROM monitoring_sessions WHERE session_id = ? AND stopped_at IS NULL)",
        )
        .bind(&sid)
        .bind(&sid)
        .execute(&mut *tx)
        .await?;
        ensure!(
            present.rows_affected() == 1,
            "Session not found or recording. Stop monitoring before deleting."
        );
        for statement in [
            "DELETE FROM session_log_entries WHERE session_id = ?",
            "DELETE FROM session_state_transitions WHERE session_id = ?",
            "DELETE FROM monitoring_sessions WHERE session_id = ?",
            "DELETE FROM session_events WHERE session_id = ?",
            "DELETE FROM sessions WHERE id = ?",
        ] {
            sqlx::query(statement).bind(&sid).execute(&mut *tx).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    // ── Metric Storage (Phase 5) ──────────────────────────────────

    pub async fn store_metric(&self, name: &str, value: f64) -> Result<()> {
        let now = Utc::now().to_rfc3339();
        sqlx::query("INSERT INTO metric_series (metric_name, value, timestamp) VALUES (?, ?, ?)")
            .bind(name)
            .bind(value)
            .bind(&now)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn get_metrics(
        &self,
        name: &str,
        since: chrono::DateTime<Utc>,
        until: chrono::DateTime<Utc>,
    ) -> Result<Vec<(String, f64)>> {
        let rows = sqlx::query(
            "SELECT timestamp, value FROM metric_series
             WHERE metric_name = ? AND timestamp >= ? AND timestamp <= ?
             ORDER BY timestamp ASC",
        )
        .bind(name)
        .bind(since.to_rfc3339())
        .bind(until.to_rfc3339())
        .fetch_all(&self.pool)
        .await?;

        let mut results = Vec::new();
        for row in rows {
            let ts: String = row.try_get("timestamp")?;
            let val: f64 = row.try_get("value")?;
            results.push((ts, val));
        }
        Ok(results)
    }

    pub async fn prune_metrics(&self, older_than: chrono::DateTime<Utc>) -> Result<u64> {
        let result = sqlx::query("DELETE FROM metric_series WHERE timestamp < ?")
            .bind(older_than.to_rfc3339())
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected())
    }

    // ── Monitoring Sessions ─────────────────────────────────────

    pub async fn create_monitoring_session(
        &self,
        session_id: &Uuid,
        initial_state: &str,
    ) -> Result<String> {
        let now = Utc::now().to_rfc3339();
        let sid = session_id.to_string();
        let mut tx = self.pool.begin().await?;
        // A single conditional write serializes competing starts, even with
        // multiple pool connections. The existing primary key preserves history.
        let name: Option<String> = sqlx::query_scalar(
            "UPDATE sessions SET status = 'monitoring', updated_at = ?
             WHERE id = ? AND status IN ('created', 'active', 'paused')
             AND NOT EXISTS (SELECT 1 FROM monitoring_sessions WHERE stopped_at IS NULL)
             AND NOT EXISTS (SELECT 1 FROM monitoring_sessions WHERE session_id = ?)
             RETURNING name",
        )
        .bind(&now)
        .bind(&sid)
        .bind(&sid)
        .fetch_optional(&mut *tx)
        .await?;
        let name = name.context("Recording unavailable. Only one recording may run at a time. Start a new session for another capture.")?;
        sqlx::query(
            "INSERT INTO monitoring_sessions (session_id, started_at, initial_connection_state) VALUES (?, ?, ?)",
        )
        .bind(&sid)
        .bind(&now)
        .bind(initial_state)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(name)
    }

    pub async fn stop_monitoring_session(
        &self,
        session_id: &Uuid,
        stopped_at: chrono::DateTime<Utc>,
        summary: &serde_json::Value,
    ) -> Result<()> {
        let now = stopped_at.to_rfc3339();
        let sid = session_id.to_string();
        let mut tx = self.pool.begin().await?;
        let stopped = sqlx::query(
            "UPDATE monitoring_sessions SET stopped_at = ? WHERE session_id = ? AND stopped_at IS NULL",
        )
        .bind(&now)
        .bind(&sid)
        .execute(&mut *tx)
        .await?;
        ensure!(
            stopped.rows_affected() == 1,
            "Recording is no longer active"
        );
        let completed =
            sqlx::query("UPDATE sessions SET status = 'completed', updated_at = ? WHERE id = ?")
                .bind(&now)
                .bind(&sid)
                .execute(&mut *tx)
                .await?;
        ensure!(
            completed.rows_affected() == 1,
            "Recording session not found"
        );
        Self::insert_event(&mut tx, &sid, "monitoring_summary", summary, &now).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn get_monitoring_session_info(
        &self,
        session_id: &Uuid,
    ) -> Result<Option<MonitoringSessionRow>> {
        let row = sqlx::query(
            "SELECT ms.session_id, ms.started_at, ms.stopped_at, ms.initial_connection_state,
                    s.name as session_name,
                    (SELECT COUNT(*) FROM session_state_transitions WHERE session_id = ms.session_id) as transition_count,
                    (SELECT COUNT(*) FROM session_log_entries WHERE session_id = ms.session_id) as log_count
             FROM monitoring_sessions ms
             JOIN sessions s ON s.id = ms.session_id
             WHERE ms.session_id = ?",
        )
        .bind(session_id.to_string())
        .fetch_optional(&self.pool)
        .await?;

        match row {
            Some(r) => {
                let id_str: String = r.try_get("session_id")?;
                let started_str: String = r.try_get("started_at")?;
                let stopped_str: Option<String> = r.try_get("stopped_at")?;
                let initial_state: String = r.try_get("initial_connection_state")?;
                let name: String = r.try_get("session_name")?;
                let transition_count: i64 = r.try_get("transition_count")?;
                let log_count: i64 = r.try_get("log_count")?;

                Ok(Some(MonitoringSessionRow {
                    session_id: Uuid::parse_str(&id_str)?,
                    session_name: name,
                    started_at: started_str,
                    stopped_at: stopped_str,
                    initial_connection_state: initial_state,
                    state_transition_count: transition_count as u64,
                    log_entry_count: log_count as u64,
                }))
            }
            None => Ok(None),
        }
    }

    pub async fn insert_state_transition(
        &self,
        session_id: &Uuid,
        previous_state: &str,
        current_state: &str,
        portal: Option<&str>,
        gateway: Option<&str>,
        vpn_ip: Option<&str>,
        timestamp: &str,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO session_state_transitions (session_id, previous_state, current_state, portal, gateway, vpn_ip, timestamp) VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(session_id.to_string())
        .bind(previous_state)
        .bind(current_state)
        .bind(portal)
        .bind(gateway)
        .bind(vpn_ip)
        .bind(timestamp)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn insert_session_log_entries_batch(
        &self,
        session_id: &Uuid,
        entries: &[LogEntry],
    ) -> Result<()> {
        if entries.is_empty() {
            return Ok(());
        }
        let sid = session_id.to_string();
        let mut tx = self.pool.begin().await?;
        // Amortize worker round trips while keeping each statement below
        // SQLite's legacy 999 parameter limit (nine binds per entry).
        for batch in entries.chunks(100) {
            let rows: Vec<_> = batch
                .iter()
                .map(|entry| -> Result<_> {
                    Ok((
                        entry,
                        serde_json::to_string(&entry.source)?,
                        serde_json::to_string(&entry.severity)?,
                        serde_json::to_string(&entry.metadata)?,
                    ))
                })
                .collect::<Result<_>>()?;
            let mut query = sqlx::QueryBuilder::<sqlx::Sqlite>::new(
                "INSERT INTO session_log_entries
                 (id, session_id, timestamp, source, severity, message, raw_line, metadata, line_number) "
            );
            query.push_values(&rows, |mut values, (entry, source, severity, metadata)| {
                values
                    .push_bind(entry.id.to_string())
                    .push_bind(&sid)
                    .push_bind(entry.timestamp.to_rfc3339())
                    .push_bind(source.trim_matches('"'))
                    .push_bind(severity.trim_matches('"'))
                    .push_bind(&entry.message)
                    .push_bind(&entry.raw_line)
                    .push_bind(metadata)
                    .push_bind(entry.line_number as i64);
            });
            query.push(" ON CONFLICT(id) DO NOTHING");
            query.build().execute(&mut *tx).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    // The classifier only uses IDs, timestamps and message text. Avoid
    // duplicating full raw lines and metadata in memory during analysis.
    pub async fn analysis_logs(&self, session_id: &Uuid) -> Result<Vec<LogEntry>> {
        use crate::models::log_entry::{LogSeverity, LogSource};
        let rows = sqlx::query(
            "SELECT id, timestamp, substr(message, 1, 4096) AS message
             FROM session_log_entries WHERE session_id = ?
             ORDER BY timestamp DESC, rowid DESC LIMIT ?",
        )
        .bind(session_id.to_string())
        .bind(LOG_WINDOW)
        .fetch_all(&self.pool)
        .await?;
        let mut entries = Vec::with_capacity(rows.len());
        for row in rows.into_iter().rev() {
            entries.push(LogEntry {
                id: Uuid::parse_str(row.try_get("id")?)?,
                timestamp: chrono::DateTime::parse_from_rfc3339(row.try_get("timestamp")?)?
                    .with_timezone(&Utc),
                source: LogSource::System,
                severity: LogSeverity::Info,
                message: row.try_get("message")?,
                raw_line: String::new(),
                metadata: Default::default(),
                line_number: 0,
            });
        }
        Ok(entries)
    }

    pub async fn get_session_state_transitions(
        &self,
        session_id: &Uuid,
    ) -> Result<Vec<StateTransitionRecord>> {
        let rows = sqlx::query(
            "SELECT id, previous_state, current_state, portal, gateway, vpn_ip, timestamp FROM session_state_transitions WHERE session_id = ? ORDER BY timestamp DESC, id DESC LIMIT ?",
        )
        .bind(session_id.to_string())
        .bind(TRANSITION_WINDOW)
        .fetch_all(&self.pool)
        .await?;

        let mut records = Vec::with_capacity(rows.len());
        for row in rows.into_iter().rev() {
            records.push(StateTransitionRecord {
                id: row.try_get::<i64, _>("id")? as u64,
                previous_state: row.try_get("previous_state")?,
                current_state: row.try_get("current_state")?,
                portal: row.try_get("portal")?,
                gateway: row.try_get("gateway")?,
                vpn_ip: row.try_get("vpn_ip")?,
                timestamp: row.try_get("timestamp")?,
            });
        }
        Ok(records)
    }

    pub async fn mark_orphaned_monitoring_sessions(&self) -> Result<u64> {
        // If another instance is recording its SQLite rows are still live.
        let _lease = self.acquire_recorder()?;
        let now = Utc::now().to_rfc3339();
        let mut tx = self.pool.begin().await?;
        let orphans = sqlx::query(
            "UPDATE monitoring_sessions SET stopped_at = ? WHERE stopped_at IS NULL
             RETURNING session_id, started_at",
        )
        .bind(&now)
        .fetch_all(&mut *tx)
        .await?;
        for row in &orphans {
            let sid: &str = row.try_get("session_id")?;
            let counts: (i64, i64) = sqlx::query_as(
                "SELECT (SELECT COUNT(*) FROM session_log_entries WHERE session_id = ?),
                        (SELECT COUNT(*) FROM session_state_transitions WHERE session_id = ?)",
            )
            .bind(sid)
            .bind(sid)
            .fetch_one(&mut *tx)
            .await?;
            let summary = serde_json::json!({
                "interrupted": true,
                "started_at": row.try_get::<String, _>("started_at")?,
                "stopped_at": now,
                "log_entry_count": counts.0,
                "state_transition_count": counts.1,
                "analyzed_log_count": 0,
                "analyzed_transition_count": 0,
                "disconnect_count": null,
            });
            Self::insert_event(&mut tx, sid, "monitoring_summary", &summary, &now).await?;
            sqlx::query("UPDATE sessions SET status = 'completed', updated_at = ? WHERE id = ?")
                .bind(&now)
                .bind(sid)
                .execute(&mut *tx)
                .await?;
        }
        // Prior versions wrote the case status and recording separately.
        // Repair both possible half-written states without deleting any data.
        sqlx::query(
            "UPDATE sessions SET status = CASE
                 WHEN EXISTS (SELECT 1 FROM monitoring_sessions m WHERE m.session_id = sessions.id)
                 THEN 'completed' ELSE 'created' END, updated_at = ?
             WHERE status = 'monitoring'",
        )
        .bind(&now)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(orphans.len() as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct Store {
        db: Database,
        path: PathBuf,
    }

    impl Store {
        async fn create() -> Result<Self> {
            let path = std::env::temp_dir().join(format!("GP # {} %20.db", Uuid::new_v4()));
            let db = Database::open(&path).await?;
            assert!(path.is_file());
            Ok(Self { db, path })
        }

        async fn case(&self, name: &str) -> Result<Uuid> {
            Ok(self
                .db
                .create_session(name, None, None, None, "medium")
                .await?
                .id)
        }

        async fn close(self) -> Result<()> {
            self.db.pool.close().await;
            // SQLx workers may release the Windows handle just after pool close.
            let mut retries = 40;
            loop {
                match std::fs::remove_file(&self.path) {
                    Ok(()) => break,
                    Err(err) if err.raw_os_error() == Some(32) && retries > 0 => {
                        retries -= 1;
                        tokio::time::sleep(Duration::from_millis(50)).await;
                    }
                    Err(err) => return Err(err).context("Could not remove test database"),
                }
            }
            if self.db.recorder_lock.exists() {
                std::fs::remove_file(self.db.recorder_lock)?;
            }
            Ok(())
        }
    }

    #[tokio::test]
    async fn racing_starts_have_one_winner_and_preserve_case_history() -> Result<()> {
        let store = Store::create().await?;
        let db = &store.db;
        assert!(store.case("  ").await.is_err());
        let first = store.case("One").await?;
        let second = store.case("Two").await?;
        let (a, b) = tokio::join!(
            db.create_monitoring_session(&first, "connected"),
            db.create_monitoring_session(&second, "connected"),
        );
        assert_ne!(a.is_ok(), b.is_ok());
        let (winner, loser) = if a.is_ok() {
            (first, second)
        } else {
            (second, first)
        };
        assert_eq!(
            db.session_snapshot(&winner).await?.0.status,
            SessionStatus::Monitoring
        );
        assert_eq!(
            db.session_snapshot(&loser).await?.0.status,
            SessionStatus::Created
        );
        assert!(db
            .update_session_status(&loser, "monitoring")
            .await
            .is_err());
        assert!(db.update_session_status(&winner, "archived").await.is_err());
        assert!(db.delete_session(&winner).await.is_err());
        db.stop_monitoring_session(&winner, Utc::now(), &json!({"disconnect_count": 0}))
            .await?;
        assert!(db
            .create_monitoring_session(&winner, "disconnected")
            .await
            .is_err());
        assert_eq!(
            db.session_snapshot(&winner).await?.0.status,
            SessionStatus::Completed
        );
        assert_eq!(db.get_session_events(&winner).await?.len(), 1);
        db.delete_session(&winner).await?;
        assert!(db.session_snapshot(&winner).await.is_err());
        assert!(db.get_session_events(&winner).await?.is_empty());
        assert_eq!(db.list_sessions().await?.len(), 1);
        store.close().await
    }

    #[tokio::test]
    async fn interrupted_recording_recovers_once_and_retains_prior_events() -> Result<()> {
        let store = Store::create().await?;
        let id = store.case("Recovery").await?;
        let db = &store.db;
        db.add_session_event(&id, "note", &json!("saved note"))
            .await?;
        let owner = db.acquire_recorder()?;
        db.create_monitoring_session(&id, "unknown").await?;
        let other = Database::open(&store.path).await?;
        assert!(other.mark_orphaned_monitoring_sessions().await.is_err());
        assert_eq!(
            other.session_snapshot(&id).await?.0.status,
            SessionStatus::Monitoring
        );
        drop(owner);
        assert_eq!(other.mark_orphaned_monitoring_sessions().await?, 1);
        assert_eq!(other.mark_orphaned_monitoring_sessions().await?, 0);
        assert_eq!(
            other.session_snapshot(&id).await?.0.status,
            SessionStatus::Completed
        );
        let events = other.get_session_events(&id).await?;
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].data, json!("saved note"));
        assert_eq!(events[1].data["interrupted"], true);
        other.pool.close().await;
        store.close().await
    }

    #[tokio::test]
    async fn failed_summary_and_delete_roll_back_every_write() -> Result<()> {
        let store = Store::create().await?;
        let db = &store.db;
        let id = store.case("Failure injection").await?;
        db.create_monitoring_session(&id, "connected").await?;
        sqlx::query(
            "CREATE TRIGGER fail_event BEFORE INSERT ON session_events
                     BEGIN SELECT RAISE(ABORT, 'test'); END",
        )
        .execute(&db.pool)
        .await?;
        assert!(db
            .stop_monitoring_session(&id, Utc::now(), &json!({}))
            .await
            .is_err());
        assert_eq!(
            db.session_snapshot(&id).await?.0.status,
            SessionStatus::Monitoring
        );
        assert!(db
            .get_monitoring_session_info(&id)
            .await?
            .unwrap()
            .stopped_at
            .is_none());
        sqlx::query("DROP TRIGGER fail_event")
            .execute(&db.pool)
            .await?;
        db.stop_monitoring_session(&id, Utc::now(), &json!({}))
            .await?;
        sqlx::query(
            "CREATE TRIGGER fail_delete BEFORE DELETE ON sessions
                     BEGIN SELECT RAISE(ABORT, 'test'); END",
        )
        .execute(&db.pool)
        .await?;
        assert!(db.delete_session(&id).await.is_err());
        assert!(db.get_monitoring_session_info(&id).await?.is_some());
        assert_eq!(db.get_session_events(&id).await?.len(), 1);
        store.close().await
    }

    #[tokio::test]
    async fn analysis_is_bounded_without_discarding_stored_evidence() -> Result<()> {
        let store = Store::create().await?;
        let db = &store.db;
        let id = store.case("Long recording").await?;
        db.create_monitoring_session(&id, "unknown").await?;
        let timestamp = Utc::now();
        let entries: Vec<_> = (0..LOG_WINDOW + 5)
            .map(|n| LogEntry {
                id: Uuid::new_v4(),
                timestamp,
                source: crate::models::log_entry::LogSource::System,
                severity: crate::models::log_entry::LogSeverity::Info,
                message: n.to_string(),
                raw_line: String::new(),
                metadata: Default::default(),
                line_number: n as u64,
            })
            .collect();
        db.insert_session_log_entries_batch(&id, &entries).await?;
        let logs = db.analysis_logs(&id).await?;
        assert_eq!(logs.len(), LOG_WINDOW as usize);
        assert_eq!(logs.first().unwrap().message, "5");
        assert_eq!(logs.last().unwrap().id, entries.last().unwrap().id);
        assert_eq!(
            db.get_monitoring_session_info(&id)
                .await?
                .unwrap()
                .log_entry_count,
            entries.len() as u64
        );
        store.close().await
    }
}
