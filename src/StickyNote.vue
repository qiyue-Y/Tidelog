<script setup lang="ts">
import { nextTick, onBeforeUnmount, onMounted, ref } from "vue";
import {
  emit as emitTauri,
  listen,
  type UnlistenFn,
} from "@tauri-apps/api/event";
import { currentMonitor, getCurrentWindow } from "@tauri-apps/api/window";
import { getLogicalDate } from "./api/entries";
import { getPlan, setPlanItemDone, type PlanItem } from "./api/plan";
import { getSettings } from "./api/settings";
import {
  getStickyNote,
  openMainWindow,
  saveStickyPosition,
  setStickyCollapsed,
  type StickyEdge,
} from "./api/sticky";
import {
  resolveTheme,
  resolveThemePreference,
  THEME_KEY,
  type Theme,
  type ThemePreference,
} from "./lib/theme";

const params = new URLSearchParams(window.location.search);
const darkQuery = window.matchMedia("(prefers-color-scheme: dark)");
const weekdays = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"];
const AUTO_COLLAPSE_EDGE = 64;

function parseEdge(value: string | null): StickyEdge {
  if (value === "left" || value === "top") return value;
  return "right";
}

const edge = ref<StickyEdge>(parseEdge(params.get("edge")));
const collapsed = ref(true);
const switching = ref(false);
const leaving = ref(false);
const entering = ref(false);
const hovering = ref(false);
const loading = ref(true);
const loadError = ref("");
const planError = ref("");
const items = ref<PlanItem[]>([]);
const dateKey = ref("");
const dateLabel = ref("—");
const busy = ref(false);

let themePreference: ThemePreference = "system";
let collapseTimer: number | null = null;
let boundaryTimer: number | null = null;
let saveTimer: number | null = null;
let unlistenPlan: UnlistenFn | null = null;
let unlistenTheme: UnlistenFn | null = null;
let unlistenMoved: UnlistenFn | null = null;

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

function formatDate(key: string): string {
  const [year, month, day] = key.split("-").map(Number);
  if (!year || !month || !day) return "—";
  const date = new Date(year, month - 1, day);
  return `${month} 月 ${day} 日 · ${weekdays[date.getDay()] ?? ""}`;
}

function applyTheme(next: Theme) {
  document.documentElement.dataset.theme = next;
}

async function loadTheme() {
  try {
    const settings = await getSettings();
    themePreference = resolveThemePreference(
      settings.theme,
      localStorage.getItem(THEME_KEY),
    );
    applyTheme(resolveTheme(themePreference, darkQuery.matches));
  } catch {
    themePreference = "system";
    applyTheme(resolveTheme("system", darkQuery.matches));
  }
}

function handleSystemThemeChange() {
  if (themePreference === "system") {
    applyTheme(darkQuery.matches ? "dark" : "light");
  }
}

async function loadPlan(showLoading = false) {
  if (showLoading) loading.value = true;
  loadError.value = "";
  try {
    const logical = await getLogicalDate();
    dateKey.value = logical.date;
    dateLabel.value = formatDate(logical.date);
    items.value = await getPlan(logical.date);
  } catch (error) {
    loadError.value = errorMessage(error);
  } finally {
    loading.value = false;
  }
}

async function reloadItems() {
  if (!dateKey.value) return;
  try {
    items.value = await getPlan(dateKey.value);
    planError.value = "";
  } catch (error) {
    planError.value = `读取失败：${errorMessage(error)}`;
  }
}

async function toggleItem(item: PlanItem) {
  if (busy.value) return;
  busy.value = true;
  planError.value = "";
  try {
    const updated = await setPlanItemDone(item.id, !item.done);
    items.value = items.value.map((entry) =>
      entry.id === updated.id ? updated : entry,
    );
    void emitTauri("plan-updated", {
      date: dateKey.value,
      source: "sticky",
    }).catch(() => undefined);
  } catch (error) {
    planError.value = `同步失败：${errorMessage(error)}`;
  } finally {
    busy.value = false;
  }
}

async function openMain() {
  try {
    await openMainWindow();
  } catch (error) {
    planError.value = `打开主窗口失败：${errorMessage(error)}`;
  }
}

function clearCollapseTimer() {
  if (collapseTimer !== null) {
    window.clearTimeout(collapseTimer);
    collapseTimer = null;
  }
}

