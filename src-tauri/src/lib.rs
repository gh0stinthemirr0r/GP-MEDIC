pub mod commands;
pub mod diagnostics;
pub mod gp;
pub mod models;
pub mod services;
pub mod util;

use services::background_monitor::BackgroundMonitor;
use services::connection_monitor::ConnectionMonitor;
use services::db::Database;
use services::event_bus::EventBus;
use services::log_watcher::LogWatcher;
use services::network_watcher::NetworkWatcher;
use services::session_recorder::SessionRecorder;
use std::sync::Arc;
use tauri::Manager;

/// Shared application state accessible from all commands
pub struct AppState {
    pub db: Arc<Database>,
    pub event_bus: EventBus,
    pub log_watcher: Arc<LogWatcher>,
    pub connection_monitor: Arc<ConnectionMonitor>,
    pub background_monitor: Arc<BackgroundMonitor>,
    pub network_watcher: Arc<NetworkWatcher>,
    pub session_recorder: Arc<SessionRecorder>,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt().with_env_filter("warn").init();

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let app_handle = app.handle().clone();

            // Initialize database
            let db = Arc::new(tauri::async_runtime::block_on(Database::init(&app_handle))?);

            // Initialize event bus
            let event_bus = EventBus::new(app_handle.clone());

            // Initialize session recorder (before monitors that use it)
            let session_recorder = Arc::new(SessionRecorder::new(db.clone(), event_bus.clone()));

            // Recover any interrupted monitoring sessions from previous run
            {
                let sr = session_recorder.clone();
                tauri::async_runtime::block_on(async move {
                    sr.recover_interrupted_session().await;
                });
            }

            // Initialize log watcher
            let log_watcher =
                Arc::new(LogWatcher::new(event_bus.clone(), session_recorder.clone()));

            // Initialize connection monitor
            let connection_monitor = Arc::new(ConnectionMonitor::new(
                event_bus.clone(),
                session_recorder.clone(),
            ));

            // Initialize background monitor (Phase 5)
            let background_monitor = Arc::new(BackgroundMonitor::new(
                event_bus.clone(),
                db.clone(),
                connection_monitor.clone(),
            ));

            // Initialize network watcher (Phase 5)
            let network_watcher = Arc::new(NetworkWatcher::new(
                event_bus.clone(),
                session_recorder.clone(),
            ));

            // Store shared state
            app.manage(AppState {
                db,
                event_bus: event_bus.clone(),
                log_watcher: log_watcher.clone(),
                connection_monitor: connection_monitor.clone(),
                background_monitor: background_monitor.clone(),
                network_watcher: network_watcher.clone(),
                session_recorder: session_recorder.clone(),
            });

            // Start background services — each in its own task so one failure
            // doesn't take down the others
            {
                let cm = connection_monitor.clone();
                tauri::async_runtime::spawn(async move {
                    tracing::info!("Starting connection monitor...");
                    cm.start().await;
                });
            }
            {
                let lw = log_watcher.clone();
                tauri::async_runtime::spawn(async move {
                    tracing::info!("Starting log watcher...");
                    lw.start().await;
                });
            }
            {
                let bm = background_monitor.clone();
                tauri::async_runtime::spawn(async move {
                    bm.start().await;
                });
            }
            {
                let nw = network_watcher.clone();
                tauri::async_runtime::spawn(async move {
                    nw.start().await;
                });
            }

            tracing::info!("GP/MEDIC initialized successfully");
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // Connection & Logs
            commands::connection::get_connection_state,
            commands::connection::get_gp_info,
            commands::connection::get_detection_details,
            commands::logs::get_recent_logs,
            commands::logs::get_log_file_status,
            commands::logs::search_logs,
            commands::system::get_system_info,
            commands::system::get_network_adapters,
            // Diagnostics
            commands::diagnostics::run_latency_test,
            commands::diagnostics::run_dns_analysis,
            commands::diagnostics::capture_routes,
            commands::diagnostics::run_mtu_discovery,
            commands::diagnostics::validate_cert,
            // Log Intelligence
            commands::logs::classify_disconnects_cmd,
            commands::logs::get_disconnect_stats,
            // Sessions
            commands::sessions::create_session,
            commands::sessions::list_sessions,
            commands::sessions::update_session_status,
            commands::sessions::attach_to_session,
            commands::sessions::get_session_events,
            commands::sessions::delete_session,
            commands::sessions::export_session,
            // Health & Monitoring
            commands::health::get_health_score,
            commands::health::get_metric_history,
            // GP Config & Connection Mode
            commands::connection::get_gp_config_files,
            commands::connection::get_connect_method,
            // Extended Diagnostics
            commands::diagnostics::analyze_wfp,
            commands::diagnostics::start_packet_capture,
            commands::diagnostics::stop_packet_capture,
            commands::diagnostics::get_capture_status,
            commands::diagnostics::convert_capture_to_pcapng,
            commands::diagnostics::detect_proxy,
            commands::diagnostics::check_nic_power,
            commands::diagnostics::inspect_pangp_adapter,
            commands::diagnostics::detect_credential_guard,
            commands::diagnostics::scan_firewall,
            commands::diagnostics::check_clock_skew,
            commands::diagnostics::detect_competing_vpns,
            // Report Export
            commands::diagnostics::export_diagnostic_report,
            // Windows Events
            commands::logs::query_windows_events,
            // Session Monitoring
            commands::sessions::start_monitoring,
            commands::sessions::stop_monitoring,
            commands::sessions::get_monitoring_status,
            commands::sessions::get_session_disconnect_analysis,
            commands::sessions::get_session_state_transitions,
        ])
        .run(tauri::generate_context!())
        .expect("error while running GP/MEDIC");
}
