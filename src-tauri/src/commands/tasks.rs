use tauri::State;

use crate::db::AppError;
use crate::db::Db;
use crate::db::tasks::TaskView;

#[tauri::command]
pub fn accept_task(
    db: State<'_, Db>,
    entry_id: String,
    start: usize,
    end: usize,
) -> Result<TaskView, AppError> {
    db.accept_task(&entry_id, start, end)
}

#[tauri::command]
pub fn create_manual_task(
    db: State<'_, Db>,
    entry_id: String,
    text: String,
) -> Result<TaskView, AppError> {
    db.create_manual_task(&entry_id, &text)
}

#[tauri::command]
pub fn delete_task(db: State<'_, Db>, task_id: String) -> Result<(), AppError> {
    db.delete_task(&task_id)
}