async function nearSupportedEdge(): Promise<boolean> {
  try {
    const appWindow = getCurrentWindow();
    const [position, size, monitor] = await Promise.all([
      appWindow.outerPosition(),
      appWindow.outerSize(),
      currentMonitor(),
    ]);
    if (!monitor) return true;
    const left = monitor.workArea.position.x;
    const top = monitor.workArea.position.y;
    const right = left + monitor.workArea.size.width;
    const gaps = [
      right - (position.x + size.width),
      position.x - left,
      position.y - top,
    ];
    return Math.min(...gaps) <= AUTO_COLLAPSE_EDGE * monitor.scaleFactor;
  } catch {
    return true;
  }
}

function scheduleCollapse(delay = 650) {
  clearCollapseTimer();
  if (collapsed.value || switching.value) return;
  collapseTimer = window.setTimeout(() => {
    collapseTimer = null;
    if (hovering.value) return;
    void (async () => {
      if (await nearSupportedEdge() && !hovering.value) {
        void collapse();
      }
    })();
  }, delay);
}

function wait(ms: number) {
  return new Promise<void>((resolve) => window.setTimeout(resolve, ms));
}

async function collapse() {
  if (collapsed.value || switching.value) return;
  clearCollapseTimer();
  leaving.value = true;
  await wait(160);
  if (!leaving.value) return;
  if (hovering.value) {
    leaving.value = false;
    return;
  }

  switching.value = true;
  leaving.value = false;
  try {
    edge.value = await setStickyCollapsed(true);
    collapsed.value = true;
  } catch (error) {
    planError.value = `收起失败：${errorMessage(error)}`;
    collapsed.value = false;
  } finally {
    await nextTick();
    requestAnimationFrame(() => {
      switching.value = false;
    });
  }
}

async function expand() {
  if (!collapsed.value || switching.value) return;
  switching.value = true;
  try {
    edge.value = await setStickyCollapsed(false);
    collapsed.value = false;
    entering.value = true;
    await nextTick();
    requestAnimationFrame(() => {
      requestAnimationFrame(() => {
        entering.value = false;
        switching.value = false;
      });
    });
  } catch (error) {
    planError.value = `展开失败：${errorMessage(error)}`;
    collapsed.value = true;
    switching.value = false;
  }
}

function onEnter() {
  hovering.value = true;
  clearCollapseTimer();
  if (collapsed.value) void expand();
}

function onLeave() {
  hovering.value = false;
  if (!collapsed.value) scheduleCollapse();
}

function scheduleBoundary() {
  if (boundaryTimer !== null) window.clearTimeout(boundaryTimer);
  const now = new Date();
  const next = new Date(now);
  next.setHours(4, 0, 0, 0);
  if (next <= now) next.setDate(next.getDate() + 1);
  boundaryTimer = window.setTimeout(() => {
    boundaryTimer = null;
    void loadPlan();
    scheduleBoundary();
  }, next.getTime() - now.getTime() + 1000);
}

async function setupEvents() {
  try {
    const state = await getStickyNote();
    if (state.edge === "left" || state.edge === "top" || state.edge === "right") {
      edge.value = state.edge;
    }
  } catch {
    // 查询失败时保留 URL 里的 edge，不阻塞任务加载。
  }

  try {
    unlistenPlan = await listen<{ date: string; source: string }>(
      "plan-updated",
      (event) => {
        if (event.payload.source === "sticky") return;
        if (event.payload.date !== dateKey.value) return;
        void reloadItems();
      },
    );
    unlistenTheme = await listen<{ theme: Theme }>(
      "theme-changed",
      (event) => {
        if (event.payload.theme !== "light" && event.payload.theme !== "dark") {
          return;
        }
        themePreference = event.payload.theme;
        applyTheme(event.payload.theme);
      },
    );
    unlistenMoved = await getCurrentWindow().onMoved(() => {
      if (collapsed.value || switching.value || leaving.value) return;
      if (saveTimer !== null) window.clearTimeout(saveTimer);
      saveTimer = window.setTimeout(() => {
        saveTimer = null;
        void saveStickyPosition().catch(() => undefined);
      }, 400);
    });
  } catch (error) {
    planError.value = `事件监听失败：${errorMessage(error)}`;
  }
}

