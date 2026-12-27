use tauri::State;

use crate::db::settings::Settings;
use crate::db::{AppError, Db};

#[tauri::command]
pub fn get_settings(db: State<'_, Db>) -> Result<Settings, AppError> {
    db.get_settings()
}

#[tauri::command]
pub fn set_settings(db: State<'_, Db>, settings: Settings) -> Result<Settings, AppError> {
    db.set_settings(settings)
}

#[cfg(desktop)]
#[tauri::command]
pub fn get_close_action(db: State<'_, Db>) -> Result<String, AppError> {
    db.close_action()
}

#[cfg(desktop)]
#[tauri::command]
pub fn set_close_action(db: State<'_, Db>, action: String) -> Result<String, AppError> {
    db.set_close_action(&action)
}
