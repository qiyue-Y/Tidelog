use std::os::windows::process::CommandExt;
use std::process::Command;

use crate::db::AppError;

const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "Tidelog";
const CREATE_NO_WINDOW: u32 = 0x08000000;

fn run_reg(args: &[&str]) -> Result<bool, AppError> {
    let output = Command::new("reg.exe")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|error| AppError::new("IO_ERROR", format!("启动 reg.exe 失败：{error}")))?;
    Ok(output.status.success())
}

fn autostart_value() -> Result<String, AppError> {
    let exe = std::env::current_exe()
        .map_err(|error| AppError::new("IO_ERROR", format!("取应用路径失败：{error}")))?;
    Ok(format!("\"{}\" --hidden", exe.display()))
}

#[tauri::command]
pub fn get_autostart_enabled() -> Result<bool, AppError> {
    run_reg(&["query", RUN_KEY, "/v", VALUE_NAME])
}

#[tauri::command]
pub fn set_autostart_enabled(enabled: bool) -> Result<bool, AppError> {
    if enabled {
        let value = autostart_value()?;
        let ok = run_reg(&[
            "add", RUN_KEY, "/v", VALUE_NAME, "/t", "REG_SZ", "/d", &value, "/f",
        ])?;
        if !ok {
            return Err(AppError::new("IO_ERROR", "写入开机自启动失败"));
        }
    } else {
        if !run_reg(&["query", RUN_KEY, "/v", VALUE_NAME])? {
            return Ok(false);
        }
        let ok = run_reg(&["delete", RUN_KEY, "/v", VALUE_NAME, "/f"])?;
        if !ok {
            return Err(AppError::new("IO_ERROR", "删除开机自启动失败"));
        }
    }
    Ok(enabled)
}
