<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import {
  emit as emitTauri,
  listen,
  type UnlistenFn,
} from "@tauri-apps/api/event";
import {
  getEntry,
  getLogicalDate,
  saveEntry,
  type TaskView,
} from "./api/entries";
import { acceptTask, createManualTask, deleteTask } from "./api/tasks";
import {
  extractTasks,
  getAiKeyStatus,
  listAiModels,
  setAiKey,
  testAiConnection,
  type Candidate,
} from "./api/ai";
import {
  addPlanItem,
  deletePlanItem,
  getPlan,
  setPlanItemDone,
  type PlanItem,
} from "./api/plan";
import { getAutostartEnabled, setAutostartEnabled } from "./api/autostart";
import { hideMainWindow, quitApp } from "./api/appWindow";
import {
  getCloseAction,
  getSettings,
  setCloseAction,
  setSettings,
  type CloseAction,
} from "./api/settings";
import { getStickyNote, openMainWindow, setStickyNote } from "./api/sticky";
import {
  cancelPair,
  getSyncState,
  listConflictCopies,
  previewSync as previewSyncPlan,
  rejectPair,
  requestPair,
  resolveConflictCopy,
  runSync,
  startSyncListen,
  stopSyncListen,
  submitPairCode,
  type ConflictCopy,
  type SyncDiscovered,
  type SyncPreview,
  type SyncState,
} from "./api/sync";
import DatePicker from "./components/DatePicker.vue";
import MoodFace from "./components/MoodFace.vue";
import WeekView from "./components/WeekView.vue";
import ThreadsView from "./components/ThreadsView.vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { shiftDate } from "./lib/date";
import {
  resolveTheme,
  resolveThemePreference,
  THEME_KEY,
  type Theme,
  type ThemePreference,
} from "./lib/theme";

type LoadState = "loading" | "ready" | "error";
type SaveState = "idle" | "pending" | "saving" | "saved" | "error";
type EntrySnapshot = {
  date: string;
  body: string;
  mood: number | null;
  plan: string;
};

const weekdays = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"];
const moods = ["很低", "偏低", "一般", "不错", "很好"] as const;

const SIDEBAR_KEY = "tidelog-sidebar-collapsed";
const THEME_OPTIONS: Array<{ value: ThemePreference; label: string }> = [
  { value: "system", label: "跟随系统" },
  { value: "light", label: "浅色" },
  { value: "dark", label: "暗色" },
];

const darkQuery = window.matchMedia("(prefers-color-scheme: dark)");
const legacyTheme = localStorage.getItem(THEME_KEY);
const themePreference = ref<ThemePreference>(
  resolveThemePreference(null, legacyTheme),
);
const theme = ref<Theme>(resolveTheme(themePreference.value, darkQuery.matches));
const dateKey = ref("");
const todayKey = ref("");
const dateLabel = ref("—");
const weekday = ref("");
const dateYear = ref("");
const mood = ref<number | null>(null);
const bodyText = ref("");
const entryId = ref<string | null>(null);
const tasks = ref<TaskView[]>([]);
const taskInput = ref("");
const taskError = ref("");
const taskAdding = ref(false);
const planText = ref("");
const planItems = ref<PlanItem[]>([]);
type PlanDraft = { input: string; error: string; adding: boolean; failed: string[] };
const planDrafts = ref<Record<string, PlanDraft>>({});
const planDraft = computed(() => planDrafts.value[dateKey.value]);
let planRevision = 0;
const view = ref<"today" | "week" | "threads" | "settings">("today");
const collapsed = ref(localStorage.getItem(SIDEBAR_KEY) === "1");
const bodyEl = ref<HTMLElement | null>(null);
const taskInputEl = ref<HTMLInputElement | null>(null);
const planInputEl = ref<HTMLInputElement | null>(null);
const loadState = ref<LoadState>("loading");
const saveState = ref<SaveState>("idle");
const loadError = ref("");
const failedDate = ref("");
const saveError = ref("");
const closeError = ref("");
const themeError = ref("");
const stickyEnabled = ref(false);
const stickyBusy = ref(false);
const stickyError = ref("");
const autostartEnabled = ref(false);
const autostartBusy = ref(false);
const autostartError = ref("");
const closeAction = ref<CloseAction>("tray");
const closeActionBusy = ref(false);
const closeActionError = ref("");
const aiBaseUrl = ref("");
const aiModel = ref("");
const aiKeyInput = ref("");
const aiConfigured = ref(false);
const aiBusy = ref(false);
const aiError = ref("");
const aiKeyBusy = ref(false);
const aiModels = ref<string[]>([]);
const aiTesting = ref(false);
const aiTestResult = ref("");
const aiTestOk = ref<boolean | null>(null);
const aiFetchingModels = ref(false);
let aiConfigTimer: number | null = null;
let aiKeyTimer: number | null = null;
const candidates = ref<Candidate[]>([]);
const extracting = ref(false);
const extractError = ref("");
const dateBusy = ref(false);
const clockHour = ref(new Date().getHours());
const syncState = ref<SyncState | null>(null);
const syncError = ref("");
const syncPollError = ref("");
const syncMessage = ref("");
const syncBusy = ref<"" | "listen" | "pair" | "sync" | "copy">("");
const syncAddrInput = ref("");
const syncPairCodeInput = ref("");
const syncPreview = ref<SyncPreview | null>(null);
const syncPendingAddr = ref<string | undefined>(undefined);
const conflicts = ref<ConflictCopy[]>([]);
const expandedConflict = ref("");
const deviceName = ref("");
const deviceNameError = ref("");

let saveTimer: number | null = null;
let saveInFlight = false;
let pendingSave: EntrySnapshot | null = null;
let flushResolvers: Array<(ok: boolean) => void> = [];
let dirty = false;
let themeTouched = false;
let closeInFlight = false;
let unlistenClose: (() => void) | null = null;
let unlistenSticky: UnlistenFn | null = null;
let unlistenPlanUpdate: UnlistenFn | null = null;
let unlistenTrayExit: UnlistenFn | null = null;
let clockTimer: number | null = null;
let syncPollTimer: number | null = null;
let deviceNameTimer: number | null = null;
let syncPolling = false;
let lastCalendarDay = new Date().toDateString();
let tasksEpoch = 0;

const isToday = computed(
  () => !dateKey.value || dateKey.value === todayKey.value,
);
const dateMeta = computed(() =>
  [dateYear.value, weekday.value].filter(Boolean).join(" · "),
);
const canEditDay = computed(
  () => loadState.value === "ready" && !dateBusy.value,
);
const canGoNext = computed(
  () => !!dateKey.value && dateKey.value < todayKey.value,
);
const canNavigate = computed(
  () => loadState.value === "ready" && !dateBusy.value,
);
const showLateHint = computed(
  () => clockHour.value < 4 && isToday.value && !!dateKey.value,
);
const aiReady = computed(
  () =>
    aiConfigured.value &&
    !!aiBaseUrl.value.trim() &&
    !!aiModel.value.trim(),
);
const inCandidateMode = computed(() => candidates.value.length > 0);
const canExtract = computed(
  () =>
    canEditDay.value &&
    aiReady.value &&
    !!bodyText.value.trim() &&
    !inCandidateMode.value &&
    !extracting.value,
);

function formatDate(key: string): {
  label: string;
  weekday: string;
  year: string;
} {
  const [year, month, day] = key.split("-").map(Number);
  if (!year || !month || !day) return { label: "—", weekday: "", year: "" };
  const date = new Date(year, month - 1, day);
  return {
    label: `${month} 月 ${day} 日`,
    weekday: weekdays[date.getDay()] ?? "",
    year: String(year),
  };
}

function errorMessage(error: unknown): string {
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  if (
    error &&
    typeof error === "object" &&
    "message" in error &&
    typeof (error as { message: unknown }).message === "string"
  ) {
    return (error as { message: string }).message;
  }
  return String(error);
}

function applyTheme(next: Theme) {
  theme.value = next;
  document.documentElement.dataset.theme = next;
  void emitTauri("theme-changed", { theme: next }).catch(() => undefined);
}

async function persistTheme(next: ThemePreference): Promise<boolean> {
  try {
    await setSettings({ theme: next });
    localStorage.removeItem(THEME_KEY);
    themeError.value = "";
    return true;
  } catch (error) {
    themeError.value = errorMessage(error);
    return false;
  }
}

function setThemePreference(next: ThemePreference) {
  themeTouched = true;
  themePreference.value = next;
  applyTheme(resolveTheme(next, darkQuery.matches));
  void persistTheme(next);
}

function handleSystemThemeChange() {
  if (themePreference.value === "system") {
    applyTheme(darkQuery.matches ? "dark" : "light");
  }
}

async function loadThemeSettings() {
  try {
    const settings = await getSettings();
    if (themeTouched) {
      await persistTheme(themePreference.value);
      return;
    }

    const preference = resolveThemePreference(
      settings.theme,
      localStorage.getItem(THEME_KEY),
    );
    themePreference.value = preference;
    applyTheme(resolveTheme(preference, darkQuery.matches));
    localStorage.removeItem(THEME_KEY);

    if (settings.theme !== preference) {
      await persistTheme(preference);
    } else {
      themeError.value = "";
    }
  } catch (error) {
    themeError.value = errorMessage(error);
  }
}

function clearAiTest() {
  aiTestResult.value = "";
  aiTestOk.value = null;
}

async function loadAiSettings() {
  try {
    const settings = await getSettings();
    aiBaseUrl.value = settings.aiBaseUrl ?? "";
    aiModel.value = settings.aiModel ?? "";
    if (typeof settings.deviceName === "string") {
      deviceName.value = settings.deviceName;
    }
    aiConfigured.value = (await getAiKeyStatus()).configured;
    aiModels.value = [];
    clearAiTest();
    aiError.value = "";
  } catch (error) {
    aiError.value = errorMessage(error);
  }
}

function scheduleAiConfigSave() {
  if (aiConfigTimer !== null) window.clearTimeout(aiConfigTimer);
  aiConfigTimer = window.setTimeout(() => {
    aiConfigTimer = null;
    void saveAiConfig();
  }, 600);
}

async function saveAiConfig() {
  if (aiConfigTimer !== null) {
    window.clearTimeout(aiConfigTimer);
    aiConfigTimer = null;
  }
  if (aiBusy.value) {
    scheduleAiConfigSave();
    return;
  }
  aiBusy.value = true;
  aiError.value = "";
  try {
    await setSettings({
      theme: themePreference.value,
      aiBaseUrl: aiBaseUrl.value,
      aiModel: aiModel.value,
    });
    clearAiTest();
  } catch (error) {
    aiError.value = errorMessage(error);
  } finally {
    aiBusy.value = false;
  }
}

function scheduleAiKeySave() {
  if (aiKeyTimer !== null) window.clearTimeout(aiKeyTimer);
  aiKeyTimer = window.setTimeout(() => {
    aiKeyTimer = null;
    void saveAiKey();
  }, 800);
}

