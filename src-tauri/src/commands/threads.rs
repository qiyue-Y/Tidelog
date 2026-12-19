use tauri::State;

use crate::db::AppError;
use crate::db::Db;
use crate::db::tasks::TaskView;
use crate::db::threads::{ThreadCard, ThreadMention};

#[tauri::command]
pub fn list_threads(db: State<'_, Db>, filter: String) -> Result<Vec<ThreadCard>, AppError> {
    db.list_threads(&filter)
}

#[tauri::command]
pub fn create_thread(
    db: State<'_, Db>,
    name: String,
    kind: String,
) -> Result<ThreadCard, AppError> {
    db.create_thread(&name, &kind)
}

#[tauri::command]
pub fn assign_task_thread(
    db: State<'_, Db>,
    task_id: String,
    thread_id: Option<String>,
) -> Result<TaskView, AppError> {
    db.assign_task_thread(&task_id, thread_id.as_deref())
}

#[tauri::command]
pub fn add_mention(
    db: State<'_, Db>,
    thread_id: String,
    entry_id: String,
    quote: String,
) -> Result<ThreadMention, AppError> {
    db.add_mention(&thread_id, &entry_id, &quote)
}
