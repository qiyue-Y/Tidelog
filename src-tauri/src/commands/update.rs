use std::sync::Mutex;

use serde::Serialize;
use tauri::State;

use crate::db::AppError;
use crate::domain::update::{
    AndroidUpdateManifest, MAX_UPDATE_MANIFEST_BYTES, apk_file_name, is_update_available,
    parse_android_manifest,
};

#[cfg(target_os = "android")]
use std::path::PathBuf;
#[cfg(target_os = "android")]
use std::time::Duration;
#[cfg(target_os = "android")]
use tauri::Manager;
#[cfg(target_os = "android")]
use tokio::io::AsyncWriteExt;

const UPDATE_MANIFEST_URL: &str =
    "https://github.com/qiyue-Y/Tidelog/releases/latest/download/latest-android.json";
const CHECK_TIMEOUT_SECS: u64 = 15;
const DOWNLOAD_TIMEOUT_SECS: u64 = 600;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppVersion {
    pub version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version_code: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppUpdateInfo {
    pub version: String,
    pub notes: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version_code: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgress {
    pub active: bool,
    pub downloaded: u64,
    pub total: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallStatus {
    Started,
    PermissionRequired,
}

#[cfg(target_os = "android")]
#[derive(Debug, Clone)]
struct DownloadedApk {
    path: PathBuf,
    sha256: String,
    size: u64,
}

#[derive(Default)]
struct UpdateState {
    active: bool,
    downloaded: u64,
    total: u64,
    #[cfg(target_os = "android")]
    apk: Option<DownloadedApk>,
}

#[derive(Default)]
pub struct UpdateRuntime {
    state: Mutex<UpdateState>,
}

fn update_error(message: impl Into<String>) -> AppError {
    AppError::new("UPDATE_FAILED", message)
}

#[cfg(target_os = "android")]
fn current_version(
    app: &tauri::AppHandle,
) -> impl std::future::Future<Output = Result<(String, u64), AppError>> + '_ {
    async move {
        let version = crate::update_plugin::app_version(app)
            .await
            .map_err(|message| update_error(format!("读取当前版本失败：{message}")))?;
        Ok((version.version_name, version.version_code))
    }
}

#[cfg(target_os = "android")]
fn network_error(error: reqwest::Error, action: &str) -> AppError {
    let detail = if error.is_timeout() {
        "请求超时，请检查网络".to_string()
    } else if error.is_connect() {
        "无法连接 GitHub，请检查网络".to_string()
    } else {
        format!("网络错误（{error}）")
    };
    update_error(format!("{action}：{detail}"))
}

#[cfg(target_os = "android")]
async fn fetch_manifest(action: &str) -> Result<AndroidUpdateManifest, AppError> {
    let client = reqwest::Client::builder()
        .user_agent("Tidelog")
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(CHECK_TIMEOUT_SECS))
        .build()
        .map_err(|error| network_error(error, action))?;
    let mut response = client
        .get(UPDATE_MANIFEST_URL)
        .send()
        .await
        .map_err(|error| network_error(error, action))?;
    if !response.status().is_success() {
        return Err(update_error(format!(
            "{action}：服务器返回 {}",
            response.status().as_u16()
        )));
    }
    if let Some(length) = response.content_length()
        && length > MAX_UPDATE_MANIFEST_BYTES as u64
    {
        return Err(update_error(format!("{action}：更新清单过大")));
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| network_error(error, action))?
    {
        if bytes.len() + chunk.len() > MAX_UPDATE_MANIFEST_BYTES {
            return Err(update_error(format!("{action}：更新清单过大")));
        }
        bytes.extend_from_slice(&chunk);
    }
    parse_android_manifest(&bytes)
        .map_err(|error| update_error(format!("{action}：{}", error.message)))
}

#[tauri::command]
pub async fn get_app_version(app: tauri::AppHandle) -> Result<AppVersion, AppError> {
    #[cfg(target_os = "android")]
    {
        let (version, version_code) = current_version(&app).await?;
        Ok(AppVersion {
            version,
            version_code: Some(version_code),
        })
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Err(update_error("当前平台暂不支持应用内更新"))
    }
}

#[tauri::command]
pub async fn check_app_update(app: tauri::AppHandle) -> Result<Option<AppUpdateInfo>, AppError> {
    #[cfg(target_os = "android")]
    {
        let (_, current_code) = current_version(&app).await?;
        let manifest = fetch_manifest("检查更新失败").await?;
        if !is_update_available(manifest.version_code, current_code) {
            return Ok(None);
        }
        Ok(Some(AppUpdateInfo {
            version: manifest.version_name,
            notes: manifest.notes,
            date: (!manifest.pub_date.trim().is_empty()).then_some(manifest.pub_date),
            size: Some(manifest.size),
            version_code: Some(manifest.version_code),
        }))
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Err(update_error("当前平台暂不支持应用内更新"))
    }
}

#[cfg(target_os = "android")]
async fn download_inner(app: &tauri::AppHandle, runtime: &UpdateRuntime) -> Result<(), AppError> {
    let (_, current_code) = current_version(app).await?;
    let manifest = fetch_manifest("下载失败").await?;
    if !is_update_available(manifest.version_code, current_code) {
        return Err(update_error("下载失败：当前已是最新版本"));
    }
    let cache_dir = app
        .path()
        .app_cache_dir()
        .map_err(|error| update_error(format!("下载失败：无法获取缓存目录（{error}）")))?;
    let updates_dir = cache_dir.join("updates");
    tokio::fs::create_dir_all(&updates_dir)
        .await
        .map_err(|error| update_error(format!("下载失败：无法创建缓存目录（{error}）")))?;
    let file_name = apk_file_name(&manifest.version_name);
    let final_path = updates_dir.join(&file_name);
    let part_path = updates_dir.join(format!("{file_name}.part"));
    if let Ok(mut state) = runtime.state.lock() {
        state.downloaded = 0;
        state.total = manifest.size;
    }
    let result: Result<(), AppError> = async {
        let client = reqwest::Client::builder()
            .user_agent("Tidelog")
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(DOWNLOAD_TIMEOUT_SECS))
            .build()
            .map_err(|error| network_error(error, "下载失败"))?;
        let mut response = client
            .get(&manifest.apk_url)
            .send()
            .await
            .map_err(|error| network_error(error, "下载失败"))?;
        if !response.status().is_success() {
            return Err(update_error(format!(
                "下载失败：服务器返回 {}",
                response.status().as_u16()
            )));
        }
        let mut file = tokio::fs::File::create(&part_path)
            .await
            .map_err(|error| update_error(format!("下载失败：无法写入缓存（{error}）")))?;
        let mut downloaded = 0u64;
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|error| network_error(error, "下载失败"))?
        {
            downloaded = downloaded.saturating_add(chunk.len() as u64);
            if downloaded > manifest.size {
                return Err(update_error("下载失败：文件大小超出清单值"));
            }
            file.write_all(&chunk)
                .await
                .map_err(|error| update_error(format!("下载失败：写入缓存失败（{error}）")))?;
            if let Ok(mut state) = runtime.state.lock() {
                state.downloaded = downloaded;
            }
        }
        file.flush()
            .await
            .map_err(|error| update_error(format!("下载失败：写入缓存失败（{error}）")))?;
        drop(file);
        if downloaded != manifest.size {
            return Err(update_error(format!(
                "下载失败：文件大小不一致（{downloaded} / {}）",
                manifest.size
            )));
        }
        let _ = tokio::fs::remove_file(&final_path).await;
        tokio::fs::rename(&part_path, &final_path)
            .await
            .map_err(|error| update_error(format!("下载失败：保存更新包失败（{error}）")))?;
        Ok(())
    }
    .await;
    match result {
        Ok(()) => {
            if let Ok(mut state) = runtime.state.lock() {
                state.active = false;
                state.downloaded = manifest.size;
                state.total = manifest.size;
                state.apk = Some(DownloadedApk {
                    path: final_path,
                    sha256: manifest.sha256,
                    size: manifest.size,
                });
            }
            Ok(())
        }
        Err(error) => {
            let _ = tokio::fs::remove_file(&part_path).await;
            if let Ok(mut state) = runtime.state.lock() {
                state.active = false;
                state.downloaded = 0;
                state.total = 0;
                state.apk = None;
            }
            Err(error)
        }
    }
}