async function saveAiKey() {
  if (aiKeyTimer !== null) {
    window.clearTimeout(aiKeyTimer);
    aiKeyTimer = null;
  }
  const value = aiKeyInput.value.trim();
  if (!value) return;
  if (aiKeyBusy.value) {
    scheduleAiKeySave();
    return;
  }
  aiKeyBusy.value = true;
  aiError.value = "";
  try {
    await setAiKey(value);
    aiConfigured.value = true;
    clearAiTest();
  } catch (error) {
    aiError.value = errorMessage(error);
  } finally {
    aiKeyBusy.value = false;
  }
}

async function flushAiEdits() {
  await saveAiConfig();
  await saveAiKey();
}

async function runAiTest() {
  if (aiTesting.value) return;
  await flushAiEdits();
  aiTesting.value = true;
  clearAiTest();
  aiError.value = "";
  try {
    await testAiConnection();
    aiTestOk.value = true;
    aiTestResult.value = "连接正常";
  } catch (error) {
    aiTestOk.value = false;
    aiTestResult.value = errorMessage(error);
  } finally {
    aiTesting.value = false;
  }
}

async function fetchAiModels() {
  if (aiFetchingModels.value) return;
  await flushAiEdits();
  aiFetchingModels.value = true;
  aiError.value = "";
  try {
    const models = await listAiModels();
    aiModels.value = models;
    if (models.length === 0) aiError.value = "未获取到模型列表";
  } catch (error) {
    aiError.value = errorMessage(error);
  } finally {
    aiFetchingModels.value = false;
  }
}

function escapeHtml(text: string): string {
  return text
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;");
}

// 候选期正文只读：用 <mark> 高亮候选片段，不改变 innerText，保存仍读 bodyText。
function renderCandidates() {
  const el = bodyEl.value;
  if (!el) return;
  if (candidates.value.length === 0) {
    el.innerText = bodyText.value;
    return;
  }
  const sorted = [...candidates.value].sort((a, b) => a.start - b.start);
  let html = "";
  let cursor = 0;
  for (const item of sorted) {
    if (item.start < cursor) continue;
    html += escapeHtml(bodyText.value.slice(cursor, item.start));
    html += `<mark>${escapeHtml(bodyText.value.slice(item.start, item.end))}</mark>`;
    cursor = item.end;
  }
  html += escapeHtml(bodyText.value.slice(cursor));
  el.innerHTML = html;
}

async function runExtract() {
  if (!canExtract.value) return;
  extracting.value = true;
  extractError.value = "";
  try {
    const found = await extractTasks(dateKey.value);
    if (found.length === 0) {
      extractError.value = "未能提取";
    } else {
      candidates.value = found;
      renderCandidates();
    }
  } catch (error) {
    extractError.value =
      (error as { code?: string }).code === "AI_UNAVAILABLE"
        ? "暂时无法自动提取，可手动填写"
        : errorMessage(error);
  } finally {
    extracting.value = false;
  }
}

async function acceptCandidate(item: Candidate) {
  if (!entryId.value) return;
  try {
    await acceptTask(entryId.value, item.start, item.end);
    const entry = await getEntry(dateKey.value);
    tasks.value = entry?.tasks ?? [];
    candidates.value = candidates.value.filter((x) => x !== item);
    renderCandidates();
  } catch (error) {
    extractError.value = errorMessage(error);
  }
}

function ignoreCandidate(item: Candidate) {
  candidates.value = candidates.value.filter((x) => x !== item);
  renderCandidates();
}

function cancelExtract() {
  candidates.value = [];
  extractError.value = "";
  renderCandidates();
}

// 切回原日时，若读取期间有写入完成，旧快照可能漏掉刚加的计划。
async function readPlan(date: string) {
  let revision: number;
  let items: PlanItem[];
  do {
    revision = planRevision;
    items = await getPlan(date);
  } while (revision !== planRevision);
  return items;
}


