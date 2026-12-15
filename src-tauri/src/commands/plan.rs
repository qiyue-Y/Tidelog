use tauri::State;

use crate::db::AppError;
use crate::db::Db;
use crate::db::plan::PlanItemView;

#[tauri::command]
pub fn get_plan(db: State<'_, Db>, date: String) -> Result<Vec<PlanItemView>, AppError> {
    db.get_plan(&date)
}

#[tauri::command]
pub fn add_plan_item(
    db: State<'_, Db>,
    date: String,
    text: String,
) -> Result<PlanItemView, AppError> {
    db.add_plan_item(&date, &text)
}

#[tauri::command]
pub fn set_plan_item_done(
    db: State<'_, Db>,
    id: String,
    done: bool,
) -> Result<PlanItemView, AppError> {
    db.set_plan_item_done(&id, done)
}

#[tauri::command]
pub fn delete_plan_item(db: State<'_, Db>, id: String) -> Result<(), AppError> {
    db.delete_plan_item(&id)
}
