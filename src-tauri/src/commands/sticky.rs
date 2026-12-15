use std::sync::Mutex;

use serde::Serialize;
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Monitor, Position, Size, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder,
};

use crate::db::{AppError, Db};
use crate::domain::sticky_layout::{self as layout, Edge};

const STICKY_LABEL: &str = "sticky";
const MAIN_LABEL: &str = "main";
static VISIBILITY_LOCK: Mutex<()> = Mutex::new(());

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StickyNoteState {
    pub enabled: bool,
    pub edge: String,
}

struct WorkArea {
    left: f64,
    top: f64,
    right: f64,
    height: f64,
}

fn app_error(error: tauri::Error) -> AppError {
    AppError::new("IO_ERROR", error.to_string())
}

fn logical_work_area(monitor: &Monitor) -> WorkArea {
    let scale = monitor.scale_factor();
    let scale = if scale > 0.0 { scale } else { 1.0 };
    let area = monitor.work_area();
    let left = area.position.x as f64 / scale;
    let top = area.position.y as f64 / scale;
    let right = (area.position.x + area.size.width as i32) as f64 / scale;
    let bottom = (area.position.y + area.size.height as i32) as f64 / scale;
    WorkArea {
        left,
        top,
        right,
        height: bottom - top,
    }
}

fn monitor_for_app(app: &AppHandle) -> Result<Monitor, AppError> {
    app.primary_monitor()
        .map_err(app_error)?
        .ok_or_else(|| AppError::new("IO_ERROR", "找不到可用的显示器"))
}

fn monitor_for_window(window: &WebviewWindow) -> Result<Monitor, AppError> {
    if let Some(monitor) = window.current_monitor().map_err(app_error)? {
        return Ok(monitor);
    }
    if let Some(monitor) = window.primary_monitor().map_err(app_error)? {
        return Ok(monitor);
    }
    Err(AppError::new("IO_ERROR", "找不到可用的显示器"))
}

fn persist_position(db: &Db, window: &WebviewWindow) -> Result<Edge, AppError> {
    let monitor = monitor_for_window(window)?;
    let work = logical_work_area(&monitor);
    let scale = monitor.scale_factor();
    let scale = if scale > 0.0 { scale } else { 1.0 };
    let position = window.outer_position().map_err(app_error)?;
    let size = window.outer_size().map_err(app_error)?;
    let left = position.x as f64 / scale;
    let top = position.y as f64 / scale;
    let width = size.width as f64 / scale;
    let (edge, _) = layout::nearest_edge(left, top, width, work.left, work.top, work.right);
    db.set_sticky_note_edge(edge)?;

    match edge {
        Edge::Right | Edge::Left => {
            let top_offset = layout::top_offset_from_window_y(work.top, work.height, top);
            db.set_sticky_note_top(top_offset)?;
        }
        Edge::Top => {
            let left_offset =
                layout::left_offset_from_window_x(work.left, work.right - work.left, left);
            db.set_sticky_note_left(left_offset)?;
        }
    }
    Ok(edge)
}

fn apply_layout(
    app: &AppHandle,
    window: &WebviewWindow,
    collapsed: bool,
) -> Result<Edge, AppError> {
    let db = app.state::<Db>();
    let monitor = monitor_for_window(window)?;
    let work = logical_work_area(&monitor);
    let edge = db.sticky_note_edge()?;
    let stored_top = db.sticky_note_top()?;
    let stored_left = db.sticky_note_left()?;
    let top = layout::clamp_top_offset(work.height, stored_top);
    let left = layout::clamp_left_offset(work.right - work.left, stored_left);
    if (top - stored_top).abs() > f64::EPSILON {
        db.set_sticky_note_top(top)?;
    }
    if (left - stored_left).abs() > f64::EPSILON {
        db.set_sticky_note_left(left)?;
    }

    let bounds = if collapsed {
        layout::collapsed_bounds(
            edge,
            work.left,
            work.top,
            work.right,
            work.height,
            top,
            left,
        )
    } else {
        layout::expanded_bounds(
            edge,
            work.left,
            work.top,
            work.right,
            work.height,
            top,
            left,
        )
    };

    window
        .set_size(Size::Logical(LogicalSize::new(bounds.width, bounds.height)))
        .map_err(app_error)?;
    window
        .set_position(Position::Logical(LogicalPosition::new(bounds.x, bounds.y)))
        .map_err(app_error)?;
    let _ = window.show();
    Ok(edge)
}

