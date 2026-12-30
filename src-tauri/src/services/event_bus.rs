use crate::models::{ConnectionStateChange, LogEntry};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

#[derive(Clone)]
pub struct EventBus {
    app_handle: AppHandle,
}

impl EventBus {
    pub fn new(app_handle: AppHandle) -> Self {
        Self { app_handle }
    }

    pub fn emit_connection_state(&self, change: &ConnectionStateChange) {
        if let Err(e) = self.app_handle.emit("gp://connection-state", change) {
            tracing::error!("Failed to emit connection state: {e}");
        }
    }

    pub fn emit_log_entry(&self, entry: &LogEntry) {
        if let Err(e) = self.app_handle.emit("gp://log-entry", entry) {
            tracing::error!("Failed to emit log entry: {e}");
        }
    }

    pub fn emit_log_batch(&self, entries: &[LogEntry]) {
        if let Err(e) = self.app_handle.emit("gp://log-batch", entries) {
            tracing::error!("Failed to emit log batch: {e}");
        }
    }

    pub fn emit<S: Serialize + Clone>(&self, event: &str, payload: &S) {
        if let Err(e) = self.app_handle.emit(event, payload) {
            tracing::error!("Failed to emit event {event}: {e}");
        }
    }
}
