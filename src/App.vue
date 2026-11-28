<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { getEntry, getLogicalDate, saveEntry } from "./api/entries";
import { ping } from "./api/ping";
import { getSettings, setSettings } from "./api/settings";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { shiftDate } from "./lib/date";
import {
  resolveInitialTheme,
  resolveTheme,
  THEME_KEY,
  type Theme,
} from "./lib/theme";

type PingState = "checking" | "ok" | "error";
type LoadState = "loading" | "ready" | "error";
type SaveState = "idle" | "pending" | "saving" | "saved" | "error";
type EntrySnapshot = {
  date: string;
  body: string;
  mood: number | null;
  plan: string;
  isRest: boolean;
};

const weekdays = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"];
const moods = ["很低", "偏低", "一般", "不错", "很好"] as const;

const theme = ref<Theme>(
  resolveTheme(
    localStorage.getItem(THEME_KEY),
    window.matchMedia("(prefers-color-scheme: dark)").matches,
  ),
);
const dateKey = ref("");
const todayKey = ref("");
const dateLabel = ref("—");
const weekday = ref("");
const dateYear = ref("");
const isRest = ref(false);
const mood = ref<number | null>(null);
const bodyText = ref("");
const planText = ref("");
const taskCount = ref(0);
const bodyEl = ref<HTMLElement | null>(null);
const planEl = ref<HTMLElement | null>(null);
const loadState = ref<LoadState>("loading");
const saveState = ref<SaveState>("idle");
const loadError = ref("");
const saveError = ref("");
const closeError = ref("");
const pingState = ref<PingState>("checking");
const pingText = ref("连接中");
const pingTitle = ref("正在检查 Rust 通道");
const themeError = ref("");
const dateBusy = ref(false);
const clockHour = ref(new Date().getHours());

let saveTimer: number | null = null;
let saveInFlight = false;
let pendingSave: EntrySnapshot | null = null;
let flushResolvers: Array<(ok: boolean) => void> = [];
let dirty = false;
let loadToken = 0;
let themeTouched = false;
let closeInFlight = false;
let unlistenClose: (() => void) | null = null;
let clockTimer: number | null = null;
let lastCalendarDay = new Date().toDateString();

const isToday = computed(
  () => !dateKey.value || dateKey.value === todayKey.value,
);
const entryLabel = computed(() => (isToday.value ? "今天" : "补写"));
const dateMeta = computed(() =>
  [dateYear.value, weekday.value].filter(Boolean).join(" · "),
);
const restLabel = computed(() => (isToday.value ? "今天休息" : "这天休息"));
const canGoNext = computed(
  () => !!dateKey.value && dateKey.value < todayKey.value,
);
const canNavigate = computed(
  () => loadState.value === "ready" && !dateBusy.value,
);
const showLateHint = computed(
  () => clockHour.value < 4 && isToday.value && !!dateKey.value,
);

const themeTitle = computed(() =>
  themeError.value
    ? `主题设置异常：${themeError.value}`
    : theme.value === "dark"
      ? "切换到浅色"
      : "切换到暗色",
);

const saveLabel = computed(() => {
  if (loadState.value === "loading") return "读取中…";
  if (loadState.value === "error") return "读取失败";
  if (saveState.value === "saving") return "保存中…";
  if (saveState.value === "error") return "保存失败";
  if (saveState.value === "pending") return "未保存";
  if (saveState.value === "saved") return "已保存";
  return "";
});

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
}