function formatSyncTime(raw: string): string {
  const date = new Date(raw);
  if (Number.isNaN(date.getTime())) return raw;
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

function formatSyncBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

function scheduleDeviceNameSave() {
  if (deviceNameTimer !== null) window.clearTimeout(deviceNameTimer);
  deviceNameTimer = window.setTimeout(() => {
    deviceNameTimer = null;
    void saveDeviceName();
  }, 600);
}

async function saveDeviceName() {
  if (deviceNameTimer !== null) {
    window.clearTimeout(deviceNameTimer);
    deviceNameTimer = null;
  }
  const value = deviceName.value.trim();
  if (value.length < 1 || value.length > 40) {
    deviceNameError.value = "设备名需为 1..=40 个字符";
    return;
  }
  deviceNameError.value = "";
  try {
    await setSettings({ theme: themePreference.value, deviceName: value });
    await refreshSyncState();
  } catch (error) {
    deviceNameError.value = errorMessage(error);
  }
}

async function refreshSyncState() {
  if (syncPolling) return;
  syncPolling = true;
  try {
    const next = await getSyncState();
    syncState.value = next;
    if (!syncAddrInput.value && next.peer?.lastAddr) {
      syncAddrInput.value = next.peer.lastAddr;
    }
    syncPollError.value = "";
    if (next.unresolvedConflicts > 0) {
      conflicts.value = await listConflictCopies();
    } else {
      conflicts.value = [];
      expandedConflict.value = "";
    }
  } catch (error) {
    syncPollError.value = errorMessage(error);
  } finally {
    syncPolling = false;
  }
}

async function enterSyncCard() {
  syncError.value = "";
  syncMessage.value = "";
  syncPreview.value = null;
  try {
    const settings = await getSettings();
    if (typeof settings.deviceName === "string") {
      deviceName.value = settings.deviceName;
    }
  } catch {
    // 读取失败时沿用已有设备名；其他错误由对应区域提示。
  }
  await refreshSyncState();
  if (syncPollTimer === null) {
    syncPollTimer = window.setInterval(() => {
      void refreshSyncState();
    }, 1000);
  }
}

async function leaveSyncCard() {
  if (syncPollTimer !== null) {
    window.clearInterval(syncPollTimer);
    syncPollTimer = null;
  }
  if (syncState.value?.listening) {
    try {
      await stopSyncListen();
    } catch {
      // 离开设置页时关闭监听失败不阻塞页面切换。
    }
  }
  syncState.value = null;
  syncPreview.value = null;
  syncPendingAddr.value = undefined;
  syncAddrInput.value = "";
  syncPairCodeInput.value = "";
  expandedConflict.value = "";
  syncError.value = "";
  syncPollError.value = "";
  syncMessage.value = "";
}

async function refreshEntryAfterSync() {
  if (!dateKey.value) return;
  await loadDate(dateKey.value);
}

async function startListening() {
  syncError.value = "";
  syncMessage.value = "";
  syncBusy.value = "listen";
  try {
    const started = await startSyncListen();
    syncMessage.value = started.addresses.length
      ? `正在监听：${started.addresses.join("、")}`
      : `正在监听端口 ${started.port}`;
    await refreshSyncState();
  } catch (error) {
    syncError.value = errorMessage(error);
  } finally {
    syncBusy.value = "";
  }
}

async function stopListening() {
  syncError.value = "";
  syncBusy.value = "listen";
  try {
    await stopSyncListen();
    syncMessage.value = "已停止查找";
    await refreshSyncState();
  } catch (error) {
    syncError.value = errorMessage(error);
  } finally {
    syncBusy.value = "";
  }
}

async function copyAddress(addr: string) {
  try {
    await navigator.clipboard.writeText(addr);
    syncMessage.value = `已复制 ${addr}`;
  } catch {
    syncMessage.value = addr;
  }
}

async function startPairing(addr: string) {
  const target = addr.trim();
  if (!target) {
    syncError.value = "请输入对方地址（IP:端口）";
    return;
  }
  syncError.value = "";
  syncMessage.value = "";
  syncPreview.value = null;
  syncBusy.value = "pair";
  try {
    await requestPair(target);
    syncMessage.value = "已生成配对码，请在对方设备上输入";
    await refreshSyncState();
  } catch (error) {
    syncError.value = errorMessage(error);
  } finally {
    syncBusy.value = "";
  }
}

async function cancelPairing() {
  syncError.value = "";
  syncBusy.value = "pair";
  try {
    await cancelPair();
    syncMessage.value = "";
    await refreshSyncState();
  } catch (error) {
    syncError.value = errorMessage(error);
  } finally {
    syncBusy.value = "";
  }
}

async function confirmPendingPair() {
  const code = syncPairCodeInput.value.trim();
  if (!/^\d{6}$/.test(code)) {
    syncError.value = "配对码为 6 位数字";
    return;
  }
  syncError.value = "";
  syncBusy.value = "pair";
  try {
    await submitPairCode(code);
    syncPairCodeInput.value = "";
    syncMessage.value = "已确认，等待对方验证…";
    await refreshSyncState();
  } catch (error) {
    syncError.value = errorMessage(error);
  } finally {
    syncBusy.value = "";
  }
}

async function rejectPendingPair() {
  syncError.value = "";
  syncBusy.value = "pair";
  try {
    await rejectPair();
    syncPairCodeInput.value = "";
    await refreshSyncState();
  } catch (error) {
    syncError.value = errorMessage(error);
  } finally {
    syncBusy.value = "";
  }
}

function handleManualConnect() {
  const addr = syncAddrInput.value.trim();
  if (!addr) {
    syncError.value = "请输入对方地址（IP:端口）";
    return;
  }
  if (syncState.value?.peer) {
    void syncNow(addr);
  } else {
    void startPairing(addr);
  }
}

function togglePairingForDevice(device: SyncDiscovered) {
  syncAddrInput.value = device.addr;
  if (device.paired) {
    void syncNow(device.addr);
  } else {
    void startPairing(device.addr);
  }
}

async function performSync(addr: string | undefined, confirmed: boolean) {
  const report = await runSync(addr, confirmed);
  syncPreview.value = null;
  syncPendingAddr.value = undefined;
  syncMessage.value = `已合并 ${report.applied} 条，冲突 ${report.conflicts} 条`;
  await refreshSyncState();
  await refreshEntryAfterSync();
}

async function syncNow(addr?: string) {
  if (syncBusy.value) return;
  syncError.value = "";
  syncMessage.value = "";
  syncPreview.value = null;
  syncBusy.value = "sync";
  try {
    const plan = await previewSyncPlan(addr);
    if (plan.needsConfirm) {
      syncPreview.value = plan;
      syncPendingAddr.value = addr;
      return;
    }
    await performSync(addr, false);
  } catch (error) {
    syncError.value = errorMessage(error);
  } finally {
    syncBusy.value = "";
  }
}

async function confirmLargeSync() {
  if (syncBusy.value) return;
  const addr = syncPendingAddr.value;
  syncError.value = "";
  syncMessage.value = "";
  syncBusy.value = "sync";
  try {
    await performSync(addr, true);
  } catch (error) {
    syncError.value = errorMessage(error);
  } finally {
    syncBusy.value = "";
  }
}

function cancelPreview() {
  syncPreview.value = null;
  syncPendingAddr.value = undefined;
}

async function resolveCopy(id: string, action: "apply" | "dismiss") {
  syncError.value = "";
  syncBusy.value = "copy";
  try {
    await resolveConflictCopy(id, action);
    syncMessage.value = action === "apply" ? "已切回该版本" : "已忽略该冲突副本";
    await refreshSyncState();
    if (action === "apply") await refreshEntryAfterSync();
  } catch (error) {
    syncError.value = errorMessage(error);
  } finally {
    syncBusy.value = "";
  }
}

function toggleConflict(id: string) {
  expandedConflict.value = expandedConflict.value === id ? "" : id;
}

async function loadDate(date: string) {
  loadError.value = "";
  candidates.value = [];
  extractError.value = "";
  try {
    const entry = await getEntry(date);
    const items = await readPlan(date);
    const previous = planDraft.value;
    if (previous && !previous.input && !previous.adding && !previous.failed.length) {
      delete planDrafts.value[dateKey.value];
    }
    planDrafts.value[date] ??= { input: "", error: "", adding: false, failed: [] };
    planItems.value = items;
    dateKey.value = date;
    const formatted = formatDate(date);
    dateLabel.value = formatted.label;
    weekday.value = formatted.weekday;
    dateYear.value = formatted.year;
    bodyText.value = entry?.body ?? "";
    planText.value = entry?.plan ?? "";
    mood.value = entry?.mood ? entry.mood - 1 : null;
    entryId.value = entry?.id ?? null;
    tasks.value = entry?.tasks ?? [];
    taskInput.value = "";
    taskError.value = "";
    tasksEpoch += 1;
    if (bodyEl.value) bodyEl.value.innerText = bodyText.value;

    loadState.value = "ready";
    saveState.value = "saved";
    saveError.value = "";
  } catch (error) {
    if (!dateKey.value) loadState.value = "error";
    failedDate.value = date;
    loadError.value = errorMessage(error);
  }
}

async function bootstrapDate() {
  loadState.value = "loading";
  loadError.value = "";
  try {
    // 逻辑日由 Rust 算，前端不重复实现 04:00 边界。
    const logical = await getLogicalDate();
    todayKey.value = logical.date;
    await loadDate(logical.date);
  } catch (error) {
    loadState.value = "error";
    failedDate.value = "";
    loadError.value = errorMessage(error);
  }
}

function retryRead() {
  if (!dateKey.value) void bootstrapDate();
  else if (failedDate.value) void switchDate(failedDate.value);
  else void switchDate();
}

async function refreshTodayKey() {
  try {
    const logical = await getLogicalDate();
    todayKey.value = logical.date;
  } catch {
    // 拿不到新逻辑日时保留旧值；日期跳转仍可用，保存目标不变。
  }
}

function tickClock() {
  const now = new Date();
  const hour = now.getHours();
  const wasLate = clockHour.value < 4;
  const day = now.toDateString();
  const dayChanged = day !== lastCalendarDay;

  clockHour.value = hour;
  lastCalendarDay = day;

  if ((wasLate && hour >= 4) || dayChanged) {
    void refreshTodayKey();
  }
}

function currentSnapshot(): EntrySnapshot {
  return {
    date: dateKey.value,
    body: bodyText.value,
    mood: mood.value === null ? null : mood.value + 1,
    plan: planText.value,
  };
}

async function runSave() {
  if (loadState.value !== "ready" || !dateKey.value || saveInFlight) return;

  saveInFlight = true;
  saveError.value = "";
  let ok = true;
  while (pendingSave) {
    const snapshot = pendingSave;
    pendingSave = null;
    saveState.value = "saving";
    const epoch = tasksEpoch;
    try {
      const saved = await saveEntry(snapshot);
      saveState.value = "saved";
      if (epoch === tasksEpoch && snapshot.date === dateKey.value) {
        entryId.value = saved.id;
        tasks.value = saved.tasks;
      }
    } catch (error) {
      saveState.value = "error";
      saveError.value = errorMessage(error);
      ok = false;
      break;
    }
  }
  saveInFlight = false;
  if (ok && pendingSave === null && saveTimer === null) dirty = false;

  const resolvers = flushResolvers;
  flushResolvers = [];
  resolvers.forEach((resolve) => resolve(ok));
}

function scheduleSave() {
  if (loadState.value !== "ready" || dateBusy.value) return;
  dirty = true;
  pendingSave = currentSnapshot();
  saveState.value = "pending";
  if (saveTimer !== null) window.clearTimeout(saveTimer);
  saveTimer = window.setTimeout(() => {
    saveTimer = null;
    void runSave();
  }, 800);
}

function flushSave(): Promise<boolean> {
  if (loadState.value !== "ready" || !dateKey.value) {
    return Promise.resolve(true);
  }
  if (saveTimer !== null) {
    window.clearTimeout(saveTimer);
    saveTimer = null;
  }
  if (!dirty && !saveInFlight && !pendingSave) return Promise.resolve(true);
  if (dirty) pendingSave = currentSnapshot();

  const result = new Promise<boolean>((resolve) => {
    flushResolvers.push(resolve);
  });
  void runSave();
  return result;
}

async function switchDate(next?: string) {
  if (!canNavigate.value || next === dateKey.value) return;
  dateBusy.value = true;
  try {
    if (!next) {
      const logical = await getLogicalDate();
      next = logical.date;
      todayKey.value = next;
    }
    if (next === dateKey.value) loadError.value = "";
    else if (await flushSave()) await loadDate(next);
  } catch (error) {
    failedDate.value = "";
    loadError.value = errorMessage(error);
  } finally {
    dateBusy.value = false;
  }
}

function goPrevious() {
  if (!canNavigate.value || !dateKey.value) return;
  void switchDate(shiftDate(dateKey.value, -1));
}

function goNext() {
  if (!canNavigate.value || !canGoNext.value) return;
  void switchDate(shiftDate(dateKey.value, 1));
}

function onDateSelected(value: string) {
  if (!value) return;
  if (todayKey.value && value > todayKey.value) return;
  void switchDate(value);
}

function onBodyInput(event: Event) {
  if (!canEditDay.value) return;
  bodyText.value = (event.target as HTMLElement).innerText;
  scheduleSave();
}

function toggleSidebar() {
  collapsed.value = !collapsed.value;
  localStorage.setItem(SIDEBAR_KEY, collapsed.value ? "1" : "0");
}

function goToday() {
  // 从其他页面返回时仍在原来的补写日；再次点今天才跳转。
  if (view.value === "today") void switchDate();
  else view.value = "today";
}

function openWeekDate(date?: string) {
  view.value = "today";
  if (date) onDateSelected(date);
  else void switchDate();
}

async function openPage(target: "week" | "threads" | "settings") {
  if (dateBusy.value) return;
  if (view.value === "today") {
    dateBusy.value = true;
    const saved = await flushSave();
    dateBusy.value = false;
    if (!saved) return;
  }
  view.value = target;
}

function focusEntry() {
  if (loadState.value !== "ready" || dateBusy.value || inCandidateMode.value) return;
  const el = bodyEl.value;
  if (!el) return;
  el.focus();
  const range = document.createRange();
  range.selectNodeContents(el);
  range.collapse(false);
  const selection = window.getSelection();
  selection?.removeAllRanges();
  selection?.addRange(range);
}

function focusPlanInput() {
  if (!canEditDay.value) return;
  planInputEl.value?.focus();
}

async function ensureEntryId(): Promise<string> {
  if (entryId.value) return entryId.value;
  const saved = await flushSave();
  if (!saved) {
    throw new Error(saveError.value || "当前记录保存失败");
  }
  if (entryId.value) return entryId.value;
  const entry = await saveEntry(currentSnapshot());
  if (entry.date === dateKey.value) {
    entryId.value = entry.id;
    tasks.value = entry.tasks;
  }
  return entry.id;
}

async function addManualTask(text: string) {
  const trimmed = text.trim();
  if (!trimmed) return;
  if (!canEditDay.value || taskAdding.value) return;
  const date = dateKey.value;
  taskAdding.value = true;
  taskError.value = "";
  tasksEpoch += 1;
  try {
    const id = await ensureEntryId();
    const task = await createManualTask(id, trimmed);
    if (
      date === dateKey.value &&
      !tasks.value.some((entry) => entry.id === task.id)
    ) {
      tasks.value = [...tasks.value, task];
    }
    taskInput.value = "";
  } catch (error) {
    taskError.value = `任务保存失败：${errorMessage(error)}`;
  } finally {
    taskAdding.value = false;
    taskInputEl.value?.focus();
  }
}

function submitTaskItem() {
  const text = taskInput.value.trim();
  if (!text) {
    taskInputEl.value?.focus();
    return;
  }
  void addManualTask(text);
}

function onTaskKeydown(event: KeyboardEvent) {
  if (event.isComposing) return;
  if (event.key !== "Enter") return;
  event.preventDefault();
  submitTaskItem();
}

async function removeTaskItem(task: TaskView) {
  if (!canEditDay.value) return;
  taskError.value = "";
  tasksEpoch += 1;
  try {
    await deleteTask(task.id);
    tasks.value = tasks.value.filter((entry) => entry.id !== task.id);
  } catch (error) {
    taskError.value = `任务删除失败：${errorMessage(error)}`;
  }
}

async function submitPlanItem(retryIndex?: number) {
  const draft = planDraft.value;
  if (!canEditDay.value || draft.adding) return;
  const date = dateKey.value;
  const input = retryIndex === undefined ? draft.input : draft.failed[retryIndex];
  planInputEl.value?.focus();
  if (!input.trim()) return;
  draft.adding = true;
  draft.error = "";
  try {
    const item = await addPlanItem(date, input.trim());
    planRevision++;
    if (date === dateKey.value && !planItems.value.some((entry) => entry.id === item.id)) {
      planItems.value.push(item);
    }
    notifyPlanUpdated(date);
    if (retryIndex !== undefined) draft.failed.splice(retryIndex, 1);
    else if (draft.input === input) draft.input = "";
  } catch (error) {
    if (retryIndex === undefined && draft.input !== input) draft.failed.push(input);
    draft.error = `计划保存失败：${errorMessage(error)}`;
  } finally {
    draft.adding = false;
  }
}

function onPlanKeydown(event: KeyboardEvent) {
  if (event.isComposing) return;
  if (event.key !== "Enter") return;
  event.preventDefault();
  void submitPlanItem();
}

async function togglePlanItem(item: PlanItem) {
  if (dateBusy.value) return;
  planDraft.value.error = "";
  try {
    const updated = await setPlanItemDone(item.id, !item.done);
    planRevision++;
    if (item.date === dateKey.value) {
      planItems.value = planItems.value.map((entry) =>
        entry.id === updated.id ? updated : entry,
      );
    }
    notifyPlanUpdated(item.date);
  } catch (error) {
    if (item.date === dateKey.value) {
      planDraft.value.error = `计划保存失败：${errorMessage(error)}`;
    }
  }
}

async function removePlanItem(item: PlanItem) {
  if (dateBusy.value) return;
  planDraft.value.error = "";
  try {
    await deletePlanItem(item.id);
    planRevision++;
    if (item.date === dateKey.value) {
      planItems.value = planItems.value.filter((entry) => entry.id !== item.id);
    }
    notifyPlanUpdated(item.date);
  } catch (error) {
    if (item.date === dateKey.value) {
      planDraft.value.error = `计划保存失败：${errorMessage(error)}`;
    }
  }
}

function notifyPlanUpdated(date: string) {
  if (!date) return;
  void emitTauri("plan-updated", { date, source: "main" }).catch(
    () => undefined,
  );
}

async function reloadPlanFromSticky(date: string) {
  if (
    date !== dateKey.value ||
    loadState.value !== "ready" ||
    dateBusy.value
  ) {
    return;
  }
  try {
    const items = await readPlan(date);
    if (date === dateKey.value) planItems.value = items;
  } catch (error) {
    if (date === dateKey.value) {
      planDraft.value.error = `计划读取失败：${errorMessage(error)}`;
    }
  }
}

async function setupStickySync() {
  try {
    const state = await getStickyNote();
    stickyEnabled.value = state.enabled;
  } catch (error) {
    stickyError.value = `任务便签读取失败：${errorMessage(error)}`;
  }

  try {
    unlistenSticky = await listen<{ enabled: boolean }>(
      "sticky-changed",
      (event) => {
        stickyEnabled.value = event.payload.enabled;
        stickyError.value = "";
      },
    );
    unlistenPlanUpdate = await listen<{ date: string; source: string }>(
      "plan-updated",
      (event) => {
        if (event.payload.source === "main") return;
        void reloadPlanFromSticky(event.payload.date);
      },
    );
  } catch (error) {
    stickyError.value = `任务便签监听失败：${errorMessage(error)}`;
  }
}

async function toggleStickyNote() {
  if (stickyBusy.value) return;
  const next = !stickyEnabled.value;
  stickyBusy.value = true;
  stickyError.value = "";
  try {
    const state = await setStickyNote(next);
    stickyEnabled.value = state.enabled;
  } catch (error) {
    stickyError.value = `任务便签保存失败：${errorMessage(error)}`;
  } finally {
    stickyBusy.value = false;
  }
}

async function loadAutostart() {
  try {
    autostartEnabled.value = await getAutostartEnabled();
    autostartError.value = "";
  } catch (error) {
    autostartError.value = `开机自启动读取失败：${errorMessage(error)}`;
  }
}

async function toggleAutostart() {
  if (autostartBusy.value) return;
  const next = !autostartEnabled.value;
  autostartBusy.value = true;
  autostartError.value = "";
  try {
    autostartEnabled.value = await setAutostartEnabled(next);
  } catch (error) {
    autostartError.value = `开机自启动保存失败：${errorMessage(error)}`;
  } finally {
    autostartBusy.value = false;
  }
}

async function loadCloseAction() {
  try {
    closeAction.value = await getCloseAction();
    closeActionError.value = "";
  } catch (error) {
    closeActionError.value = `关闭行为读取失败：${errorMessage(error)}`;
  }
}

async function changeCloseAction(next: CloseAction) {
  if (closeActionBusy.value || closeAction.value === next) return;
  closeActionBusy.value = true;
  closeActionError.value = "";
  try {
    closeAction.value = await setCloseAction(next);
  } catch (error) {
    closeActionError.value = `关闭行为保存失败：${errorMessage(error)}`;
  } finally {
    closeActionBusy.value = false;
  }
}

async function setupTrayExit() {
  try {
    unlistenTrayExit = await listen("tray-exit-requested", async () => {
      const saved = await flushSave();
      if (!saved) {
        try {
          await openMainWindow();
        } catch {
          // 主窗口已显示失败时保留 saveError，下一次操作仍可重试。
        }
        return;
      }
      try {
        await quitApp();
      } catch (error) {
        closeError.value = `退出失败：${errorMessage(error)}`;
      }
    });
  } catch (error) {
    closeError.value = `托盘退出监听失败：${errorMessage(error)}`;
  }
}

function saveNow() {
  dirty = true;
  void flushSave();
}

function pickMood(index: number) {
  mood.value = mood.value === index ? null : index;
  saveNow();
}

function beforeUnload() {
  void flushSave();
}

async function setupCloseGuard() {
  try {
    const appWindow = getCurrentWindow();
    unlistenClose = await appWindow.onCloseRequested(async (event) => {
      event.preventDefault();
      if (closeInFlight) return;

      closeInFlight = true;
      closeError.value = "";
      const saved = await flushSave();
      if (!saved) {
        closeInFlight = false;
        return;
      }
      try {
        if (closeAction.value === "exit") {
          await quitApp();
        } else {
          await hideMainWindow();
          closeInFlight = false;
        }
      } catch (error) {
        closeInFlight = false;
        closeError.value = errorMessage(error);
      }
    });
  } catch (error) {
    console.error("关闭保存监听注册失败", error);
  }
}

onMounted(() => {
  document.documentElement.dataset.theme = theme.value;
  darkQuery.addEventListener("change", handleSystemThemeChange);
  window.addEventListener("beforeunload", beforeUnload);
  void loadThemeSettings();
  void loadAiSettings();
  void setupStickySync();
  void loadAutostart();
  void loadCloseAction();
  void setupTrayExit();
  void bootstrapDate();
  void setupCloseGuard();
  lastCalendarDay = new Date().toDateString();
  clockTimer = window.setInterval(tickClock, 30_000);
});

onBeforeUnmount(() => {
  darkQuery.removeEventListener("change", handleSystemThemeChange);
  window.removeEventListener("beforeunload", beforeUnload);
  unlistenClose?.();
  unlistenSticky?.();
  unlistenPlanUpdate?.();
  unlistenTrayExit?.();
  if (saveTimer !== null) window.clearTimeout(saveTimer);
  if (clockTimer !== null) window.clearInterval(clockTimer);
  if (aiConfigTimer !== null) window.clearTimeout(aiConfigTimer);
  if (aiKeyTimer !== null) window.clearTimeout(aiKeyTimer);
  if (syncPollTimer !== null) window.clearInterval(syncPollTimer);
  if (deviceNameTimer !== null) window.clearTimeout(deviceNameTimer);
  if (syncState.value?.listening) {
    void stopSyncListen().catch(() => undefined);
  }
});

watch(view, (next, prev) => {
  if (next === "settings" && prev !== "settings") {
    void enterSyncCard();
  } else if (prev === "settings" && next !== "settings") {
    void leaveSyncCard();
  }
});
</script>

<template>
  <div class="app">
    <div class="shell" :class="{ collapsed }">
      <aside class="sidebar">
        <div class="side-head">
          <div class="side-brand" aria-label="TideLog">
            <svg class="brand-mark" viewBox="0 0 24 24" aria-hidden="true">
              <rect x="2" y="2" width="20" height="20" rx="6" fill="currentColor" />
              <path d="M6 14.5c2-2 4-2 6 0s4 2 6 0M6 10c2-2 4-2 6 0s4 2 6 0" />
            </svg>
            <span class="brand-name">TideLog</span>
          </div>
          <button
            class="icon-button"
            type="button"
            :aria-label="collapsed ? '展开侧栏' : '折叠侧栏'"
            :title="collapsed ? '展开侧栏' : '折叠侧栏'"
            @click="toggleSidebar"
          >
            <svg v-if="collapsed" viewBox="0 0 24 24" aria-hidden="true">
              <path d="M9 6l6 6-6 6" />
            </svg>
            <svg v-else viewBox="0 0 24 24" aria-hidden="true">
              <path d="M15 6l-6 6 6 6" />
            </svg>
          </button>
        </div>
        <nav class="nav" aria-label="主导航">
          <span class="nav-label">记录</span>
          <button
            class="nav-item"
            type="button"
            title="今天"
            :aria-current="view === 'today' ? 'page' : undefined"
            :disabled="dateBusy"
            @click="goToday"
          >
            <svg viewBox="0 0 24 24">
              <circle cx="12" cy="12" r="4" />
              <path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" />
            </svg>
            <span class="nav-text">今天</span>
          </button>
          <button
            class="nav-item"
            type="button"
            title="本周"
            :aria-current="view === 'week' ? 'page' : undefined"
            :disabled="dateBusy"
            @click="openPage('week')"
          >
            <svg viewBox="0 0 24 24">
              <rect x="3" y="5" width="18" height="16" rx="2" />
              <path d="M8 3v4M16 3v4M3 10h18" />
            </svg>
            <span class="nav-text">本周</span>
          </button>
          <button
            class="nav-item"
            type="button"
            title="主题"
            :aria-current="view === 'threads' ? 'page' : undefined"
            :disabled="dateBusy"
            @click="openPage('threads')"
          >
            <svg viewBox="0 0 24 24">
              <path d="M10 13a5 5 0 0 0 7.5.5l2-2a5 5 0 0 0-7-7l-1.2 1.2" />
              <path d="M14 11a5 5 0 0 0-7.5-.5l-2 2a5 5 0 0 0 7 7l1.2-1.2" />
            </svg>
            <span class="nav-text">主题</span>
          </button>
          <button
            class="nav-item"
            type="button"
            title="设置"
            :aria-current="view === 'settings' ? 'page' : undefined"
            :disabled="dateBusy"
            @click="openPage('settings')"
          >
            <svg viewBox="0 0 24 24">
              <circle cx="12" cy="12" r="3" />
              <path d="M19.4 15a1.7 1.7 0 0 0 .3 1.9l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.9-.3 1.7 1.7 0 0 0-1 1.6V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.6 1.7 1.7 0 0 0-1.9.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.9 1.7 1.7 0 0 0-1.6-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.6-1.1 1.7 1.7 0 0 0-.3-1.9l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.9.3H9a1.7 1.7 0 0 0 1-1.6V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.6 1.7 1.7 0 0 0 1.9-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.9V9a1.7 1.7 0 0 0 1.6 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z" />
            </svg>
            <span class="nav-text">设置</span>
          </button>
        </nav>
      </aside>

      <main class="content">
        <div v-show="view === 'today'" class="page">
          <div class="day-row">
            <div class="day">
              <button
                class="icon-button"
                type="button"
                aria-label="前一天"
                title="前一天"
                :disabled="!canNavigate"
                @click="goPrevious"
              >
                <svg viewBox="0 0 24 24" aria-hidden="true">
                  <path d="M15 6l-6 6 6 6" />
                </svg>
              </button>
              <div class="day-heading">
                <h1>{{ dateLabel }}</h1>
                <span class="wd">{{ dateMeta }}</span>
              </div>
              <button
                class="icon-button"
                type="button"
                aria-label="后一天"
                title="后一天"
                :disabled="!canNavigate || !canGoNext"
                @click="goNext"
              >
                <svg viewBox="0 0 24 24" aria-hidden="true">
                  <path d="M9 6l6 6-6 6" />
                </svg>
              </button>
              <DatePicker
                :value="dateKey"
                :max="todayKey"
                :disabled="!dateKey || dateBusy"
                @select="onDateSelected"
              />
              <button
                v-if="!isToday && !!dateKey"
                class="icon-button"
                type="button"
                aria-label="回到今天"
                title="回到今天"
                :disabled="dateBusy"
                @click="switchDate()"
              >
                <svg viewBox="0 0 24 24" aria-hidden="true">
                  <path d="M9 14l-4-4 4-4" />
                  <path d="M5 10h9a5 5 0 0 1 0 10h-3" />
                </svg>
              </button>
            </div>
            <div
              class="mood day-mood"
              role="radiogroup"
              aria-label="今天的心情"
            >
              <button
                v-for="(item, index) in moods"
                :key="item"
                type="button"
                role="radio"
                :aria-checked="mood === index"
                :aria-label="item"
                :title="item"
                :disabled="loadState !== 'ready' || dateBusy"
                @click="pickMood(index)"
              >
                <MoodFace :level="index" />
              </button>
            </div>
          </div>

          <p v-if="showLateHint" class="late-hint" role="status">
            凌晨记录会写入 {{ dateLabel }}（04:00 前算前一天）。
          </p>

          <p v-if="loadError" class="load-error" role="alert">
            读取{{ failedDate || "今天" }}失败：{{ loadError }}
            <button type="button" class="retry" :disabled="dateBusy" @click="retryRead">重试读取</button>
          </p>

          <p v-if="closeError" class="load-error">
            关闭窗口失败：{{ closeError }}
          </p>

          <section class="card entry">
            <div class="card-head entry-head" @click="focusEntry">
              <span v-if="isToday" class="label">今天</span>
              <span v-else-if="dateKey" class="backfill-badge">补写</span>
            </div>
            <div class="entry-field">
              <div
                ref="bodyEl"
                class="body"
                :contenteditable="loadState === 'ready' && !dateBusy && !inCandidateMode"
                spellcheck="false"
                role="textbox"
                aria-multiline="true"
                aria-label="记录正文"
                @input="onBodyInput"
                @blur="flushSave"
              ></div>
            </div>
            <p v-if="saveState === 'error'" class="save-error" role="status">
              保存失败：{{ saveError }}。继续编辑会再次尝试保存。
            </p>
            <div class="entry-divider" role="separator"></div>
            <div v-if="inCandidateMode" class="candidate-panel">
              <div class="candidate-head">
                <span class="label">提取候选</span>
                <button type="button" class="link-button" @click="cancelExtract">取消提取</button>
              </div>
              <div
                v-for="item in candidates"
                :key="`${item.start}-${item.end}`"
                class="candidate-item"
              >
                <span class="candidate-text">{{ item.text }}</span>
                <button type="button" class="candidate-accept" @click="acceptCandidate(item)">收下</button>
                <button type="button" class="candidate-ignore" @click="ignoreCandidate(item)">忽略</button>
              </div>
            </div>
            <div class="task-list" role="list">
              <div
                v-for="task in tasks"
                :key="task.id"
                class="task-item"
                :class="{ stale: task.stale }"
                role="listitem"
              >
                <span class="task-text">{{ task.text }}</span>
                <span v-if="task.stale" class="task-stale">原文已修改</span>
                <button
                  class="task-del"
                  type="button"
                  aria-label="删除任务条目"
                  :disabled="!canEditDay"
                  @click="removeTaskItem(task)"
                >
                  <svg viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M6 6l12 12M18 6L6 18" />
                  </svg>
                </button>
              </div>
            </div>
            <div
              class="task-add"
              :class="{ 'with-items': tasks.length > 0 }"
            >
              <button
                class="task-add-icon"
                type="button"
                aria-label="添加任务条目"
                :disabled="!canEditDay || taskAdding"
                @click="submitTaskItem"
              >
                <svg viewBox="0 0 24 24" aria-hidden="true">
                  <path d="M12 5v14M5 12h14" />
                </svg>
              </button>
              <input
                ref="taskInputEl"
                v-model="taskInput"
                class="task-input"
                type="text"
                placeholder="记录做过的事"
                aria-label="记录做过的事"
                :disabled="!canEditDay"
                @keydown="onTaskKeydown"
              />
              <button
                class="extract-btn"
                type="button"
                :disabled="!canExtract"
                :title="aiReady ? '从正文提取做过的的事' : '配置 AI 后可用'"
                @click="runExtract"
              >
                {{ extracting ? "提取中…" : "提取任务" }}
              </button>
            </div>
            <p v-if="taskError" class="task-error" role="status">
              {{ taskError }}
            </p>
            <p v-if="extractError" class="task-error" role="status">
              {{ extractError }}
            </p>
          </section>

          <div v-if="planDraft" class="stack">
            <section class="card plan-card">
              <div class="card-head" @click="focusPlanInput"><span class="label">计划</span></div>
              <div class="plan-list" role="list">
                <div
                  v-for="item in planItems"
                  :key="item.id"
                  class="plan-item"
                  :class="{ done: item.done, carried: item.carried }"
                  role="listitem"
                >
                  <button
                    class="plan-check"
                    type="button"
                    role="checkbox"
                    :aria-checked="item.done"
                    :aria-label="item.text"
                    :disabled="!canEditDay"
                    @click="togglePlanItem(item)"
                  >
                    <svg v-if="item.done" viewBox="0 0 24 24" aria-hidden="true">
                      <path d="M5 12l4 4 10-10" />
                    </svg>
                  </button>
                  <span class="plan-text">{{ item.text }}</span>
                  <button
                    class="plan-del"
                    type="button"
                    aria-label="删除任务"
                    :disabled="!canEditDay"
                    @click="removePlanItem(item)"
                  >
                    <svg viewBox="0 0 24 24" aria-hidden="true">
                      <path d="M6 6l12 12M18 6L6 18" />
                    </svg>
                  </button>
                </div>
              </div>
              <div class="plan-add">
                <button
                  class="plan-add-icon"
                  type="button"
                  aria-label="添加计划"
                  :disabled="!canEditDay || planDraft.adding"
                  @click="submitPlanItem()"
                >
                  <svg viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M12 5v14M5 12h14" />
                  </svg>
                </button>
                <input
                  ref="planInputEl"
                  v-model="planDraft.input"
                  class="plan-input"
                  type="text"
                  maxlength="140"
                  placeholder="添加计划"
                  aria-label="添加计划"
                  :disabled="!canEditDay"
                  @keydown="onPlanKeydown"
                />
              </div>
              <p v-if="planDraft.error || planDraft.failed.length" class="plan-error" role="status">
                {{ planDraft.error }}
                <button
                  v-for="(text, index) in planDraft.failed"
                  :key="index"
                  type="button"
                  class="retry"
                  :disabled="!canEditDay || planDraft.adding"
                  @click="submitPlanItem(index)"
                >重试添加「{{ text }}」</button>
              </p>
            </section>
          </div>
        </div>

        <WeekView v-if="view === 'week'" @open-date="openWeekDate" />

        <ThreadsView
          v-else-if="view === 'threads'"
          @open-date="openWeekDate"
          @open-week="openPage('week')"
        />

        <div v-else-if="view === 'settings'" class="page settings-page">
          <div class="day-row">
            <div class="day">
              <h1>设置</h1>
            </div>
          </div>
          <section class="card settings-card">
            <div class="card-head"><span class="label">外观</span></div>
            <div class="settings-row">
              <div class="settings-copy">
                <span class="settings-name">主题</span>
                <span class="settings-hint">
                  跟随系统会随 Windows 明暗变化；选择浅色或暗色后固定。
                </span>
              </div>
              <div class="theme-seg" role="radiogroup" aria-label="主题">
                <button
                  v-for="option in THEME_OPTIONS"
                  :key="option.value"
                  type="button"
                  role="radio"
                  :aria-checked="themePreference === option.value"
                  @click="setThemePreference(option.value)"
                >
                  {{ option.label }}
                </button>
              </div>
            </div>
            <p v-if="themeError" class="settings-error" role="status">
              主题保存失败：{{ themeError }}
            </p>
          </section>

          <section class="card settings-card ai-settings">
            <div class="card-head ai-head">
              <span class="label">AI</span>
              <button
                type="button"
                class="ai-test-btn"
                :disabled="aiTesting"
                @click="runAiTest"
              >
                {{ aiTesting ? "测试中…" : "测试" }}
              </button>
            </div>
            <div class="settings-row">
              <div class="settings-copy">
                <span class="settings-name">服务地址</span>
                <span class="settings-hint">
                  OpenAI 兼容接口地址，如 https://api.deepseek.com/v1。
                </span>
              </div>
              <input
                v-model="aiBaseUrl"
                class="settings-input"
                type="url"
                placeholder="https://…"
                aria-label="AI 服务地址"
                :disabled="aiBusy"
                @input="scheduleAiConfigSave"
                @change="saveAiConfig"
                @keydown.enter.prevent="saveAiConfig"
              />
            </div>
            <div class="settings-row">
              <div class="settings-copy">
                <span class="settings-name">模型</span>
                <span class="settings-hint">如 deepseek-chat。</span>
              </div>
              <div class="model-controls">
                <input
                  v-model="aiModel"
                  class="settings-input"
                  type="text"
                  list="ai-model-options"
                  placeholder="模型名"
                  aria-label="AI 模型"
                  :disabled="aiBusy"
                  @input="scheduleAiConfigSave"
                  @change="saveAiConfig"
                  @keydown.enter.prevent="saveAiConfig"
                />
                <datalist id="ai-model-options">
                  <option v-for="item in aiModels" :key="item" :value="item" />
                </datalist>
                <button
                  type="button"
                  class="model-fetch-btn"
                  aria-label="获取模型列表"
                  title="获取模型列表"
                  :disabled="aiFetchingModels"
                  @click="fetchAiModels"
                >
                  <svg viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M12 4v10" />
                    <path d="M8 10l4 4 4-4" />
                    <path d="M5 19h14" />
                  </svg>
                </button>
              </div>
            </div>
            <div class="settings-row">
              <div class="settings-copy">
                <span class="settings-name">API 密钥</span>
                <span class="settings-hint">
                  本机加密保存（Windows 用户级），不回显、不落库。
                  <span v-if="aiKeyBusy" class="ai-key-busy">保存中…</span>
                </span>
              </div>
              <input
                v-model="aiKeyInput"
                class="settings-input"
                type="password"
                placeholder="粘贴密钥，填入即保存"
                aria-label="AI 密钥"
                :disabled="aiKeyBusy"
                @input="scheduleAiKeySave"
                @change="saveAiKey"
                @keydown.enter.prevent="saveAiKey"
              />
            </div>
            <p
              v-if="aiTestResult"
              :class="aiTestOk ? 'ai-test-ok' : 'settings-error'"
              role="status"
            >
              {{ aiTestResult }}
            </p>
            <p v-if="aiError" class="settings-error" role="status">
              {{ aiError }}
            </p>
          </section>

          <section class="card settings-card sync-settings">
            <div class="card-head"><span class="label">局域网同步</span></div>
            <div class="settings-row">
              <div class="settings-copy">
                <span class="settings-name">设备名</span>
                <span class="settings-hint">
                  对方在配对与同步时看到的名字，1–40 个字符。
                </span>
              </div>
              <input
                v-model="deviceName"
                class="settings-input"
                type="text"
                maxlength="40"
                aria-label="设备名"
                @input="scheduleDeviceNameSave"
                @change="saveDeviceName"
                @keydown.enter.prevent="saveDeviceName"
              />
            </div>
            <p v-if="deviceNameError" class="settings-error" role="status">
              {{ deviceNameError }}
            </p>

            <div class="sync-block">
              <div class="sync-buttons">
                <button
                  type="button"
                  class="sync-btn"
                  :disabled="syncBusy !== ''"
                  @click="syncState?.listening ? stopListening() : startListening()"
                >
                  {{ syncState?.listening ? "停止查找" : "查找附近设备" }}
                </button>
              </div>
              <div v-if="syncState?.listening" class="sync-addresses">
                <span class="settings-hint">本机地址（点击复制）：</span>
                <button
                  v-for="addr in syncState.addresses"
                  :key="addr"
                  type="button"
                  class="sync-addr"
                  @click="copyAddress(addr)"
                >
                  {{ addr }}
                </button>
                <span v-if="syncState.addresses.length === 0" class="settings-hint">
                  未获取到局域网地址，请让对面输入本机端口 {{ syncState.port }}
                </span>
              </div>
              <ul v-if="syncState && syncState.discovered.length" class="sync-device-list">
                <li v-for="device in syncState.discovered" :key="device.deviceId">
                  <div class="settings-copy">
                    <span class="settings-name">{{ device.deviceName }}</span>
                    <span class="settings-hint">{{ device.addr }}</span>
                  </div>
                  <button
                    type="button"
                    class="sync-btn"
                    :disabled="syncBusy !== ''"
                    @click="togglePairingForDevice(device)"
                  >
                    {{ device.paired ? "同步" : "配对" }}
                  </button>
                </li>
              </ul>
              <p
                v-else-if="syncState?.listening"
                class="settings-hint sync-empty"
              >
                未发现设备。可以让对方输入本机地址，或在下方输入对方地址手动连接。
              </p>
              <div class="sync-addr-row">
                <input
                  v-model="syncAddrInput"
                  class="settings-input"
                  type="text"
                  placeholder="对方地址，如 192.168.1.5:47821"
                  aria-label="对方地址"
                  @keydown.enter.prevent="handleManualConnect"
                />
                <button
                  type="button"
                  class="sync-btn"
                  :disabled="syncBusy !== ''"
                  @click="handleManualConnect"
                >
                  连接
                </button>
              </div>
            </div>

            <div
              v-if="syncState?.pair && syncState.pair.role === 'initiator'"
              class="sync-panel"
            >
              <template v-if="syncState.pair.state === 'waiting_code'">
                <div class="settings-copy">
                  <span class="settings-name">与 {{ syncState.pair.deviceName }} 配对</span>
                  <span class="sync-pair-code" aria-label="配对码">{{ syncState.pair.code }}</span>
                  <span class="settings-hint">
                    请让对方在它的设备上输入此配对码；5 分钟内有效，连续 5 次错误作废。
                  </span>
                </div>
                <div class="sync-buttons">
                  <button
                    type="button"
                    class="sync-btn ghost"
                    :disabled="syncBusy !== ''"
                    @click="cancelPairing"
                  >
                    取消
                  </button>
                </div>
              </template>
              <template v-else-if="syncState.pair.state === 'paired'">
                <p class="sync-ok" role="status">
                  已与 {{ syncState.pair.deviceName }} 配对成功，可以立即同步。
                </p>
              </template>
              <template v-else>
                <p class="settings-error" role="status">
                  {{ syncState.pair.error || (syncState.pair.state === "expired" ? "配对码已过期，请重新发起" : "配对失败") }}
                </p>
                <div class="sync-buttons">
                  <button
                    type="button"
                    class="sync-btn ghost"
                    :disabled="syncBusy !== ''"
                    @click="cancelPairing"
                  >
                    关闭
                  </button>
                </div>
              </template>
            </div>

            <div v-if="syncState?.pendingPair" class="sync-panel">
              <div class="settings-copy">
                <span class="settings-name">
                  {{ syncState.pendingPair.deviceName }} 请求配对
                </span>
                <span class="settings-hint">
                  在对方屏幕查看 6 位配对码并输入确认。
                </span>
              </div>
              <div class="sync-addr-row">
                <input
                  v-model="syncPairCodeInput"
                  class="settings-input"
                  type="text"
                  inputmode="numeric"
                  maxlength="6"
                  placeholder="6 位配对码"
                  aria-label="配对码"
                  @keydown.enter.prevent="confirmPendingPair"
                />
                <button
                  type="button"
                  class="sync-btn"
                  :disabled="syncBusy !== ''"
                  @click="confirmPendingPair"
                >
                  确认配对
                </button>
                <button
                  type="button"
                  class="sync-btn ghost"
                  :disabled="syncBusy !== ''"
                  @click="rejectPendingPair"
                >
                  拒绝
                </button>
              </div>
            </div>

            <div v-if="syncState?.peer" class="sync-panel">
              <div class="settings-row">
                <div class="settings-copy">
                  <span class="settings-name">{{ syncState.peer.deviceName }}</span>
                  <span class="settings-hint">
                    上次同步：{{ syncState.peer.lastSyncedAt ? formatSyncTime(syncState.peer.lastSyncedAt) : "尚未同步" }}
                  </span>
                </div>
                <button
                  type="button"
                  class="sync-btn"
                  :disabled="syncBusy !== ''"
                  @click="syncNow(undefined)"
                >
                  {{ syncBusy === "sync" ? "同步中…" : "立即同步" }}
                </button>
              </div>
              <div v-if="syncPreview" class="sync-confirm">
                <p class="settings-hint">
                  本次将传输约 {{ syncPreview.outgoing.rows + syncPreview.incoming.rows }} 条 /
                  {{ formatSyncBytes(syncPreview.outgoing.bytes + syncPreview.incoming.bytes) }}，继续？
                </p>
                <div class="sync-buttons">
                  <button
                    type="button"
                    class="sync-btn"
                    :disabled="syncBusy !== ''"
                    @click="confirmLargeSync"
                  >
                    开始同步
                  </button>
                  <button
                    type="button"
                    class="sync-btn ghost"
                    :disabled="syncBusy !== ''"
                    @click="cancelPreview"
                  >
                    取消
                  </button>
                </div>
              </div>
            </div>

            <p v-if="syncMessage" class="sync-ok" role="status">{{ syncMessage }}</p>
            <p
              v-if="syncError || syncPollError"
              class="settings-error"
              role="status"
            >
              {{ syncError || syncPollError }}
            </p>

            <div v-if="conflicts.length" class="sync-panel sync-conflicts">
              <div class="card-head">
                <span class="label">冲突副本（{{ conflicts.length }}）</span>
              </div>
              <div v-for="copy in conflicts" :key="copy.id" class="sync-conflict">
                <div class="sync-conflict-head">
                  <span class="settings-name">{{ copy.label }}</span>
                  <span class="settings-hint">{{ formatSyncTime(copy.createdAt) }}</span>
                </div>
                <p v-if="copy.detail" class="settings-hint">{{ copy.detail }}</p>
                <p
                  class="sync-conflict-content"
                  :class="{ expanded: expandedConflict === copy.id }"
                >
                  {{ copy.content || "（空）" }}
                </p>
                <div class="sync-buttons">
                  <button
                    type="button"
                    class="sync-btn ghost"
                    @click="toggleConflict(copy.id)"
                  >
                    {{ expandedConflict === copy.id ? "收起" : "查看" }}
                  </button>
                  <button
                    type="button"
                    class="sync-btn"
                    :disabled="syncBusy !== ''"
                    @click="resolveCopy(copy.id, 'apply')"
                  >
                    设为当前
                  </button>
                  <button
                    type="button"
                    class="sync-btn ghost"
                    :disabled="syncBusy !== ''"
                    @click="resolveCopy(copy.id, 'dismiss')"
                  >
                    忽略
                  </button>
                </div>
              </div>
            </div>
          </section>

          <section class="card settings-card sticky-settings">
            <div class="card-head"><span class="label">任务便签</span></div>
            <div class="settings-row">
              <div class="settings-copy">
                <span class="settings-name">显示任务便签</span>
                <span class="settings-hint">
                  主窗口最小化时显示 TideLog 标签，主窗口打开时自动隐藏；悬停展开，靠边移开自动收起。关闭请用这个开关。
                </span>
              </div>
              <button
                class="switch"
                role="switch"
                type="button"
                aria-label="显示任务便签"
                :aria-checked="stickyEnabled"
                :disabled="stickyBusy"
                @click="toggleStickyNote"
              >
                <span class="track"></span>
              </button>
            </div>
            <p v-if="stickyError" class="settings-error" role="status">
              {{ stickyError }}
            </p>
          </section>

          <section class="card settings-card startup-settings">
            <div class="card-head"><span class="label">启动与托盘</span></div>
            <div class="settings-row">
              <div class="settings-copy">
                <span class="settings-name">开机自启动</span>
                <span class="settings-hint">
                  登录 Windows 后自动启动 Tidelog，并隐藏到托盘。
                </span>
              </div>
              <button
                class="switch"
                role="switch"
                type="button"
                aria-label="开机自启动"
                :aria-checked="autostartEnabled"
                :disabled="autostartBusy"
                @click="toggleAutostart"
              >
                <span class="track"></span>
              </button>
            </div>
            <div class="settings-row">
              <div class="settings-copy">
                <span class="settings-name">关闭主窗口时</span>
                <span class="settings-hint">
                  隐藏到托盘后可从托盘图标重新打开；退出应用会同时关闭任务便签。
                </span>
              </div>
              <div
                class="theme-seg"
                role="radiogroup"
                aria-label="关闭主窗口时"
              >
                <button
                  type="button"
                  role="radio"
                  :aria-checked="closeAction === 'tray'"
                  :disabled="closeActionBusy"
                  @click="changeCloseAction('tray')"
                >
                  隐藏到托盘
                </button>
                <button
                  type="button"
                  role="radio"
                  :aria-checked="closeAction === 'exit'"
                  :disabled="closeActionBusy"
                  @click="changeCloseAction('exit')"
                >
                  退出应用
                </button>
              </div>
            </div>
            <p v-if="autostartError" class="settings-error" role="status">
              {{ autostartError }}
            </p>
            <p v-if="closeActionError" class="settings-error" role="status">
              {{ closeActionError }}
            </p>
          </section>
        </div>
      </main>
    </div>
  </div>
</template>

<style scoped>
.app {
  height: 100vh;
  height: 100dvh;
  display: flex;
  flex-direction: column;
  background: var(--bg);
  color: var(--ink);
}

.switch {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  border: 0;
  background: none;
  padding: 0;
  cursor: pointer;
  user-select: none;
  font-size: 16px;
  color: var(--muted);
  white-space: nowrap;
}
.switch .track {
  width: 34px;
  height: 20px;
  border-radius: 999px;
  position: relative;
  flex: none;
  background: var(--surface);
  border: 1px solid var(--line);
  transition: background-color 0.18s var(--ease), border-color 0.18s var(--ease);
}
.switch .track::after {
  content: "";
  position: absolute;
  top: 2px;
  left: 2px;
  width: 14px;
  height: 14px;
  box-sizing: border-box;
  border-radius: 50%;
  background: var(--card);
  border: 1px solid var(--line-soft);
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.12);
  transition: transform 0.18s var(--ease), background-color 0.18s var(--ease);
}
.switch[aria-checked="true"] .track {
  background: var(--accent);
  border-color: var(--accent);
}
.switch[aria-checked="true"] .track::after {
  transform: translateX(14px);
  background: var(--accent-ink);
  border-color: transparent;
}
.switch[aria-checked="true"] { color: var(--ink); }
.switch:disabled { opacity: 0.5; cursor: not-allowed; }

