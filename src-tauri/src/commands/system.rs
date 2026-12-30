use serde::Serialize;
use sysinfo::System;

#[derive(Debug, Serialize)]
pub struct SystemInfo {
    pub hostname: String,
    pub os_version: String,
    pub cpu_count: usize,
    pub total_memory_mb: u64,
}

#[tauri::command]
pub fn get_system_info() -> SystemInfo {
    let mut sys = System::new();
    sys.refresh_memory();
    SystemInfo {
        hostname: System::host_name().unwrap_or_else(|| "Unknown".into()),
        os_version: System::long_os_version().unwrap_or_else(|| "Unknown".into()),
        cpu_count: std::thread::available_parallelism()
            .map(usize::from)
            .unwrap_or(0),
        total_memory_mb: sys.total_memory() / 1_048_576,
    }
}

#[tauri::command]
pub async fn get_network_adapters() -> Result<Vec<crate::services::network_watcher::Adapter>, String>
{
    tokio::task::spawn_blocking(crate::services::network_watcher::read_adapters)
        .await
        .map_err(|err| err.to_string())?
        .map_err(|err| err.to_string())
}