async function persistTheme(next: Theme): Promise<boolean> {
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

function toggleTheme() {
  themeTouched = true;
  const next = theme.value === "dark" ? "light" : "dark";
  applyTheme(next);
  void persistTheme(next);
}

async function loadThemeSettings() {
  try {
    const settings = await getSettings();
    if (themeTouched) {
      await persistTheme(theme.value);
      return;
    }
    if (settings.theme === "light" || settings.theme === "dark") {
      applyTheme(settings.theme);
      localStorage.removeItem(THEME_KEY);
      themeError.value = "";
      return;
    }

    const next = resolveInitialTheme(
      settings.theme,
      localStorage.getItem(THEME_KEY),
      window.matchMedia("(prefers-color-scheme: dark)").matches,
    );
    applyTheme(next);
    await persistTheme(next);
  } catch (error) {
    themeError.value = errorMessage(error);
  }
}

async function loadDate(date: string) {
  const token = ++loadToken;
  loadState.value = "loading";
  loadError.value = "";
  saveError.value = "";
  try {
    const entry = await getEntry(date);
    if (token !== loadToken) return;

    dateKey.value = date;
    const formatted = formatDate(date);
    dateLabel.value = formatted.label;
    weekday.value = formatted.weekday;
    dateYear.value = formatted.year;
    bodyText.value = entry?.body ?? "";
    planText.value = entry?.plan ?? "";
    isRest.value = entry?.isRest ?? false;
    mood.value = entry?.mood ? entry.mood - 1 : null;
    taskCount.value = entry?.tasks.length ?? 0;
    if (bodyEl.value) bodyEl.value.innerText = bodyText.value;
    if (planEl.value) planEl.value.innerText = planText.value;

    dirty = false;
    pendingSave = null;
    if (saveTimer !== null) {
      window.clearTimeout(saveTimer);
      saveTimer = null;
    }
    loadState.value = "ready";
    saveState.value = "saved";
  } catch (error) {
    if (token !== loadToken) return;
    loadState.value = "error";
    loadError.value = errorMessage(error);
  }
}

async function bootstrapDate() {
  try {
    // 逻辑日由 Rust 算，前端不重复实现 04:00 边界。
    const logical = await getLogicalDate();
    todayKey.value = logical.date;
    await loadDate(logical.date);
  } catch (error) {
    loadState.value = "error";
    loadError.value = errorMessage(error);
  }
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
    isRest: isRest.value,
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
    try {
      await saveEntry(snapshot);
      saveState.value = "saved";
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

async function switchDate(next: string): Promise<boolean> {
  if (!next || next === dateKey.value || dateBusy.value) return false;
  if (loadState.value !== "ready") return false;

  dateBusy.value = true;
  const saved = await flushSave();
  if (!saved) {
    dateBusy.value = false;
    return false;
  }
  await loadDate(next);
  dateBusy.value = false;
  return loadState.value === "ready";
}

function goPrevious() {
  if (!canNavigate.value || !dateKey.value) return;
  void switchDate(shiftDate(dateKey.value, -1));
}

function goNext() {
  if (!canNavigate.value || !canGoNext.value) return;
  void switchDate(shiftDate(dateKey.value, 1));
}

function onDatePicked(event: Event) {
  const input = event.target as HTMLInputElement;
  const value = input.value;
  if (!value) return;
  if (todayKey.value && value > todayKey.value) {
    input.value = dateKey.value;
    return;
  }
  void switchDate(value).then((ok) => {
    if (!ok) input.value = dateKey.value;
  });
}

async function returnToday() {
  if (dateBusy.value) return;
  try {
    const logical = await getLogicalDate();
    todayKey.value = logical.date;
    if (dateKey.value !== logical.date) {
      await switchDate(logical.date);
    }
  } catch (error) {
    loadError.value = errorMessage(error);
  }
}

function onBodyInput(event: Event) {
  bodyText.value = (event.target as HTMLElement).innerText;
  scheduleSave();
}

function onPlanInput(event: Event) {
  planText.value = (event.target as HTMLElement).innerText;
  scheduleSave();
}

function toggleRest() {
  isRest.value = !isRest.value;
  void flushSave();
}

function pickMood(index: number) {
  mood.value = mood.value === index ? null : index;
  void flushSave();
}

async function checkPing() {
  pingState.value = "checking";
  pingText.value = "连接中";
  pingTitle.value = "正在检查 Rust 通道";
  try {
    const result = await ping();
    pingState.value = "ok";
    pingText.value = result;
    pingTitle.value = `Rust 通道返回 ${result}；点击重试`;
  } catch (error) {
    pingState.value = "error";
    pingText.value = "未连接";
    pingTitle.value = `${errorMessage(error)}；点击重试`;
  }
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
        await appWindow.destroy();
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
  window.addEventListener("beforeunload", beforeUnload);
  void loadThemeSettings();
  void checkPing();
  void bootstrapDate();
  void setupCloseGuard();
  lastCalendarDay = new Date().toDateString();
  clockTimer = window.setInterval(tickClock, 30_000);
});

onBeforeUnmount(() => {
  window.removeEventListener("beforeunload", beforeUnload);
  unlistenClose?.();
  if (saveTimer !== null) window.clearTimeout(saveTimer);
  if (clockTimer !== null) window.clearInterval(clockTimer);
});
</script>

<template>
  <div class="app">
    <header class="topbar">
      <div class="brand">
        <span class="mark">
          <svg viewBox="0 0 24 24">
            <path d="M3 13c3-3.2 6-3.2 9 0s6 3.2 9 0" />
            <path d="M3 8c3-3.2 6-3.2 9 0s6 3.2 9 0" />
          </svg>
        </span>
        <b>Tidelog</b>
      </div>

      <div class="top-actions">
        <button
          id="ping"
          class="ping"
          :class="pingState"
          type="button"
          :title="pingTitle"
          aria-label="检查 Rust 通道"
          @click="checkPing"
        >
          <i class="dot"></i><span>{{ pingText }}</span>
        </button>
        <span class="local">
          <svg viewBox="0 0 24 24">
            <rect x="5" y="10" width="14" height="10" rx="2" />
            <path d="M8 10V7a4 4 0 0 1 8 0v3" />
          </svg>
          仅本机
        </span>
        <button
          id="theme"
          class="switch"
          role="switch"
          type="button"
          :aria-checked="theme === 'dark'"
          :title="themeTitle"
          @click="toggleTheme"
        >
          <span class="track"></span><span>暗色</span>
        </button>
      </div>
    </header>

    <div class="shell">
      <aside class="sidebar">
        <nav class="nav" aria-label="主导航">
          <span class="nav-label">记录</span>
          <button
            class="nav-item"
            type="button"
            :aria-current="isToday ? 'page' : undefined"
            :disabled="dateBusy"
            @click="returnToday"
          >
            <svg viewBox="0 0 24 24">
              <circle cx="12" cy="12" r="4" />
              <path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" />
            </svg>
            今天
          </button>
          <button class="nav-item" type="button" disabled title="后续轮次">
            <svg viewBox="0 0 24 24">
              <rect x="3" y="5" width="18" height="16" rx="2" />
              <path d="M8 3v4M16 3v4M3 10h18" />
            </svg>
            本周
          </button>
          <button class="nav-item" type="button" disabled title="后续轮次">
            <svg viewBox="0 0 24 24">
              <path d="M10 13a5 5 0 0 0 7.5.5l2-2a5 5 0 0 0-7-7l-1.2 1.2" />
              <path d="M14 11a5 5 0 0 0-7.5-.5l-2 2a5 5 0 0 0 7 7l1.2-1.2" />
            </svg>
            线
          </button>
          <button class="nav-item" type="button" disabled title="后续轮次">
            <svg viewBox="0 0 24 24">
              <circle cx="12" cy="12" r="3" />
              <path d="M19.4 15a1.7 1.7 0 0 0 .3 1.9l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.9-.3 1.7 1.7 0 0 0-1 1.6V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.6 1.7 1.7 0 0 0-1.9.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.9 1.7 1.7 0 0 0-1.6-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.6-1.1 1.7 1.7 0 0 0-.3-1.9l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.9.3H9a1.7 1.7 0 0 0 1-1.6V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.6 1.7 1.7 0 0 0 1.9-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.9V9a1.7 1.7 0 0 0 1.6 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z" />
            </svg>
            设置
          </button>
        </nav>

        <div class="side-note">
          <div class="row">
            <svg viewBox="0 0 24 24">
              <rect x="5" y="10" width="14" height="10" rx="2" />
              <path d="M8 10V7a4 4 0 0 1 8 0v3" />
            </svg>
            数据只在本机
          </div>
          <p>没有账号，也不上传。记录保存在本机数据库。</p>
          <p>界面字体：OPPO Sans 4.0（OPPO）</p>
        </div>
      </aside>

      <main class="content">
        <div class="page">
          <div class="day-row">
            <div class="day">
              <button
                class="date-arrow"
                type="button"
                aria-label="前一天"
                title="前一天"
                :disabled="!canNavigate"
                @click="goPrevious"
              >
                ‹
              </button>
              <div class="day-heading">
                <h1>{{ dateLabel }}</h1>
                <span class="wd">{{ dateMeta }}</span>
                <span v-if="!isToday && !!dateKey" class="backfill-badge">补写</span>
              </div>
              <button
                class="date-arrow"
                type="button"
                aria-label="后一天"
                title="后一天"
                :disabled="!canNavigate || !canGoNext"
                @click="goNext"
              >
                ›
              </button>
              <label class="date-pick" title="选择日期">
                <svg viewBox="0 0 24 24" aria-hidden="true">
                  <rect x="3" y="5" width="18" height="16" rx="2" />
                  <path d="M8 3v4M16 3v4M3 10h18" />
                </svg>
                <input
                  type="date"
                  :value="dateKey"
                  :max="todayKey"
                  :disabled="!dateKey || dateBusy"
                  aria-label="选择日期"
                  @change="onDatePicked"
                />
              </label>
              <button
                v-if="!isToday && !!dateKey"
                class="today-button"
                type="button"
                :disabled="dateBusy"
                @click="returnToday"
              >
                回今天
              </button>
            </div>
            <div class="day-actions">
              <button
                id="rest"
                class="switch"
                role="switch"
                type="button"
                :aria-checked="isRest"
                :disabled="loadState !== 'ready' || dateBusy"
                :title="loadState === 'ready' ? '切换休息日' : '正在读取记录'"
                @click="toggleRest"
              >
                <span class="track"></span>
                <span>{{ isRest ? "休息日" : restLabel }}</span>
              </button>
            </div>
          </div>

          <p v-if="showLateHint" class="late-hint" role="status">
            凌晨记录会写入 {{ dateLabel }}（04:00 前算前一天）。
          </p>

          <p v-if="loadState === 'error'" class="load-error">
            读取记录失败：{{ loadError }}
          </p>

          <p v-if="closeError" class="load-error">
            关闭窗口失败：{{ closeError }}
          </p>

          <section class="card entry">
            <div class="card-head">
              <span class="label">{{ entryLabel }}</span>
              <span class="save-state" :class="saveState" :title="saveError">
                {{ saveLabel }}
              </span>
            </div>
            <div
              ref="bodyEl"
              class="body"
              :class="{ rest: isRest }"
              :contenteditable="loadState === 'ready' && !dateBusy"
              spellcheck="false"
              role="textbox"
              aria-multiline="true"
              aria-label="记录正文"
              @input="onBodyInput"
              @blur="flushSave"
            ></div>
            <p v-if="saveState === 'error'" class="save-error" role="status">
              保存失败：{{ saveError }}。继续编辑会再次尝试保存。
            </p>
            <div class="entry-foot">
              <button class="btn" type="button" disabled title="任务提取在后续轮次">
                提取任务
              </button>
            </div>
          </section>

          <div class="grid">
            <section class="card mood-card">
              <div class="card-head"><span class="label">心情</span></div>
              <div class="mood" role="radiogroup" aria-label="今天的心情">
                <button
                  v-for="(item, index) in moods"
                  :key="item"
                  type="button"
                  role="radio"
                  :aria-checked="mood === index"
                  :disabled="loadState !== 'ready' || dateBusy"
                  @click="pickMood(index)"
                >
                  {{ item }}
                </button>
              </div>
            </section>

            <section class="card plan-card">
              <div class="card-head"><span class="label">计划</span></div>
              <div
                ref="planEl"
                class="plan"
                :contenteditable="loadState === 'ready' && !dateBusy"
                spellcheck="false"
                role="textbox"
                aria-multiline="true"
                aria-label="明天的计划"
                data-placeholder="明天想干点什么（可空）"
                @input="onPlanInput"
                @blur="flushSave"
              ></div>
            </section>

            <section class="card tasks-card">
              <div class="card-head">
                <span class="label">任务条目</span><span class="count">{{ taskCount }} 条</span>
              </div>
            </section>
          </div>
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

.topbar {
  height: 46px;
  flex: none;
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 0 14px;
  background: var(--chrome);
  border-bottom: 1px solid var(--line);
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.45);
}
html[data-theme="dark"] .topbar {
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.05);
}

