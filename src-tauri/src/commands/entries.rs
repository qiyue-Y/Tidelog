use chrono::Local;
use serde::Serialize;
use tauri::State;

#[cfg(desktop)]
use crate::db::entries::EntryBrief;
use crate::db::entries::EntryWithTasks;
use crate::db::{AppError, Db};
use crate::domain::logical_date::{logical_date, week_start};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogicalDate {
    pub date: String,
    pub week_start: String,
}

#[tauri::command]
pub fn get_logical_date(db: State<'_, Db>) -> Result<LogicalDate, AppError> {
    let today = logical_date(Local::now().naive_local(), db.boundary_hour()?);
    Ok(LogicalDate {
        date: today.format("%Y-%m-%d").to_string(),
        week_start: week_start(today).format("%Y-%m-%d").to_string(),
    })
}

#[tauri::command]
pub fn get_entry(db: State<'_, Db>, date: String) -> Result<Option<EntryWithTasks>, AppError> {
    db.get_entry(&date)
}

#[tauri::command]
pub fn save_entry(
    db: State<'_, Db>,
    date: String,
    body: String,
    mood: Option<i64>,
    plan: String,
) -> Result<EntryWithTasks, AppError> {
    db.save_entry(&date, &body, mood, &plan)
}

#[cfg(desktop)]
#[tauri::command]
pub fn list_entries(
    db: State<'_, Db>,
    from: String,
    to: String,
) -> Result<Vec<EntryBrief>, AppError> {
    db.list_entries(&from, &to)
}

#[cfg(desktop)]
#[tauri::command]
pub fn delete_entry(db: State<'_, Db>, date: String) -> Result<(), AppError> {
    db.delete_entry(&date)
}
