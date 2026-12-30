use crate::gp::disconnect_classifier;
use crate::models::log_entry::LogEntry;
use crate::services::log_watcher::LogFileStatus;
use crate::services::windows_events;
use crate::AppState;
use tauri::State;

#[tauri::command]
pub fn get_recent_logs(state: State<AppState>, count: Option<usize>) -> Vec<LogEntry> {
    state.log_watcher.get_recent(count.unwrap_or(100))
}

#[tauri::command]
pub fn get_log_file_status(state: State<AppState>) -> Vec<LogFileStatus> {
    state.log_watcher.get_log_file_status()
}

#[tauri::command]
pub fn search_logs(
    state: State<AppState>,
    query: String,
    max_results: Option<usize>,
) -> Vec<LogEntry> {
    state.log_watcher.search(&query, max_results.unwrap_or(50))
}

#[tauri::command]
pub fn classify_disconnects_cmd(
    state: State<AppState>,
) -> Vec<disconnect_classifier::DisconnectEvent> {
    let entries = state.log_watcher.get_recent(5000);
    disconnect_classifier::classify_disconnects(&entries)
}

#[tauri::command]
pub fn get_disconnect_stats(state: State<AppState>) -> disconnect_classifier::DisconnectStats {
    let entries = state.log_watcher.get_recent(5000);
    let events = disconnect_classifier::classify_disconnects(&entries);
    disconnect_classifier::compute_disconnect_stats(&events)
}

#[tauri::command]
pub async fn query_windows_events(hours_back: Option<u32>) -> Result<Vec<LogEntry>, String> {
    windows_events::query_recent_events(hours_back.unwrap_or(24)).await
}
