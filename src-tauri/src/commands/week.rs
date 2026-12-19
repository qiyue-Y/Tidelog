use chrono::Local;
use tauri::State;

use crate::db::week::WeekView;
use crate::db::{AppError, Db};
use crate::domain::logical_date::logical_date;

#[tauri::command]
pub fn get_week(db: State<'_, Db>, week_start: String) -> Result<WeekView, AppError> {
    let today = logical_date(Local::now().naive_local(), db.boundary_hour()?);
    db.get_week(&week_start, &today.format("%Y-%m-%d").to_string())
}
