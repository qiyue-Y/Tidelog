use tauri::{AppHandle, Manager};

use crate::commands::sticky::sync_visibility;
use crate::db::AppError;

#[tauri::command]
pub async fn hide_main_window(app: AppHandle) -> Result<(), AppError> {
    if let Some(window) = app.get_webview_window("main") {
        window
            .hide()
            .map_err(|error| AppError::new("IO_ERROR", format!("隐藏主窗口失败：{error}")))?;
    }
    sync_visibility(&app)?;
    Ok(())
}

#[tauri::command]
pub fn quit_app(app: AppHandle) {
    app.exit(0);
}
