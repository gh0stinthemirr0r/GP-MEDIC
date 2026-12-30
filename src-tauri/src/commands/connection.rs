use crate::gp::{config_parser, connection_mode};
use crate::models::connection::{ConnectionDetectionDetails, ConnectionState, GpConnectionInfo};
use crate::AppState;
use tauri::State;

/// Returns the current high-level connection state enum.
#[tauri::command]
pub fn get_connection_state(state: State<AppState>) -> ConnectionState {
    state.connection_monitor.current_state().state
}

/// Returns the full connection info including all detection metadata.
/// This is the primary command the frontend tooltip should consume.
#[tauri::command]
pub fn get_gp_info(state: State<AppState>) -> GpConnectionInfo {
    state.connection_monitor.current_state()
}

/// Returns only the detection diagnostics layer.
/// Useful for the debug/diagnostic panel without the full connection payload.
#[tauri::command]
pub fn get_detection_details(state: State<AppState>) -> Option<ConnectionDetectionDetails> {
    state.connection_monitor.current_state().detection_details
}

#[tauri::command]
pub async fn get_gp_config_files() -> Result<Vec<config_parser::ConfigFileInfo>, String> {
    tokio::task::spawn_blocking(config_parser::list_config_files)
        .await
        .map_err(|_| "GlobalProtect configuration inventory failed.")?
}

#[tauri::command]
pub fn get_connect_method() -> connection_mode::GpConnectMethod {
    connection_mode::GpConnectMethod::detect()
}