#[tauri::command]
pub async fn download_android_update(
    app: tauri::AppHandle,
    runtime: State<'_, UpdateRuntime>,
) -> Result<(), AppError> {
    {
        let mut state = runtime
            .state
            .lock()
            .map_err(|_| update_error("下载失败：更新状态不可用"))?;
        if state.active {
            return Err(update_error("下载失败：更新包正在下载中"));
        }
        state.active = true;
        state.downloaded = 0;
        state.total = 0;
        #[cfg(target_os = "android")]
        {
            state.apk = None;
        }
    }
    #[cfg(target_os = "android")]
    {
        download_inner(&app, &runtime).await
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        if let Ok(mut state) = runtime.state.lock() {
            state.active = false;
        }
        Err(update_error("当前平台暂不支持应用内更新"))
    }
}

#[tauri::command]
pub fn get_update_progress(runtime: State<'_, UpdateRuntime>) -> Result<UpdateProgress, AppError> {
    let state = runtime
        .state
        .lock()
        .map_err(|_| update_error("更新状态不可用"))?;
    Ok(UpdateProgress {
        active: state.active,
        downloaded: state.downloaded,
        total: state.total,
    })
}

#[tauri::command]
pub async fn install_android_update(
    app: tauri::AppHandle,
    runtime: State<'_, UpdateRuntime>,
) -> Result<InstallStatus, AppError> {
    #[cfg(target_os = "android")]
    {
        let apk = {
            let state = runtime
                .state
                .lock()
                .map_err(|_| update_error("安装失败：更新状态不可用"))?;
            state
                .apk
                .clone()
                .ok_or_else(|| update_error("安装失败：还没有下载更新包"))?
        };
        let path = apk.path.to_string_lossy().into_owned();
        let status = crate::update_plugin::install_apk(&app, &path, &apk.sha256, apk.size)
            .await
            .map_err(|message| update_error(format!("安装失败：{message}")))?;
        match status.as_str() {
            "permission_required" => Ok(InstallStatus::PermissionRequired),
            "started" => Ok(InstallStatus::Started),
            other => Err(update_error(format!(
                "安装失败：系统返回未知状态（{other}）"
            ))),
        }
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, runtime);
        Err(update_error("当前平台暂不支持应用内更新"))
    }
}

#[tauri::command]
pub async fn open_android_install_permission(app: tauri::AppHandle) -> Result<(), AppError> {
    #[cfg(target_os = "android")]
    {
        crate::update_plugin::open_install_settings(&app)
            .await
            .map_err(|message| update_error(format!("无法打开系统设置：{message}")))
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Err(update_error("当前平台暂不支持应用内更新"))
    }
}

#[cfg(target_os = "android")]
pub fn cleanup_stale_updates(app: &tauri::AppHandle) {
    let Ok(cache_dir) = app.path().app_cache_dir() else {
        return;
    };
    let Ok(entries) = std::fs::read_dir(cache_dir.join("updates")) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            let _ = std::fs::remove_file(path);
        }
    }
}