.settings-input {
  width: 260px;
  max-width: 46vw;
  padding: 7px 10px;
  border: 1px solid var(--line);
  border-radius: var(--r-sm);
  background: var(--surface);
  color: var(--ink);
  font: inherit;
  font-size: var(--text-small);
}
.settings-input:disabled { opacity: 0.5; }
.ai-head { display: flex; align-items: center; justify-content: space-between; }
.ai-test-btn {
  flex: none;
  padding: 4px 14px;
  border: 1px solid var(--line);
  border-radius: var(--r-btn);
  background: var(--card);
  color: var(--ink);
  font-size: var(--text-small);
  cursor: pointer;
}
.ai-test-btn:hover:not(:disabled) {
  color: var(--accent);
  border-color: var(--accent);
  background: var(--accent-softer);
}
.ai-test-btn:disabled { opacity: 0.45; cursor: not-allowed; }
.link-button {
  flex: none;
  border: 0;
  background: none;
  padding: 0;
  color: var(--accent);
  font-size: var(--text-small);
  white-space: nowrap;
  cursor: pointer;
}
.link-button:disabled { opacity: 0.45; cursor: not-allowed; }
.model-controls { display: flex; align-items: center; gap: 8px; }
.model-controls .settings-input { width: 224px; }
.model-fetch-btn {
  flex: none;
  display: grid;
  place-items: center;
  width: 28px;
  height: 28px;
  padding: 0;
  border: 1px solid var(--line);
  border-radius: var(--r-sm);
  background: var(--card);
  color: var(--muted);
  cursor: pointer;
}
.model-fetch-btn svg {
  width: 16px;
  height: 16px;
  stroke: currentColor;
  fill: none;
  stroke-width: 1.7;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.model-fetch-btn:hover:not(:disabled) {
  color: var(--accent);
  border-color: var(--accent);
  background: var(--accent-softer);
}
.model-fetch-btn:disabled { opacity: 0.45; cursor: not-allowed; }
.ai-test-ok {
  display: inline-flex;
  align-self: flex-start;
  align-items: center;
  padding: 2px 10px;
  border-radius: 999px;
  background: var(--ok-soft);
  color: var(--ok);
  font-size: var(--text-small);
  font-weight: 500;
}
.ai-key-busy { margin-left: 6px; color: var(--muted); }
.extract-btn {
  flex: none;
  padding: 6px 12px;
  border: 1px solid var(--line);
  border-radius: var(--r-btn);
  background: var(--surface);
  color: var(--ink);
  font-size: var(--text-small);
  cursor: pointer;
}
.extract-btn:hover:not(:disabled) {
  background: var(--accent-softer);
  color: var(--accent);
  border-color: var(--accent);
}
.extract-btn:disabled { opacity: 0.45; cursor: not-allowed; }
.candidate-panel { padding: 4px 0 10px; display: flex; flex-direction: column; gap: 6px; }
.candidate-head { display: flex; align-items: center; justify-content: space-between; }
.candidate-item {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 8px;
  border-radius: var(--r-sm);
  background: var(--accent-softer);
}
.candidate-text { flex: 1; min-width: 0; font-size: var(--text-small); overflow-wrap: anywhere; }
.candidate-accept {
  flex: none;
  padding: 3px 10px;
  border: 0;
  border-radius: var(--r-btn);
  background: var(--accent);
  color: var(--accent-ink);
  font-size: 13px;
  font-weight: 600;
  cursor: pointer;
}
.candidate-ignore {
  flex: none;
  padding: 3px 10px;
  border: 1px solid var(--line);
  border-radius: var(--r-btn);
  background: transparent;
  color: var(--muted);
  font-size: 13px;
  cursor: pointer;
}
.body mark {
  background: var(--accent-soft);
  color: var(--ink);
  border-radius: 3px;
  padding: 0 1px;
}

.shell {
  flex: 1;
  min-height: 0;
  display: grid;
  grid-template-columns: var(--side-width) 1fr;
  transition: grid-template-columns 0.18s var(--ease);
}
.shell.collapsed {
  grid-template-columns: 64px 1fr;
}

.sidebar {
  min-height: 0;
  padding: 12px 12px 16px;
  background: var(--sidebar);
  -webkit-backdrop-filter: blur(20px);
  backdrop-filter: blur(20px);
  border-right: 1px solid var(--line);
  display: flex;
  flex-direction: column;
}
.nav {
  display: flex;
  flex-direction: column;
  gap: 3px;
}
.nav-label {
  font-size: var(--text-small);
  color: var(--muted);
  padding: 6px 10px;
  font-weight: 500;
}
.nav-item {
  display: flex;
  align-items: center;
  gap: 10px;
  height: 40px;
  padding: 0 11px;
  border: 0;
  border-radius: var(--r-sm);
  background: none;
  color: var(--muted);
  font-size: var(--text-small);
  text-align: left;
  cursor: pointer;
  transition: background-color 0.14s var(--ease), color 0.14s var(--ease);
}
.nav-item svg {
  width: 18px;
  height: 18px;
  stroke: currentColor;
  fill: none;
  stroke-width: 1.7;
  stroke-linecap: round;
  stroke-linejoin: round;
  flex: none;
}
.nav-item:hover:not(:disabled) {
  background: color-mix(in srgb, var(--ink) 5%, transparent);
  color: var(--ink);
}
.nav-item[aria-current="page"] {
  background: var(--accent-soft);
  color: var(--ink);
  font-weight: 600;
}
.nav-item[aria-current="page"] svg { color: var(--accent); }
.nav-item:disabled { opacity: 0.55; cursor: not-allowed; }

.side-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding-left: 8px;
  margin-bottom: 6px;
}
.side-brand {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  color: var(--accent);
}
.brand-mark { width: 22px; height: 22px; flex: none; }
.brand-mark path {
  fill: none;
  stroke: var(--accent-ink);
  stroke-width: 1.8;
  stroke-linecap: round;
}
.brand-name {
  font-family: var(--font-display);
  font-size: 16px;
  font-weight: 600;
  letter-spacing: 0.01em;
  color: var(--ink);
}
.shell.collapsed .side-head {
  justify-content: center;
  padding-left: 0;
}
.shell.collapsed .side-brand { display: none; }
.shell.collapsed .sidebar { padding-left: 10px; padding-right: 10px; }
.shell.collapsed .nav-label { display: none; }
.shell.collapsed .nav-text { display: none; }
.shell.collapsed .nav-item {
  width: 44px;
  padding: 0;
  margin: 0 auto;
  justify-content: center;
}

