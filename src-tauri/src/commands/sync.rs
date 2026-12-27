use tauri::State;

use crate::db::AppError;
use crate::sync::ConflictCopyView;
#[cfg(desktop)]
use crate::sync::ListenStart;
#[cfg(desktop)]
use crate::sync::runtime;
use crate::sync::runtime::SyncRuntime;
use crate::sync::session;
#[cfg(mobile)]
use crate::sync::session::PairStartView;
#[cfg(mobile)]
use crate::sync::{SyncPreview, SyncReport};

#[cfg(desktop)]
#[tauri::command]
pub async fn start_sync_listen(runtime: State<'_, SyncRuntime>) -> Result<ListenStart, AppError> {
    runtime::start_sync_listen(&runtime.inner).await
}

#[cfg(desktop)]
#[tauri::command]
pub fn stop_sync_listen(runtime: State<'_, SyncRuntime>) -> Result<(), AppError> {
    runtime::stop_sync_listen(&runtime.inner);
    Ok(())
}

#[tauri::command]
pub fn get_sync_state(
    runtime: State<'_, SyncRuntime>,
) -> Result<crate::sync::runtime::SyncStateView, AppError> {
    Ok(session::get_sync_state(&runtime.inner))
}

#[cfg(mobile)]
#[tauri::command]
pub async fn request_pair(
    runtime: State<'_, SyncRuntime>,
    addr: String,
) -> Result<PairStartView, AppError> {
    session::request_pair(&runtime.inner, &addr).await
}

#[cfg(mobile)]
#[tauri::command]
pub fn cancel_pair(runtime: State<'_, SyncRuntime>) -> Result<(), AppError> {
    session::cancel_pair(&runtime.inner)
}

#[cfg(desktop)]
#[tauri::command]
pub fn submit_pair_code(runtime: State<'_, SyncRuntime>, code: String) -> Result<(), AppError> {
    session::submit_pair_code(&runtime.inner, &code)
}

#[cfg(desktop)]
#[tauri::command]
pub fn reject_pair(runtime: State<'_, SyncRuntime>) -> Result<(), AppError> {
    session::reject_pair(&runtime.inner)
}

#[cfg(mobile)]
#[tauri::command]
pub async fn preview_sync(
    runtime: State<'_, SyncRuntime>,
    addr: Option<String>,
) -> Result<SyncPreview, AppError> {
    session::preview_sync(&runtime.inner, addr).await
}

#[cfg(mobile)]
#[tauri::command]
pub async fn run_sync(
    runtime: State<'_, SyncRuntime>,
    addr: Option<String>,
    confirmed: bool,
) -> Result<SyncReport, AppError> {
    session::run_sync(&runtime.inner, addr, confirmed).await
}

#[tauri::command]
pub fn list_conflict_copies(
    runtime: State<'_, SyncRuntime>,
) -> Result<Vec<ConflictCopyView>, AppError> {
    session::list_conflict_copies(&runtime.inner)
}

#[tauri::command]
pub fn resolve_conflict_copy(
    runtime: State<'_, SyncRuntime>,
    id: String,
    action: String,
) -> Result<(), AppError> {
    session::resolve_conflict_copy(&runtime.inner, &id, &action)
}
