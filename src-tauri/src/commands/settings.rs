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