.content {
  min-width: 0;
  min-height: 0;
  overflow: auto;
  scrollbar-gutter: stable;
  background: var(--content);
  padding: 32px 40px 60px;
  transition: background-color 0.18s ease;
}
.content::-webkit-scrollbar { width: 10px; }
.content::-webkit-scrollbar-thumb {
  background: color-mix(in srgb, var(--ink) 16%, transparent);
  border-radius: 999px;
  border: 3px solid var(--content);
}
.page {
  width: min(var(--page-max), 100%);
  margin: 0 auto;
}

.day-row {
  display: flex;
  align-items: center;
  gap: 16px;
  margin-bottom: 20px;
}
.day {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  flex-wrap: wrap;
}
.day-heading {
  display: flex;
  align-items: baseline;
  gap: 10px;
  min-width: 0;
  flex-wrap: wrap;
}
.day h1 {
  margin: 0;
  font-family: var(--font-date);
  font-size: 38px;
  line-height: 1.08;
  letter-spacing: -0.035em;
  font-weight: 600;
  white-space: nowrap;
}
.wd {
  font-size: var(--text-meta);
  color: var(--muted);
  font-weight: 500;
  white-space: nowrap;
}
.backfill-badge {
  font-size: var(--text-small);
  font-weight: 500;
  color: var(--accent);
  background: var(--accent-soft);
  border-radius: 999px;
  padding: 3px 10px;
  white-space: nowrap;
}
.late-hint {
  margin: -8px 0 16px;
  padding: 8px 12px;
  border: 1px solid var(--line);
  border-radius: var(--r-sm);
  background: var(--accent-softer);
  color: var(--muted);
  font-size: var(--text-small);
  line-height: 1.6;
}