pub(crate) fn create_sticky_window(app: &AppHandle) -> Result<WebviewWindow, AppError> {
    if let Some(window) = app.get_webview_window(STICKY_LABEL) {
        return Ok(window);
    }

    let db = app.state::<Db>();
    let monitor = monitor_for_app(app)?;
    let work = logical_work_area(&monitor);
    let edge = db.sticky_note_edge()?;
    let top = layout::clamp_top_offset(work.height, db.sticky_note_top()?);
    let left = layout::clamp_left_offset(work.right - work.left, db.sticky_note_left()?);
    let expanded_bounds = layout::expanded_bounds(
        edge,
        work.left,
        work.top,
        work.right,
        work.height,
        top,
        left,
    );
    let collapsed_bounds = layout::collapsed_bounds(
        edge,
        work.left,
        work.top,
        work.right,
        work.height,
        top,
        left,
    );
    let url = format!("index.html?sticky=1&edge={}", edge.as_str());

    // Windows 会给首次创建的窄窗口套一个最小宽度，先按展开尺寸建，再缩到标签。
    let window = WebviewWindowBuilder::new(app, STICKY_LABEL, WebviewUrl::App(url.into()))
        .title("Tidelog 任务便签")
        .inner_size(expanded_bounds.width, expanded_bounds.height)
        .position(expanded_bounds.x, expanded_bounds.y)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .focused(false)
        .closable(false)
        .visible(false)
        .shadow(false)
        .no_redirection_bitmap(true)
        .build()
        .map_err(app_error)?;

    window
        .set_size(Size::Logical(LogicalSize::new(
            collapsed_bounds.width,
            collapsed_bounds.height,
        )))
        .map_err(app_error)?;
    window
        .set_position(Position::Logical(LogicalPosition::new(
            collapsed_bounds.x,
            collapsed_bounds.y,
        )))
        .map_err(app_error)?;

    let _ = window.set_always_on_top(true);
    let _ = window.show();
    Ok(window)
}

pub(crate) fn sync_visibility(app: &AppHandle) -> Result<(), AppError> {
    let _guard = VISIBILITY_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let Some(main) = app.get_webview_window(MAIN_LABEL) else {
        return Ok(());
    };
    let minimized = main.is_minimized().map_err(app_error)?;
    let visible = main.is_visible().map_err(app_error)?;
    let db = app.state::<Db>();
    let enabled = db.sticky_note_enabled()?;
    let should_show = enabled && (minimized || !visible);

    if should_show {
        if app.get_webview_window(STICKY_LABEL).is_none() {
            create_sticky_window(app)?;
        }
    } else if let Some(sticky) = app.get_webview_window(STICKY_LABEL) {
        let _ = sticky.destroy();
    }
    Ok(())
}

#[tauri::command]
pub fn get_sticky_note(db: tauri::State<'_, Db>) -> Result<StickyNoteState, AppError> {
    Ok(StickyNoteState {
        enabled: db.sticky_note_enabled()?,
        edge: db.sticky_note_edge()?.as_str().to_string(),
    })
}

#[tauri::command]
pub async fn set_sticky_note(
    app: AppHandle,
    db: tauri::State<'_, Db>,
    enabled: bool,
) -> Result<StickyNoteState, AppError> {
    if enabled {
        db.set_sticky_note_enabled(true)?;
        if let Err(error) = sync_visibility(&app) {
            db.set_sticky_note_enabled(false)?;
            return Err(error);
        }
    } else {
        db.set_sticky_note_enabled(false)?;
        sync_visibility(&app)?;
    }

    let state = StickyNoteState {
        enabled,
        edge: db.sticky_note_edge()?.as_str().to_string(),
    };
    let _ = app.emit("sticky-changed", &state);
    Ok(state)
}

#[tauri::command]
pub async fn set_sticky_collapsed(
    app: AppHandle,
    db: tauri::State<'_, Db>,
    collapsed: bool,
) -> Result<String, AppError> {
    let Some(window) = app.get_webview_window(STICKY_LABEL) else {
        return Ok(db.sticky_note_edge()?.as_str().to_string());
    };
    if collapsed {
        persist_position(&db, &window)?;
    }
    let edge = apply_layout(&app, &window, collapsed)?;
    Ok(edge.as_str().to_string())
}

#[tauri::command]
pub async fn save_sticky_position(
    app: AppHandle,
    db: tauri::State<'_, Db>,
) -> Result<(), AppError> {
    let Some(window) = app.get_webview_window(STICKY_LABEL) else {
        return Ok(());
    };
    persist_position(&db, &window)?;
    Ok(())
}

#[tauri::command]
pub async fn open_main_window(app: AppHandle) -> Result<(), AppError> {
    let Some(window) = app.get_webview_window(MAIN_LABEL) else {
        return Ok(());
    };
    let _ = window.unminimize();
    let _ = window.show();
    window.set_focus().map_err(app_error)?;
    sync_visibility(&app)?;
    Ok(())
}
