use crate::services::health_scorer::HealthScore;
use crate::AppState;
use serde::Serialize;
use tauri::State;

#[derive(Debug, Clone, Serialize)]
pub struct MetricPoint {
    pub timestamp: String,
    pub value: f64,
}

#[tauri::command]
pub fn get_health_score(state: State<'_, AppState>) -> Option<HealthScore> {
    state.background_monitor.current_health()
}

#[tauri::command]
pub async fn get_metric_history(
    state: State<'_, AppState>,
    metric_name: String,
    hours: Option<u32>,
) -> Result<Vec<MetricPoint>, String> {
    let hours = hours.unwrap_or(24).clamp(1, 168);
    let now = chrono::Utc::now();
    let since = now - chrono::TimeDelta::hours(hours as i64);

    let rows = state
        .db
        .get_metrics(&metric_name, since, now)
        .await
        .map_err(|e| e.to_string())?;

    Ok(rows
        .into_iter()
        .map(|(ts, val)| MetricPoint {
            timestamp: ts,
            value: val,
        })
        .collect())
}