onMounted(() => {
  applyTheme(resolveTheme("system", darkQuery.matches));
  darkQuery.addEventListener("change", handleSystemThemeChange);
  void loadTheme();
  void loadPlan(true);
  void setupEvents();
  scheduleBoundary();
});

onBeforeUnmount(() => {
  darkQuery.removeEventListener("change", handleSystemThemeChange);
  unlistenPlan?.();
  unlistenTheme?.();
  unlistenMoved?.();
  clearCollapseTimer();
  if (boundaryTimer !== null) window.clearTimeout(boundaryTimer);
  if (saveTimer !== null) window.clearTimeout(saveTimer);
});
</script>

<template>
  <div
    class="sticky-root"
    :class="[`edge-${edge}`, { collapsed, switching, leaving, entering }]"
    @mouseenter="onEnter"
    @mouseleave="onLeave"
  >
    <div class="card">
      <template v-if="!collapsed">
        <header class="head" data-tauri-drag-region>
          <span class="grip" aria-hidden="true">
            <i></i><i></i><i></i>
          </span>
          <span class="date">{{ dateLabel }}</span>
          <div class="actions">
            <button
              class="icon-button"
              type="button"
              aria-label="打开 Tidelog"
              title="打开 Tidelog"
              @click.stop="openMain"
            >
              <svg viewBox="0 0 24 24" aria-hidden="true">
                <path d="M14 5h5v5" />
                <path d="M19 5l-8 8" />
                <path d="M19 14v4a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1h4" />
              </svg>
            </button>
          </div>
        </header>

        <div class="body">
          <p v-if="loading" class="hint">读取中…</p>
          <div v-else-if="loadError" class="hint error">
            <span>读取失败：{{ loadError }}</span>
            <button type="button" class="text-button" @click="loadPlan(true)">
              重试
            </button>
          </div>
          <p v-else-if="items.length === 0" class="hint">
            今天还没有任务
          </p>
          <div v-else class="list" role="list">
            <div
              v-for="item in items"
              :key="item.id"
              class="item"
              :class="{ done: item.done, carried: item.carried }"
              role="listitem"
            >
              <button
                class="check"
                type="button"
                role="checkbox"
                :aria-checked="item.done"
                :aria-label="item.text"
                :disabled="busy"
                @click="toggleItem(item)"
              >
                <svg v-if="item.done" viewBox="0 0 24 24" aria-hidden="true">
                  <path d="M5 12l4 4 10-10" />
                </svg>
              </button>
              <span class="text">{{ item.text }}</span>
            </div>
          </div>
          <p v-if="planError" class="hint error" role="status">{{ planError }}</p>
        </div>
      </template>

      <button
        v-else
        class="tab"
        type="button"
        aria-label="展开 TideLog 便签"
        title="展开 TideLog 便签"
        @click.stop="expand"
      >
        <span class="tab-label">TideLog</span>
      </button>
    </div>
  </div>
</template>

<style>
html[data-window="sticky"],
html[data-window="sticky"] body,
html[data-window="sticky"] #app {
  background: transparent;
}
</style>

