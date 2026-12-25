use tauri::State;

use crate::db::AppError;
use crate::db::Db;
use crate::db::tasks::TaskView;
use crate::db::threads::{ThreadCard, ThreadDetail, ThreadMention};

#[tauri::command]
pub fn list_threads(db: State<'_, Db>, filter: String) -> Result<Vec<ThreadCard>, AppError> {
    db.list_threads(&filter)
}

#[tauri::command]
pub fn get_thread(db: State<'_, Db>, id: String) -> Result<ThreadDetail, AppError> {
    db.get_thread(&id)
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
pub fn rename_thread(db: State<'_, Db>, id: String, name: String) -> Result<ThreadCard, AppError> {
    db.rename_thread(&id, &name)
}

#[tauri::command]
pub fn merge_threads(
    db: State<'_, Db>,
    target_id: String,
    source_ids: Vec<String>,
) -> Result<ThreadCard, AppError> {
    db.merge_threads(&target_id, &source_ids)
}

#[tauri::command]
pub fn undo_merge(db: State<'_, Db>, merge_log_id: String) -> Result<ThreadCard, AppError> {
    db.undo_merge(&merge_log_id)
}

#[tauri::command]
pub fn archive_thread(db: State<'_, Db>, id: String) -> Result<ThreadCard, AppError> {
    db.archive_thread(&id)
}

#[tauri::command]
pub fn unarchive_thread(db: State<'_, Db>, id: String) -> Result<ThreadCard, AppError> {
    db.unarchive_thread(&id)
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
