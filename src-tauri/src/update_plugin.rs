#![cfg(target_os = "android")]

use serde::Deserialize;
use tauri::plugin::mobile::PluginInvokeError;
use tauri::plugin::{Builder, PluginHandle, TauriPlugin};
use tauri::{Manager, State, Wry};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginAppVersion {
    pub version_name: String,
    pub version_code: u64,
}

#[derive(Debug, Clone, Deserialize)]
struct PluginInstallResult {
    status: String,
}

pub struct UpdatePluginHandle(PluginHandle<Wry>);

pub fn plugin() -> TauriPlugin<Wry> {
    Builder::new("app-update")
        .setup(|app, api| {
            let handle = api.register_android_plugin("com.tidelog.app", "UpdatePlugin")?;
            app.manage(UpdatePluginHandle(handle));
            Ok(())
        })
        .build()
}

fn plugin_error(error: PluginInvokeError) -> String {
    match error {
        PluginInvokeError::InvokeRejected(response) => {
            let fallback = response.to_string();
            response.message.unwrap_or(fallback)
        }
        other => other.to_string(),
    }
}

fn handle(app: &tauri::AppHandle) -> Result<State<'_, UpdatePluginHandle>, String> {
    app.try_state::<UpdatePluginHandle>()
        .ok_or_else(|| "更新插件未初始化".to_string())
}

pub async fn app_version(app: &tauri::AppHandle) -> Result<PluginAppVersion, String> {
    let state = handle(app)?;
    state
        .0
        .run_mobile_plugin_async::<PluginAppVersion>("appVersion", ())
        .await
        .map_err(plugin_error)
}

pub async fn install_apk(
    app: &tauri::AppHandle,
    path: &str,
    sha256: &str,
    size: u64,
) -> Result<String, String> {
    let payload = serde_json::json!({
        "path": path,
        "sha256": sha256,
        "size": size,
    });
    let state = handle(app)?;
    let result = state
        .0
        .run_mobile_plugin_async::<PluginInstallResult>("installApk", payload)
        .await
        .map_err(plugin_error)?;
    Ok(result.status)
}

pub async fn open_install_settings(app: &tauri::AppHandle) -> Result<(), String> {
    let state = handle(app)?;
    state
        .0
        .run_mobile_plugin_async::<serde_json::Value>("openInstallSettings", ())
        .await
        .map(|_| ())
        .map_err(plugin_error)
}
