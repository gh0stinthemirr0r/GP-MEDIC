use crate::models::session::*;
use crate::services::export;
use crate::services::session_recorder::SessionDisconnectAnalysis;
use crate::AppState;
use std::path::Path;
use tauri::State;
use uuid::Uuid;

#[tauri::command]
pub async fn create_session(
    state: State<'_, AppState>,
    name: String,
    ticket_id: Option<String>,
    affected_user: Option<String>,
    description: Option<String>,
    priority: Option<String>,
) -> Result<Session, String> {
    state
        .db
        .create_session(
            &name,
            ticket_id.as_deref(),
            affected_user.as_deref(),
            description.as_deref(),
            &priority.unwrap_or_else(|| "medium".into()),
        )
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_sessions(state: State<'_, AppState>) -> Result<Vec<Session>, String> {
    state.db.list_sessions().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn update_session_status(
    state: State<'_, AppState>,
    session_id: String,
    status: String,
) -> Result<(), String> {
    let id = Uuid::parse_str(&session_id).map_err(|e| e.to_string())?;
    state
        .db
        .update_session_status(&id, &status)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn attach_to_session(
    state: State<'_, AppState>,
    session_id: String,
    event_type: String,
    data: serde_json::Value,
) -> Result<(), String> {
    let id = Uuid::parse_str(&session_id).map_err(|e| e.to_string())?;
    state
        .db
        .add_session_event(&id, &event_type, &data)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_session_events(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<Vec<SessionAttachment>, String> {
    let id = Uuid::parse_str(&session_id).map_err(|e| e.to_string())?;
    state
        .db
        .get_session_events(&id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_session(state: State<'_, AppState>, session_id: String) -> Result<(), String> {
    let id = Uuid::parse_str(&session_id).map_err(|e| e.to_string())?;

    state
        .db
        .delete_session(&id)
        .await
        .map_err(|e| e.to_string())
}

fn validate_export(format: &str, path: Option<&str>) -> Result<(), String> {
    let expected = match format {
        "text" => "txt",
        "json" | "html" | "pdf" | "xlsx" => format,
        _ => return Err("Unsupported session format".into()),
    };
    let Some(target) = path.map(Path::new) else {
        return match format {
            "pdf" | "xlsx" => Err("Choose an output file for this format".into()),
            _ => Ok(()),
        };
    };
    let has_extension = target
        .extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case(expected));
    let regular_name = target
        .file_name()
        .and_then(|s| s.to_str())
        .is_some_and(|name| !name.contains(':'));
    if !target.is_absolute() || !regular_name || !has_extension || target.is_symlink() {
        return Err(format!("Choose a .{expected} file using the save dialog"));
    }
    Ok(())
}

#[tauri::command]
pub async fn export_session(
    state: State<'_, AppState>,
    session_id: String,
    format: String,
    output_path: Option<String>,
) -> Result<String, String> {
    validate_export(&format, output_path.as_deref())?;
    let id = Uuid::parse_str(&session_id).map_err(|e| e.to_string())?;
    let (session, events) = state
        .db
        .session_snapshot(&id)
        .await
        .map_err(|e| e.to_string())?;

    // Keep document rendering and filesystem I/O off the async worker threads.
    tokio::task::spawn_blocking(move || {
        let bytes = match format.as_str() {
            "pdf" => export::export_session_pdf(&session, &events)?,
            "xlsx" => export::export_session_xlsx(&session, &events)?,
            "html" => export::export_session_html(&session, &events).into_bytes(),
            "json" => serde_json::to_vec_pretty(&export::export_session_json(&session, &events))
                .map_err(|e| e.to_string())?,
            "text" => export::export_session_text(&session, &events).into_bytes(),
            _ => return Err("Unsupported session format".into()),
        };
        if let Some(path) = output_path {
            std::fs::write(&path, bytes).map_err(|e| format!("Failed to write report: {e}"))?;
            Ok(path)
        } else {
            String::from_utf8(bytes).map_err(|e| e.to_string())
        }
    })
    .await
    .map_err(|e| format!("Report task failed: {e}"))?
}

// --- Phase 8: Session Monitoring ---

#[tauri::command]
pub async fn start_monitoring(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<(), String> {
    let id = Uuid::parse_str(&session_id).map_err(|e| e.to_string())?;

    // Get current connection state
    let info = state.connection_monitor.current_state();
    let initial_state = serde_json::to_string(&info.state)
        .unwrap_or_default()
        .trim_matches('"')
        .to_string();

    state
        .session_recorder
        .start(id, initial_state)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn stop_monitoring(
    state: State<'_, AppState>,
) -> Result<Option<MonitoringSessionInfo>, String> {
    state
        .session_recorder
        .stop()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_monitoring_status(
    state: State<'_, AppState>,
) -> Result<Option<MonitoringSessionInfo>, String> {
    state
        .session_recorder
        .get_active_with_counts()
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_session_disconnect_analysis(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<SessionDisconnectAnalysis, String> {
    let id = Uuid::parse_str(&session_id).map_err(|e| e.to_string())?;

    state
        .session_recorder
        .disconnect_analysis(&id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_session_state_transitions(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<Vec<StateTransitionRecord>, String> {
    let id = Uuid::parse_str(&session_id).map_err(|e| e.to_string())?;
    state
        .db
        .get_session_state_transitions(&id)
        .await
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_extension_must_match_the_report_format() {
        let directory = std::env::temp_dir();
        for (format, extension) in [
            ("json", "json"),
            ("text", "txt"),
            ("html", "html"),
            ("pdf", "PDF"),
            ("xlsx", "xlsx"),
        ] {
            let path = directory.join(format!("Case #5.{extension}"));
            assert!(validate_export(format, path.to_str()).is_ok());
            assert!(validate_export(format, directory.join("case.txt.exe").to_str()).is_err());
            assert!(validate_export(
                format,
                directory.join(format!("case:stream.{extension}")).to_str()
            )
            .is_err());
        }
        assert!(validate_export("json", Some("relative.json")).is_err());
        assert!(validate_export("json", None).is_ok());
        assert!(validate_export("xlsx", None).is_err());
        assert!(validate_export("batch", None).is_err());
    }
}
