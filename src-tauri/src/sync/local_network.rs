#![cfg(target_os = "android")]

use tauri::plugin::{Builder, PluginHandle, TauriPlugin};
use tauri::{Manager, Wry};

pub struct LocalNetworkHandle(PluginHandle<Wry>);

pub fn plugin() -> TauriPlugin<Wry> {
    Builder::new("local-network")
        .setup(|app, api| {
            let handle = api.register_android_plugin("com.tidelog.app", "LocalNetworkPlugin")?;
            app.manage(LocalNetworkHandle(handle));
            Ok(())
        })
        .build()
}

pub async fn ensure_permission(app: &tauri::AppHandle) -> Result<(), String> {
    let Some(state) = app.try_state::<LocalNetworkHandle>() else {
        return Err("本地网络权限插件未初始化".to_string());
    };
    state
        .0
        .run_mobile_plugin_async::<serde_json::Value>("ensurePermission", ())
        .await
        .map(|_| ())
        .map_err(|error| error.to_string())
}
