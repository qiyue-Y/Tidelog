import { computed, ref } from "vue";
import {
  checkAppUpdate,
  downloadAndroidUpdate,
  getAppVersion,
  getUpdateProgress,
  installAndroidUpdate,
  openAndroidInstallPermission,
  type AppUpdateInfo,
  type UpdateProgress,
} from "../api/update";
import { errorMessage } from "./shared";

export type UpdatePhase =
  | "idle"
  | "checking"
  | "up-to-date"
  | "available"
  | "downloading"
  | "downloaded"
  | "permission-required"
  | "installing"
  | "error";

export const updateVersion = ref("");
export const updateVersionCode = ref<number | null>(null);
export const updatePhase = ref<UpdatePhase>("idle");
export const updateInfo = ref<AppUpdateInfo | null>(null);
export const updateProgress = ref<UpdateProgress>({
  active: false,
  downloaded: 0,
  total: 0,
});
export const updateError = ref("");
export const updateNotice = ref("");
export const updateHasAvailable = computed(() => updateInfo.value !== null);
export const updatePercent = computed(() => {
  if (updateProgress.value.total <= 0) return 0;
  return Math.min(
    100,
    Math.round((updateProgress.value.downloaded / updateProgress.value.total) * 100),
  );
});

let initialized = false;
let downloading = false;
let installing = false;
let progressTimer: number | null = null;
let activeCheck: Promise<{ next: AppUpdateInfo | null; error?: string }> | null =
  null;

function stopProgressPolling() {
  if (progressTimer !== null) {
    window.clearInterval(progressTimer);
    progressTimer = null;
  }
}

async function loadVersion() {
  try {
    const version = await getAppVersion();
    updateVersion.value = version.version;
    updateVersionCode.value = version.versionCode ?? null;
  } catch {
    updateVersion.value = "";
    updateVersionCode.value = null;
  }
}

async function pollProgress() {
  try {
    updateProgress.value = await getUpdateProgress();
  } catch {
    // 保持上一次进度；下载命令自身会返回失败原因
  }
}

function runUpdateCheck() {
  if (!activeCheck) {
    activeCheck = checkAppUpdate()
      .then((next) => ({ next }))
      .catch((error) => ({
        next: null as AppUpdateInfo | null,
        error: errorMessage(error),
      }))
      .finally(() => {
        activeCheck = null;
      });
  }
  return activeCheck;
}

async function checkUpdate(silent = false) {
  if (downloading || installing) return;
  if (
    updatePhase.value === "available" ||
    updatePhase.value === "downloading" ||
    updatePhase.value === "downloaded" ||
    updatePhase.value === "permission-required" ||
    updatePhase.value === "installing"
  ) {
    return;
  }
  if (!silent) {
    updatePhase.value = "checking";
    updateError.value = "";
    updateNotice.value = "";
  }
  const result = await runUpdateCheck();
  if (result.error !== undefined) {
    if (!silent) {
      updateError.value = result.error;
      updatePhase.value = "error";
    }
    return;
  }
  updateError.value = "";
  if (result.next) {
    updateInfo.value = result.next;
    updatePhase.value = "available";
  } else {
    updateInfo.value = null;
    updatePhase.value = "up-to-date";
  }
}

async function downloadUpdate() {
  if (downloading || installing || !updateInfo.value) return;
  if (updatePhase.value !== "available") return;
  downloading = true;
  updateError.value = "";
  updateNotice.value = "";
  updatePhase.value = "downloading";
  updateProgress.value = {
    active: true,
    downloaded: 0,
    total: updateInfo.value.size ?? 0,
  };
  progressTimer = window.setInterval(() => {
    void pollProgress();
  }, 300);
  try {
    await downloadAndroidUpdate();
    await pollProgress();
    const total = updateProgress.value.total || updateInfo.value.size || 0;
    updateProgress.value = {
      active: false,
      downloaded: total,
      total,
    };
    updatePhase.value = "downloaded";
  } catch (error) {
    updateError.value = errorMessage(error);
    updatePhase.value = "available";
    updateProgress.value = { active: false, downloaded: 0, total: 0 };
  } finally {
    stopProgressPolling();
    downloading = false;
  }
}

async function installUpdate() {
  if (installing || downloading || !updateInfo.value) return;
  if (updatePhase.value !== "downloaded" && updatePhase.value !== "permission-required") {
    return;
  }
  installing = true;
  updateError.value = "";
  updateNotice.value = "";
  const previous = updatePhase.value;
  updatePhase.value = "installing";
  try {
    const status = await installAndroidUpdate();
    if (status === "permission_required") {
      updatePhase.value = "permission-required";
    } else {
      updatePhase.value = "downloaded";
      updateNotice.value = "已打开系统安装器，请按提示完成安装";
    }
  } catch (error) {
    updateError.value = errorMessage(error);
    updatePhase.value = previous;
  } finally {
    installing = false;
  }
}

async function openInstallPermission() {
  updateError.value = "";
  try {
    await openAndroidInstallPermission();
  } catch (error) {
    updateError.value = errorMessage(error);
  }
}

export function initAppUpdate() {
  if (initialized) return;
  initialized = true;
  void loadVersion();
  window.setTimeout(() => {
    void checkUpdate(true);
  }, 3000);
}

export {
  checkUpdate,
  downloadUpdate,
  installUpdate,
  openInstallPermission,
};