.retry {
  border: 0;
  background: none;
  color: var(--accent);
  font: inherit;
  overflow-wrap: anywhere;
  cursor: pointer;
}
.load-error {
  margin: -6px 0 16px;
  font-size: var(--text-small);
  color: #b42318;
}
html[data-theme="dark"] .load-error { color: #ff8a80; }

.card {
  background: var(--card);
  border: 1px solid var(--line-soft);
  border-radius: var(--r-lg);
  box-shadow: var(--shadow-card);
  transition: background-color 0.18s ease, border-color 0.18s ease, box-shadow 0.18s ease;
}
.label {
  font-size: var(--text-small);
  font-weight: 500;
  color: var(--muted);
  letter-spacing: 0.02em;
}
.card-head {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 12px;
}

.entry { padding: 22px 26px 20px; }
.entry-head {
  line-height: 1.6;
  margin-bottom: 6px;
  padding-bottom: 20px;
  border-bottom: 1px solid var(--line-soft);
  cursor: pointer;
}
.entry:focus-within {
  border-color: color-mix(in srgb, var(--accent) 45%, var(--line));
  box-shadow: 0 0 0 3px var(--accent-softer), var(--shadow-card);
}
.entry-field {
  padding-bottom: 0;
}
.body {
  margin-top: 2px;
  min-height: 56px;
  outline: none;
  font-size: 17px;
  line-height: 1.9;
  max-width: 62ch;
  transition: color 0.18s ease;
}
.entry-divider {
  height: 1px;
  background: var(--line-soft);
  margin: 16px 0 6px;
}
.save-error {
  margin: 10px 0 0;
  font-size: var(--text-small);
  line-height: 1.6;
  color: #b42318;
}
html[data-theme="dark"] .save-error { color: #ff8a80; }

.stack {
  display: flex;
  flex-direction: column;
  gap: 16px;
  margin-top: 16px;
}
.plan-card { padding: 18px 22px 16px; }
.plan-card .card-head { cursor: pointer; }

.mood {
  display: grid;
  grid-template-columns: repeat(5, 1fr);
  gap: 5px;
}
.mood button {
  display: grid;
  place-items: center;
  height: 40px;
  padding: 0;
  border: 0;
  border-radius: 9px;
  background: transparent;
  color: var(--muted);
  cursor: pointer;
  transition: background-color 0.14s var(--ease), color 0.14s var(--ease), box-shadow 0.14s var(--ease);
}
.mood button:hover {
  background: color-mix(in srgb, var(--card) 62%, transparent);
  color: var(--ink);
}
.mood button[aria-checked="true"] {
  background: var(--card);
  color: var(--accent);
  font-weight: 600;
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.1);
}
.mood button:disabled { opacity: 0.5; cursor: not-allowed; }
html[data-theme="dark"] .mood button[aria-checked="true"] {
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.3);
}
.day-mood {
  margin-left: auto;
  flex: none;
  grid-template-columns: repeat(5, 34px);
  gap: 3px;
}
.day-mood button {
  width: 34px;
  height: 30px;
  border-radius: 8px;
}

