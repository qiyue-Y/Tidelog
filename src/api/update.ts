import { invoke } from "@tauri-apps/api/core";

export interface AppVersion {
  version: string;
  versionCode?: number;
}

export interface AppUpdateInfo {
  version: string;
  notes: string;
  date?: string;
  size?: number;
  versionCode?: number;
}

export interface UpdateProgress {
  active: boolean;
  downloaded: number;
  total: number;
}

export type InstallStatus = "started" | "permission_required";

export function getAppVersion(): Promise<AppVersion> {
  return invoke<AppVersion>("get_app_version");
}

export function checkAppUpdate(): Promise<AppUpdateInfo | null> {
  return invoke<AppUpdateInfo | null>("check_app_update");
}

export function downloadAndroidUpdate(): Promise<void> {
  return invoke<void>("download_android_update");
}

export function getUpdateProgress(): Promise<UpdateProgress> {
  return invoke<UpdateProgress>("get_update_progress");
}

export function installAndroidUpdate(): Promise<InstallStatus> {
  return invoke<InstallStatus>("install_android_update");
}

export function openAndroidInstallPermission(): Promise<void> {
  return invoke<void>("open_android_install_permission");
}