<style scoped>
.sticky-root {
  position: relative;
  width: 100vw;
  height: 100vh;
  overflow: hidden;
  font-family: var(--font-ui);
  color: var(--ink);
  user-select: none;
}
.card {
  position: absolute;
  top: 12px;
  right: 12px;
  bottom: 12px;
  left: 12px;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--card);
  border: 1px solid var(--line);
  border-radius: var(--r-lg);
  transition: transform 0.16s var(--ease), opacity 0.16s var(--ease);
}
.sticky-root.leaving .card,
.sticky-root.entering .card {
  opacity: 0;
}
.sticky-root.edge-right.leaving .card,
.sticky-root.edge-right.entering .card {
  transform: translateX(24px);
}
.sticky-root.edge-left.leaving .card,
.sticky-root.edge-left.entering .card {
  transform: translateX(-24px);
}
.sticky-root.edge-top.leaving .card,
.sticky-root.edge-top.entering .card {
  transform: translateY(-24px);
}
.sticky-root.switching {
  opacity: 0;
}
.sticky-root.collapsed.edge-right .card {
  top: 12px;
  right: 0;
  bottom: auto;
  left: auto;
  width: 28px;
  height: 96px;
  border-radius: 10px 0 0 10px;
}
.sticky-root.collapsed.edge-left .card {
  top: 12px;
  right: auto;
  bottom: auto;
  left: 0;
  width: 28px;
  height: 96px;
  border-radius: 0 10px 10px 0;
}
.sticky-root.collapsed.edge-top .card {
  top: 0;
  right: 0;
  bottom: auto;
  left: 0;
  width: auto;
  height: 28px;
  border-radius: 0 0 10px 10px;
}
.head {
  flex: none;
  height: 44px;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 0 10px 0 14px;
  border-bottom: 1px solid var(--line-soft);
  cursor: grab;
}
.head:active {
  cursor: grabbing;
}
.grip {
  display: flex;
  flex-direction: column;
  gap: 2px;
  pointer-events: none;
}
.grip i {
  display: block;
  width: 3px;
  height: 3px;
  border-radius: 50%;
  background: var(--muted);
  opacity: 0.6;
}
.date {
  flex: 1;
  min-width: 0;
  color: var(--muted);
  font-size: var(--text-small);
  white-space: nowrap;
  pointer-events: none;
}
.actions {
  display: flex;
  align-items: center;
  gap: 2px;
}
.icon-button {
  width: 26px;
  height: 26px;
  display: grid;
  place-items: center;
  padding: 0;
  border: 0;
  border-radius: 7px;
  background: transparent;
  color: var(--muted);
  cursor: pointer;
}
.icon-button:hover {
  background: var(--accent-softer);
  color: var(--ink);
}
.icon-button:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 1px;
}
.icon-button svg {
  width: 16px;
  height: 16px;
  fill: none;
  stroke: currentColor;
  stroke-width: 1.8;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.body {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 8px 14px 14px;
  scrollbar-width: thin;
}
.hint {
  margin: 12px 2px;
  color: var(--muted);
  font-size: var(--text-small);
  line-height: 1.6;
  overflow-wrap: anywhere;
}
.hint.error {
  color: #b42318;
}
html[data-theme="dark"] .hint.error {
  color: #ff8a80;
}
.text-button {
  margin-left: 6px;
  padding: 0;
  border: 0;
  background: none;
  color: var(--accent);
  font: inherit;
  cursor: pointer;
}
.list {
  display: flex;
  flex-direction: column;
}
.item {
  display: flex;
  align-items: center;
  gap: 10px;
  min-height: 42px;
  margin: 0 -6px;
  padding: 0 6px;
  border-bottom: 1px solid var(--line-soft);
  border-radius: 8px;
}
.item:last-child {
  border-bottom: 0;
}
.item:hover {
  background: color-mix(in srgb, var(--ink) 3%, transparent);
}
.check {
  width: 18px;
  height: 18px;
  flex: none;
  display: grid;
  place-items: center;
  padding: 0;
  border: 1.5px solid var(--line);
  border-radius: 6px;
  background: transparent;
  color: var(--accent-ink);
  cursor: pointer;
}
.check:hover:not(:disabled) {
  border-color: var(--accent);
}
.check[aria-checked="true"] {
  background: var(--accent);
  border-color: var(--accent);
}
.check:disabled {
  cursor: not-allowed;
  opacity: 0.6;
}
.check svg {
  width: 12px;
  height: 12px;
  stroke: currentColor;
  fill: none;
  stroke-width: 2.4;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.text {
  flex: 1;
  min-width: 0;
  color: var(--accent);
  font-size: 16px;
  line-height: 1.5;
  overflow-wrap: anywhere;
}
.item.carried .text {
  color: var(--ink);
}
.item.done .text {
  color: var(--muted);
  text-decoration: line-through;
  text-decoration-thickness: 1px;
}
.tab {
  width: 100%;
  height: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--muted);
  cursor: pointer;
}
.tab:hover {
  background: var(--accent-softer);
  color: var(--ink);
}
.tab:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: -2px;
}
.tab-label {
  font-family: var(--font-display);
  font-size: 13px;
  font-weight: 600;
  letter-spacing: 0.08em;
  writing-mode: vertical-rl;
  text-orientation: mixed;
}
.edge-top .tab-label {
  letter-spacing: 0.04em;
  writing-mode: horizontal-tb;
  text-orientation: mixed;
}
@media (prefers-reduced-motion: reduce) {
  .card {
    transition: none;
  }
}
</style>
