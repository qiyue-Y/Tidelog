use chrono::Local;
use tauri::State;

use crate::db::week::{WeekAi, WeekView};
use crate::db::{AppError, Db};
use crate::domain::logical_date::logical_date;

#[tauri::command]
pub fn get_week(db: State<'_, Db>, week_start: String) -> Result<WeekView, AppError> {
    let today = logical_date(Local::now().naive_local(), db.boundary_hour()?);
    let mut view = db.get_week(&week_start, &today.format("%Y-%m-%d").to_string())?;
    view.ai = match db.current_summary("week", &view.week_start) {
        Ok(summary) => WeekAi {
            summary,
            error: None,
        },
        Err(error) => WeekAi {
            summary: None,
            error: Some(error.message),
        },
    };
    Ok(view)
}
