mod commands;
mod db;
mod domain;

use std::path::PathBuf;

use tauri::Manager;

use db::{DB_FILE_NAME, Db};

#[tauri::command]
fn ping() -> String {
    "pong".to_string()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut builder = tauri::Builder::default();
    #[cfg(desktop)]
    {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }));
    }

    builder
        .setup(|app| -> Result<(), Box<dyn std::error::Error>> {
            let data_dir = match std::env::var_os("TIDELOG_DATA_DIR") {
                Some(path) => PathBuf::from(path),
                None => app.path().app_local_data_dir()?,
            };
            std::fs::create_dir_all(&data_dir)?;
            let db = Db::open(data_dir.join(DB_FILE_NAME))?;
            app.manage(db);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            ping,
            commands::entries::get_logical_date,
            commands::entries::get_entry,
            commands::entries::save_entry,
            commands::entries::list_entries,
            commands::entries::delete_entry,
            commands::settings::get_settings,
            commands::settings::set_settings
        ])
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