.brand {
  display: flex;
  align-items: center;
  gap: 9px;
  font-family: var(--font-display);
  font-size: 14px;
  font-weight: 600;
  letter-spacing: -0.01em;
}
.mark {
  width: 28px;
  height: 28px;
  border-radius: 8px;
  display: grid;
  place-items: center;
  background: var(--accent-soft);
  color: var(--accent);
}
.mark svg {
  width: 18px;
  height: 18px;
  stroke: currentColor;
  fill: none;
  stroke-width: 1.8;
  stroke-linecap: round;
}

.top-actions {
  margin-left: auto;
  display: flex;
  align-items: center;
  gap: 14px;
}

.ping {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 24px;
  padding: 0 9px;
  border: 1px solid var(--line-soft);
  border-radius: 999px;
  background: var(--card);
  color: var(--muted);
  font-size: 12px;
  cursor: pointer;
  transition: border-color 0.14s, color 0.14s;
}
.ping:hover {
  color: var(--ink);
  border-color: var(--line);
}
.ping .dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--muted);
}
.ping.ok .dot { background: var(--accent); }
.ping.checking .dot { background: #b7791f; }
.ping.error .dot { background: #b42318; }
html[data-theme="dark"] .ping.checking .dot { background: #f0c36a; }
html[data-theme="dark"] .ping.error .dot { background: #ff8a80; }

.local {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 24px;
  padding: 0 9px;
  border-radius: 999px;
  background: var(--card);
  border: 1px solid var(--line-soft);
  color: var(--muted);
  font-size: 12px;
}
.local svg {
  width: 13px;
  height: 13px;
  stroke: currentColor;
  fill: none;
  stroke-width: 1.7;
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
  font-size: 13px;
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

.shell {
  flex: 1;
  min-height: 0;
  display: grid;
  grid-template-columns: var(--side-width) 1fr;
}

.sidebar {
  min-height: 0;
  padding: 18px 14px 16px;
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
  font-size: 12px;
  color: var(--muted);
  padding: 6px 10px;
  font-weight: 500;
}
.nav-item {
  display: flex;
  align-items: center;
  gap: 10px;
  height: 37px;
  padding: 0 11px;
  border: 0;
  border-radius: var(--r-sm);
  background: none;
  color: var(--muted);
  font-size: 14px;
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

.side-note {
  margin-top: auto;
  padding: 12px;
  background: var(--card);
  border: 1px solid var(--line-soft);
  border-radius: var(--r-md);
  box-shadow: var(--shadow-card);
}
.side-note .row {
  display: flex;
  align-items: center;
  gap: 7px;
  font-size: 12px;
  font-weight: 500;
}
.side-note svg {
  width: 14px;
  height: 14px;
  stroke: var(--accent);
  fill: none;
  stroke-width: 1.7;
}
.side-note p {
  margin: 5px 0 0;
  font-size: 12px;
  color: var(--muted);
  line-height: 1.55;
}

.content {
  min-width: 0;
  min-height: 0;
  overflow: auto;
  scrollbar-gutter: stable;
  background: var(--content);
  padding: 30px 38px 54px;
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
  gap: 18px;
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
  font-size: 13.5px;
  color: var(--muted);
  font-weight: 500;
  white-space: nowrap;
}
.date-arrow,
.date-pick,
.today-button {
  height: 30px;
  border: 1px solid var(--line-soft);
  border-radius: 9px;
  background: var(--card);
  color: var(--muted);
  display: grid;
  place-items: center;
  cursor: pointer;
  transition: color 0.14s var(--ease), border-color 0.14s var(--ease);
}
.date-arrow {
  width: 30px;
  padding: 0;
  font-size: 19px;
  line-height: 1;
  flex: none;
}
.date-pick {
  width: 30px;
  position: relative;
  flex: none;
}
.date-pick svg {
  width: 16px;
  height: 16px;
  stroke: currentColor;
  fill: none;
  stroke-width: 1.7;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.date-pick input {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  opacity: 0;
  border: 0;
  padding: 0;
  cursor: pointer;
}
.date-arrow:hover:not(:disabled),
.date-pick:hover,
.today-button:hover:not(:disabled) {
  color: var(--ink);
  border-color: var(--line);
}
.date-arrow:disabled,
.today-button:disabled {
  opacity: 0.35;
  cursor: not-allowed;
}
.date-pick:focus-within {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}
.today-button {
  padding: 0 10px;
  font-size: 12px;
  white-space: nowrap;
}
.backfill-badge {
  font-size: 12px;
  font-weight: 500;
  color: var(--accent);
  background: var(--accent-soft);
  border-radius: 999px;
  padding: 2px 8px;
  white-space: nowrap;
}
.day-actions {
  margin-left: auto;
  display: flex;
  align-items: center;
  gap: 16px;
}
.late-hint {
  margin: -8px 0 16px;
  padding: 8px 12px;
  border: 1px solid var(--line);
  border-radius: var(--r-sm);
  background: var(--accent-softer);
  color: var(--muted);
  font-size: 12px;
  line-height: 1.6;
}

.load-error {
  margin: -6px 0 16px;
  font-size: 12px;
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
  font-size: 12px;
  font-weight: 500;
  color: var(--muted);
  letter-spacing: 0.02em;
}
.card-head {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 10px;
}
.card-head .count {
  margin-left: auto;
  font-family: var(--font-mono);
  font-size: 12px;
  color: var(--muted);
  background: var(--surface);
  border-radius: 999px;
  padding: 2px 7px;
}
.save-state {
  margin-left: auto;
  font-size: 12px;
  color: var(--muted);
}
.save-state.saving { color: var(--accent); }
.save-state.error { color: #b42318; }
html[data-theme="dark"] .save-state.error { color: #ff8a80; }

.entry { padding: 22px 24px 18px; }
.entry:focus-within {
  border-color: color-mix(in srgb, var(--accent) 45%, var(--line));
  box-shadow: 0 0 0 3px var(--accent-softer), var(--shadow-card);
}
.body {
  margin-top: 2px;
  min-height: 92px;
  outline: none;
  font-size: 17px;
  line-height: 1.9;
  max-width: 62ch;
  transition: color 0.18s ease;
}
.body.rest { color: var(--muted); }
.plan:empty::before {
  content: attr(data-placeholder);
  color: var(--muted);
}
.entry-foot {
  display: flex;
  align-items: center;
  gap: 12px;
  margin-top: 16px;
  padding-top: 14px;
  border-top: 1px solid var(--line-soft);
}
.save-error {
  margin: 10px 0 0;
  font-size: 12px;
  line-height: 1.6;
  color: #b42318;
}
html[data-theme="dark"] .save-error { color: #ff8a80; }
.btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  height: 38px;
  padding: 0 15px;
  border: 0;
  border-radius: var(--r-btn);
  background: var(--accent);
  color: var(--accent-ink);
  font-size: 13.5px;
  font-weight: 600;
  cursor: pointer;
  box-shadow: 0 1px 1px rgba(0, 0, 0, 0.08);
  transition: transform 0.14s var(--ease), background-color 0.14s var(--ease);
}
.btn:disabled {
  background: var(--surface);
  color: var(--muted);
  cursor: not-allowed;
  box-shadow: none;
}
.btn:not(:disabled):hover {
  background: color-mix(in srgb, var(--accent) 86%, var(--ink));
  transform: translateY(-1px);
}
.btn:not(:disabled):active { transform: translateY(1px) scale(0.985); }

.grid {
  display: grid;
  grid-template-columns: repeat(12, 1fr);
  gap: 16px;
  margin-top: 16px;
}
.mood-card { grid-column: span 7; padding: 18px 20px 20px; }
.plan-card { grid-column: span 5; padding: 18px 20px 20px; }
.tasks-card { grid-column: span 12; padding: 18px 20px 20px; }

.mood {
  display: grid;
  grid-template-columns: repeat(5, 1fr);
  gap: 5px;
  margin-top: 8px;
  padding: 4px;
  border-radius: 12px;
  background: var(--surface);
}
.mood button {
  height: 34px;
  border: 0;
  border-radius: 9px;
  background: transparent;
  color: var(--muted);
  font-size: 13px;
  font-weight: 500;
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

.plan {
  min-height: 58px;
  outline: none;
  font-size: 14.5px;
  line-height: 1.7;
  color: var(--muted);
}
.plan:focus { color: var(--ink); }
.plan-card:focus-within {
  border-color: color-mix(in srgb, var(--accent) 45%, var(--line));
  box-shadow: 0 0 0 3px var(--accent-softer), var(--shadow-card);
}

@media (max-width: 850px) {
  .mood-card,
  .plan-card { grid-column: span 12; }
}
@media (max-width: 900px) {
  .shell { grid-template-columns: 204px 1fr; }
  .content { padding: 26px 26px 46px; }
  .day h1 { font-size: 33px; }
}
@media (max-width: 760px) {
  .topbar { height: 52px; padding: 0 14px; gap: 8px; }
  .brand b { font-size: 14px; }
  .local { display: none; }
  .shell { display: block; position: relative; }
  .sidebar {
    position: fixed;
    left: 0;
    right: 0;
    bottom: 0;
    z-index: 20;
    height: 64px;
    padding: 6px 8px calc(6px + env(safe-area-inset-bottom));
    flex-direction: row;
    align-items: center;
    border-right: 0;
    border-top: 1px solid var(--line);
    background: color-mix(in srgb, var(--window) 88%, transparent);
    -webkit-backdrop-filter: blur(24px);
    backdrop-filter: blur(24px);
  }
  .nav {
    flex-direction: row;
    flex: 1;
    justify-content: space-around;
    gap: 0;
  }
  .nav-label,
  .side-note { display: none; }
  .nav-item {
    height: 52px;
    flex-direction: column;
    justify-content: center;
    gap: 3px;
    padding: 0 12px;
    font-size: 11.5px;
    border-radius: 10px;
  }
  .nav-item svg { width: 20px; height: 20px; }
  .content {
    height: calc(100dvh - 52px);
    padding: 20px 18px 92px;
  }
  .day-row { flex-wrap: wrap; gap: 12px; }
  .day h1 { font-size: 31px; }
  .day-actions { margin-left: 0; width: 100%; padding-bottom: 0; }
  .entry { padding: 18px 18px 16px; }
  .body { font-size: 16px; min-height: 80px; }
  .mood-card,
  .plan-card,
  .tasks-card { padding: 16px 16px 18px; }
  .mood button { height: 38px; font-size: 12.5px; }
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