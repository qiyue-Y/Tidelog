#[cfg(desktop)]
mod ai;
mod commands;
mod db;
mod domain;
#[cfg(desktop)]
mod secrets;
mod sync;
#[cfg(target_os = "android")]
mod update_plugin;

#[cfg(desktop)]
use std::path::PathBuf;

use tauri::Manager;
#[cfg(desktop)]
use tauri::{
    Emitter,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

use db::{DB_FILE_NAME, Db};

#[tauri::command]
fn ping() -> String {
    "pong".to_string()
}

#[cfg(desktop)]
fn show_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(error) = commands::sticky::sync_visibility(&handle) {
            eprintln!("任务便签同步失败: {error}");
        }
    });
}

#[cfg(desktop)]
fn request_tray_quit(app: &tauri::AppHandle) {
    if app.emit("tray-exit-requested", ()).is_err() {
        app.exit(0);
    }
}

#[cfg(desktop)]
fn setup_tray(app: &tauri::App) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "显示 Tidelog", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出 Tidelog", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &quit])?;

    let mut builder = TrayIconBuilder::with_id("tidelog-tray")
        .tooltip("Tidelog")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => show_main_window(app),
            "quit" => request_tray_quit(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }
    let tray = builder.build(app)?;
    app.manage(tray);
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut builder = tauri::Builder::default();
    #[cfg(desktop)]
    {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }));
    }

    #[cfg(desktop)]
    {
        builder = builder.on_window_event(|window, event| {
            if window.label() == "main" {
                match event {
                    tauri::WindowEvent::Destroyed => window.app_handle().exit(0),
                    tauri::WindowEvent::Resized(_) | tauri::WindowEvent::Focused(_) => {
                        let app = window.app_handle().clone();
                        tauri::async_runtime::spawn(async move {
                            if let Err(error) = commands::sticky::sync_visibility(&app) {
                                eprintln!("任务便签同步失败: {error}");
                            }
                        });
                    }
                    _ => {}
                }
            }
        });
    }

    #[cfg(desktop)]
    {
        builder = builder.invoke_handler(tauri::generate_handler![
            ping,
            commands::entries::get_logical_date,
            commands::entries::get_entry,
            commands::entries::save_entry,
            commands::entries::list_entries,
            commands::entries::delete_entry,
            commands::plan::get_plan,
            commands::plan::add_plan_item,
            commands::plan::set_plan_item_done,
            commands::plan::delete_plan_item,
            commands::tasks::accept_task,
            commands::tasks::create_manual_task,
            commands::tasks::delete_task,
            commands::threads::list_threads,
            commands::threads::get_thread,
            commands::threads::create_thread,
            commands::threads::rename_thread,
            commands::threads::merge_threads,
            commands::threads::undo_merge,
            commands::threads::archive_thread,
            commands::threads::unarchive_thread,
            commands::threads::assign_task_thread,
            commands::threads::add_mention,
            commands::week::get_week,
            commands::settings::get_settings,
            commands::settings::set_settings,
            commands::ai::set_ai_key,
            commands::ai::get_ai_key_status,
            commands::ai::test_ai_connection,
            commands::ai::list_ai_models,
            commands::ai::extract_tasks,
            commands::ai::generate_week,
            commands::ai::update_summary,
            commands::ai::save_manual_summary,
            commands::ai::get_summary,
            commands::ai::list_summaries,
            commands::settings::get_close_action,
            commands::settings::set_close_action,
            commands::app::hide_main_window,
            commands::app::quit_app,
            commands::autostart::get_autostart_enabled,
            commands::autostart::set_autostart_enabled,
            commands::sticky::get_sticky_note,
            commands::sticky::set_sticky_note,
            commands::sticky::set_sticky_collapsed,
            commands::sticky::save_sticky_position,
            commands::sticky::open_main_window,
            commands::sync::start_sync_listen,
            commands::sync::stop_sync_listen,
            commands::sync::get_sync_state,
            commands::sync::submit_pair_code,
            commands::sync::reject_pair,
            commands::sync::list_conflict_copies,
            commands::sync::resolve_conflict_copy
        ]);
    }

    #[cfg(mobile)]
    {
        #[cfg(target_os = "android")]
        {
            builder = builder
                .plugin(sync::local_network::plugin())
                .plugin(update_plugin::plugin());
        }
        builder = builder.invoke_handler(tauri::generate_handler![
            ping,
            commands::entries::get_logical_date,
            commands::entries::get_entry,
            commands::entries::save_entry,
            commands::week::get_week,
            commands::settings::get_settings,
            commands::settings::set_settings,
            commands::sync::get_sync_state,
            commands::sync::ensure_local_network_permission,
            commands::sync::scan_sync_peers,
            commands::sync::request_pair,
            commands::sync::cancel_pair,
            commands::sync::preview_sync,
            commands::sync::run_sync,
            commands::sync::list_conflict_copies,
            commands::sync::resolve_conflict_copy,
            commands::update::get_app_version,
            commands::update::check_app_update,
            commands::update::download_android_update,
            commands::update::get_update_progress,
            commands::update::install_android_update,
            commands::update::open_android_install_permission
        ]);
    }

    builder = builder.setup(|app| -> Result<(), Box<dyn std::error::Error>> {
        let data_dir = {
            #[cfg(desktop)]
            {
                match std::env::var_os("TIDELOG_DATA_DIR") {
                    Some(path) => PathBuf::from(path),
                    None => app.path().app_local_data_dir()?,
                }
            }
            #[cfg(mobile)]
            {
                app.path().app_local_data_dir()?
            }
        };
        std::fs::create_dir_all(&data_dir)?;
        #[cfg(desktop)]
        secrets::init(data_dir.clone());
        let db = Db::open(data_dir.join(DB_FILE_NAME))?;
        let sync_runtime = sync::runtime::SyncRuntime::new(db.clone(), data_dir.clone());
        app.manage(db);
        app.manage(sync_runtime);

        #[cfg(mobile)]
        app.manage(commands::update::UpdateRuntime::default());
        #[cfg(target_os = "android")]
        commands::update::cleanup_stale_updates(app.handle());

        #[cfg(desktop)]
        {
            setup_tray(app)?;

            let start_hidden = std::env::args().any(|arg| arg == "--hidden");
            if start_hidden {
                if let Some(main) = app.get_webview_window("main") {
                    let _ = main.hide();
                }
                let handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(error) = commands::sticky::sync_visibility(&handle) {
                        eprintln!("任务便签同步失败: {error}");
                    }
                });
            } else {
                let handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    if let Some(main) = handle.get_webview_window("main") {
                        let _ = main.unminimize();
                        let _ = main.show();
                        let _ = main.set_focus();
                    }
                });
            }
        }
        Ok(())
    });

    builder
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::ping;

    #[test]
    fn ping_returns_pong() {
        assert_eq!(ping(), "pong");
    }
}