.plan-list {
  display: flex;
  flex-direction: column;
  gap: 7px;
}
.plan-item {
  position: relative;
  display: flex;
  align-items: center;
  gap: 10px;
  min-height: 44px;
  margin: 0 -8px;
  padding: 6px 8px;
  border-radius: 8px;
  transition: background-color 0.12s ease;
}
.plan-item + .plan-item::before,
.task-item + .task-item::before {
  content: "";
  position: absolute;
  left: 0;
  right: 0;
  top: -4px;
  height: 1px;
  background: var(--line-soft);
}
.plan-item:hover {
  background: color-mix(in srgb, var(--ink) 3%, transparent);
}
.plan-check {
  width: 18px;
  height: 18px;
  flex: none;
  display: grid;
  place-items: center;
  padding: 0;
  border: 1.5px solid var(--line);
  border-radius: 6px;
  background: var(--card);
  color: var(--accent-ink);
  cursor: pointer;
  transition: background-color 0.12s ease, border-color 0.12s ease;
}
.plan-check:hover:not(:disabled) { border-color: var(--accent); }
.plan-check[aria-checked="true"] {
  background: var(--accent);
  border-color: var(--accent);
}
.plan-check:disabled { cursor: not-allowed; opacity: 0.6; }
.plan-check svg {
  width: 12px;
  height: 12px;
  stroke: currentColor;
  fill: none;
  stroke-width: 2.4;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.plan-text {
  flex: 1;
  min-width: 0;
  font-size: 16px;
  line-height: 1.5;
  color: var(--accent);
  overflow-wrap: anywhere;
}
.plan-item.carried .plan-text { color: var(--ink); }
.plan-item.done .plan-text {
  color: var(--muted);
  text-decoration: line-through;
  text-decoration-thickness: 1px;
}
.task-list {
  display: flex;
  flex-direction: column;
  gap: 7px;
}
.task-item {
  position: relative;
  display: flex;
  align-items: center;
  gap: 10px;
  min-height: 40px;
  margin: 0 -8px;
  padding: 6px 8px;
  border-radius: 8px;
  transition: background-color 0.12s ease;
}
.task-item:hover {
  background: color-mix(in srgb, var(--ink) 3%, transparent);
}
.task-text {
  flex: 1;
  min-width: 0;
  font-size: 16px;
  line-height: 1.5;
  color: var(--ink);
  overflow-wrap: anywhere;
}
.task-item.stale .task-text { color: var(--muted); }
.task-stale {
  flex: none;
  font-size: var(--text-small);
  color: var(--muted);
  white-space: nowrap;
}
.plan-del,
.task-del {
  width: 26px;
  height: 26px;
  flex: none;
  display: grid;
  place-items: center;
  padding: 0;
  border: 0;
  border-radius: 7px;
  background: none;
  color: var(--muted);
  cursor: pointer;
  opacity: 0;
  transition: opacity 0.12s ease, background-color 0.12s ease, color 0.12s ease;
}
.plan-del svg,
.task-del svg {
  width: 14px;
  height: 14px;
  stroke: currentColor;
  fill: none;
  stroke-width: 1.7;
  stroke-linecap: round;
}
.plan-item:hover .plan-del,
.task-item:hover .task-del,
.plan-del:focus-visible,
.task-del:focus-visible { opacity: 1; }
.plan-del:hover,
.task-del:hover { background: var(--accent-softer); color: var(--ink); }
.plan-del:disabled,
.task-del:disabled { cursor: not-allowed; }
.plan-add {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 8px;
  padding-top: 10px;
  border-top: 1px solid var(--line-soft);
}
.task-add {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 8px;
  padding-top: 10px;
}
.task-add.with-items {
  border-top: 1px solid var(--line-soft);
}
.plan-add-icon,
.task-add-icon {
  width: 26px;
  height: 26px;
  flex: none;
  display: grid;
  place-items: center;
  padding: 0;
  border: 0;
  border-radius: 7px;
  background: none;
  color: var(--muted);
  cursor: pointer;
  transition: background-color 0.12s ease, color 0.12s ease;
}
.plan-add-icon svg,
.task-add-icon svg {
  width: 16px;
  height: 16px;
  stroke: currentColor;
  fill: none;
  stroke-width: 1.7;
  stroke-linecap: round;
}
.plan-add-icon:hover:not(:disabled),
.task-add-icon:hover:not(:disabled) {
  background: var(--accent-softer);
  color: var(--ink);
}
.plan-add-icon:disabled,
.task-add-icon:disabled { cursor: not-allowed; opacity: 0.5; }
.plan-input,
.task-input {
  flex: 1;
  min-width: 0;
  border: 0;
  outline: none;
  background: none;
  padding: 6px 0;
  font: inherit;
  font-size: 16px;
  color: var(--ink);
}
.plan-input::placeholder,
.task-input::placeholder { color: var(--muted); }
.plan-input:disabled,
.task-input:disabled { cursor: not-allowed; opacity: 0.6; }
.plan-error,
.task-error {
  margin: 8px 0 0;
  font-size: var(--text-small);
  line-height: 1.6;
  color: #b42318;
}
html[data-theme="dark"] .plan-error,
html[data-theme="dark"] .task-error { color: #ff8a80; }
.plan-card:focus-within {
  border-color: color-mix(in srgb, var(--accent) 35%, var(--line));
}

.settings-page { max-width: 720px; }
.settings-card { padding: 22px 24px; }
.sticky-settings { margin-top: 16px; }
.startup-settings { margin-top: 16px; }
.sync-settings { margin-top: 16px; }
.sync-block {
  margin-top: 18px;
  padding-top: 18px;
  border-top: 1px solid var(--line-soft);
  display: flex;
  flex-direction: column;
  gap: 12px;
}
.sync-panel {
  margin-top: 18px;
  padding-top: 18px;
  border-top: 1px solid var(--line-soft);
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.sync-buttons {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}
.sync-btn {
  padding: 8px 14px;
  border: 1px solid transparent;
  border-radius: 10px;
  background: var(--accent);
  color: var(--accent-ink);
  font: inherit;
  font-size: var(--text-small);
  font-weight: 500;
  cursor: pointer;
  white-space: nowrap;
  transition: background-color 0.14s var(--ease), border-color 0.14s var(--ease),
    color 0.14s var(--ease);
}
.sync-btn:hover:not(:disabled) { filter: brightness(1.05); }
.sync-btn.ghost {
  background: transparent;
  border-color: var(--line);
  color: var(--ink);
}
.sync-btn:disabled { cursor: not-allowed; opacity: 0.55; }
.sync-btn:focus-visible,
.sync-addr:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}
.sync-addresses {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
}
.sync-addr {
  padding: 3px 8px;
  border: 1px solid var(--line-soft);
  border-radius: 8px;
  background: var(--surface);
  color: var(--accent);
  font: inherit;
  font-family: var(--font-mono);
  font-size: var(--text-small);
  cursor: pointer;
}
.sync-device-list {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.sync-device-list li {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 10px 12px;
  border: 1px solid var(--line-soft);
  border-radius: var(--r-md);
  background: var(--surface);
}
.sync-empty { margin: 0; }
.sync-addr-row {
  display: flex;
  align-items: center;
  gap: 8px;
}
.sync-addr-row .settings-input { flex: 1; min-width: 0; }
.sync-pair-code {
  font-family: var(--font-mono);
  font-size: 38px;
  line-height: 1.1;
  letter-spacing: 0.18em;
  color: var(--ink);
  margin: 4px 0;
}
.sync-ok {
  margin: 12px 0 0;
  color: var(--ok);
  font-size: var(--text-small);
  line-height: 1.6;
}
.sync-confirm {
  padding: 12px;
  border: 1px solid var(--line-soft);
  border-radius: var(--r-md);
  background: var(--surface);
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.sync-conflict {
  padding: 12px;
  border: 1px solid var(--line-soft);
  border-radius: var(--r-md);
  background: var(--surface);
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.sync-conflict-head {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 12px;
}
.sync-conflict-content {
  margin: 0;
  padding: 8px 10px;
  border-radius: 8px;
  background: var(--card);
  font-size: var(--text-small);
  line-height: 1.55;
  white-space: pre-wrap;
  word-break: break-word;
  display: -webkit-box;
  -webkit-line-clamp: 3;
  -webkit-box-orient: vertical;
  overflow: hidden;
}
.sync-conflict-content.expanded {
  display: block;
  -webkit-line-clamp: unset;
  max-height: 220px;
  overflow: auto;
}
.startup-settings .settings-row + .settings-row {
  margin-top: 18px;
  padding-top: 18px;
  border-top: 1px solid var(--line-soft);
}
.settings-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 24px;
}
.settings-copy {
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
}
.settings-name {
  font-size: 16px;
  font-weight: 500;
}
.settings-hint {
  font-size: var(--text-small);
  color: var(--muted);
  line-height: 1.5;
}
.theme-seg {
  display: inline-flex;
  flex: none;
  gap: 2px;
  padding: 3px;
  border: 1px solid var(--line-soft);
  border-radius: 10px;
  background: var(--surface);
}
.theme-seg button {
  padding: 7px 12px;
  border: 0;
  border-radius: 8px;
  background: transparent;
  color: var(--muted);
  font: inherit;
  font-size: var(--text-small);
  white-space: nowrap;
  cursor: pointer;
  transition: background-color 0.14s var(--ease), color 0.14s var(--ease),
    box-shadow 0.14s var(--ease);
}
.theme-seg button:hover {
  color: var(--ink);
}
.theme-seg button[aria-checked="true"] {
  background: var(--card);
  color: var(--ink);
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.1);
}
html[data-theme="dark"] .theme-seg button[aria-checked="true"] {
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.3);
}
.settings-error {
  margin: 12px 0 0;
  color: #b42318;
  font-size: var(--text-small);
  line-height: 1.6;
}
html[data-theme="dark"] .settings-error {
  color: #ff8a80;
}

@media (prefers-reduced-motion: reduce) {
  *,
  *::before,
  *::after {
    transition-duration: 0ms !important;
    animation-duration: 0ms !important;
  }
}
</style>