<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from "vue";
import { getLogicalDate } from "../api/entries";
import {
  getWeek,
  type WeekDay,
  type WeekTask,
  type WeekView,
} from "../api/week";
import {
  addMention,
  assignTaskThread,
  createThread,
  listThreads,
  type ThreadCard,
  type ThreadKind,
} from "../api/threads";
import { shiftDate } from "../lib/date";

type LoadState = "loading" | "ready" | "error";

const MOODS = ["很低", "偏低", "一般", "不错", "很好"] as const;
const WEEKDAYS = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"];
const KINDS: Array<{ value: ThreadKind; label: string }> = [
  { value: "event", label: "事件" },
  { value: "issue", label: "问题" },
];

const week = ref<WeekView | null>(null);
const weekStart = ref("");
const currentWeekStart = ref("");
const loadState = ref<LoadState>("loading");
const loadError = ref("");
const threads = ref<ThreadCard[]>([]);

const selectedTaskId = ref<string | null>(null);
const actionBusy = ref(false);
const actionError = ref("");

const newThreadName = ref("");
const newThreadKind = ref<ThreadKind>("event");
const newThreadBusy = ref(false);
const newThreadError = ref("");

const expandedOrigin = ref(false);
const pendingQuote = ref<{ entryId: string; date: string; quote: string } | null>(
  null,
);
const pickingThreadForQuote = ref(false);
const mentionBusy = ref(false);
const mentionError = ref("");
const quoteBar = ref<HTMLElement | null>(null);
const weekPage = ref<HTMLElement | null>(null);
let quoteRange: Range | null = null;
let observer: ResizeObserver | undefined;

let loadToken = 0;

const isCurrentWeek = computed(
  () => !!weekStart.value && weekStart.value === currentWeekStart.value,
);
const navDisabled = computed(() => loadState.value !== "ready" || !week.value);
const canGoNext = computed(
  () =>
    !!week.value &&
    !isCurrentWeek.value &&
    weekStart.value < currentWeekStart.value,
);
const weekLabel = computed(() => {
  if (!week.value) return "周复盘";
  return `${formatMonthDay(week.value.weekStart)} – ${formatMonthDay(week.value.weekEnd)}`;
});
const weekMeta = computed(() => {
  if (!week.value) return "";
  const startYear = week.value.weekStart.slice(0, 4);
  const endYear = week.value.weekEnd.slice(0, 4);
  return startYear === endYear ? startYear : `${startYear}–${endYear}`;
});
const tasks = computed<WeekTask[]>(
  () => week.value?.days.flatMap((day) => day.tasks) ?? [],
);
const originDays = computed<WeekDay[]>(
  () => week.value?.days.filter((day) => day.state !== "future") ?? [],
);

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

function parseParts(date: string): [number, number, number] | null {
  const [year, month, day] = date.split("-").map(Number);
  if (!year || !month || !day) return null;
  return [year, month, day];
}

function formatMonthDay(date: string): string {
  const parts = parseParts(date);
  if (!parts) return date;
  return `${parts[1]} 月 ${parts[2]} 日`;
}

function shortDate(date: string): string {
  const parts = parseParts(date);
  if (!parts) return date;
  return `${String(parts[1]).padStart(2, "0")}/${String(parts[2]).padStart(2, "0")}`;
}

function weekdayLabel(date: string): string {
  const parts = parseParts(date);
  if (!parts) return "";
  const dayIndex = (new Date(parts[0], parts[1] - 1, parts[2]).getDay() + 6) % 7;
  return WEEKDAYS[dayIndex] ?? "";
}

function dayLabel(date: string): string {
  return `${formatMonthDay(date)} · ${weekdayLabel(date)}`;
}

function kindLabel(kind: string): string {
  return kind === "issue" ? "问题" : "事件";
}

function threadName(id: string | null): string {
  if (!id) return "";
  return threads.value.find((thread) => thread.id === id)?.name ?? "未找到的线";
}

function quotePreview(text: string): string {
  const chars = Array.from(text);
  if (chars.length <= 26) return text;
  return `${chars.slice(0, 26).join("")}…`;
}

function clearSelection() {
  window.getSelection()?.removeAllRanges();
}

function resetInteraction() {
  selectedTaskId.value = null;
  actionError.value = "";
  newThreadError.value = "";
  expandedOrigin.value = false;
  clearPendingQuote();
}

async function loadWeek(start: string) {
  const token = ++loadToken;
  loadState.value = "loading";
  loadError.value = "";
  week.value = null;
  resetInteraction();
  try {
    const [view, threadList] = await Promise.all([
      getWeek(start),
      listThreads("active"),
    ]);
    if (token !== loadToken) return;
    week.value = view;
    weekStart.value = view.weekStart;
    threads.value = threadList;
    loadState.value = "ready";
  } catch (error) {
    if (token !== loadToken) return;
    loadState.value = "error";
    loadError.value = errorMessage(error);
  }
}

async function init() {
  try {
    const logical = await getLogicalDate();
    currentWeekStart.value = logical.weekStart;
    await loadWeek(logical.weekStart);
  } catch (error) {
    loadState.value = "error";
    loadError.value = errorMessage(error);
  }
}

async function refreshWeek() {
  const start = weekStart.value;
  if (!start) return;
  const token = loadToken;
  const view = await getWeek(start);
  if (token === loadToken) {
    week.value = view;
  }
}

function goPrevious() {
  if (navDisabled.value || !weekStart.value) return;
  void loadWeek(shiftDate(weekStart.value, -7));
}

function goNext() {
  if (navDisabled.value || !canGoNext.value) return;
  void loadWeek(shiftDate(weekStart.value, 7));
}

function goCurrent() {
  if (navDisabled.value || !currentWeekStart.value || isCurrentWeek.value) {
    return;
  }
  void loadWeek(currentWeekStart.value);
}

function selectTask(task: WeekTask) {
  if (actionBusy.value) return;
  actionError.value = "";
  selectedTaskId.value = selectedTaskId.value === task.id ? null : task.id;
}

async function assignTo(threadId: string | null) {
  if (actionBusy.value) return;
  if (!selectedTaskId.value) {
    actionError.value = "先点一条任务，再点一条线。";
    return;
  }
  actionBusy.value = true;
  actionError.value = "";
  try {
    await assignTaskThread(selectedTaskId.value, threadId);
    selectedTaskId.value = null;
    await refreshWeek();
  } catch (error) {
    actionError.value = `归线失败：${errorMessage(error)}`;
  } finally {
    actionBusy.value = false;
  }
}

async function submitNewThread() {
  const name = newThreadName.value.trim();
  if (!name) {
    newThreadError.value = "请输入线名称";
    return;
  }
  if (newThreadBusy.value) return;
  newThreadBusy.value = true;
  newThreadError.value = "";
  try {
    const created = await createThread(name, newThreadKind.value);
    threads.value = [...threads.value, created];
    newThreadName.value = "";
  } catch (error) {
    newThreadError.value = `新建线失败：${errorMessage(error)}`;
  } finally {
    newThreadBusy.value = false;
  }
}

function onNewThreadKeydown(event: KeyboardEvent) {
  if (event.isComposing || event.key !== "Enter") return;
  event.preventDefault();
  void submitNewThread();
}

function toggleOrigin() {
  expandedOrigin.value = !expandedOrigin.value;
  clearPendingQuote();
}

function clearPendingQuote() {
  resetQuote();
  clearSelection();
}

function resetQuote() {
  quoteRange = null;
  pendingQuote.value = null;
  pickingThreadForQuote.value = false;
  mentionError.value = "";
}

async function confirmMention(threadId: string) {
  const selected = pendingQuote.value;
  if (!selected || mentionBusy.value) return;
  mentionBusy.value = true;
  mentionError.value = "";
  try {
    await addMention(threadId, selected.entryId, selected.quote);
    if (pendingQuote.value !== selected) return;
    await refreshWeek();
    if (pendingQuote.value === selected) clearPendingQuote();
  } catch (error) {
    if (pendingQuote.value === selected) {
      mentionError.value = `挂线失败：${errorMessage(error)}`;
    }
  } finally {
    mentionBusy.value = false;
  }
}

// 锚定原文而不是鼠标坐标。视口外暂时隐藏，滚回时仍是同一处引用。
function positionQuote() {
  const bar = quoteBar.value;
  if (!quoteRange || !bar) return;
  const rect = quoteRange.getBoundingClientRect();
  if (rect.bottom <= 0 || rect.top >= window.innerHeight || !rect.height) {
    bar.style.visibility = "hidden";
    return;
  }
  const gap = 8;
  const above = rect.top;
  const below = window.innerHeight - rect.bottom;
  const up = above > below;
  // 超长选区占满屏幕时贴边，在浮层内部滚动。
  const height = Math.max(96, Math.max(above, below) - 2 * gap);
  bar.style.maxHeight = `${height}px`;
  const top = up ? Math.max(gap + height, rect.top - gap)
    : Math.min(rect.bottom + gap, window.innerHeight - height - gap);
  const left = Math.min(rect.left, window.innerWidth - bar.offsetWidth - gap);
  bar.style.left = `${Math.max(gap, left)}px`;
  bar.style.top = `${top}px`;
  bar.style.transform = up ? "translateY(-100%)" : "none";
  bar.style.visibility = "visible";
}

function onSelectionChange() {
  if (!expandedOrigin.value || mentionBusy.value) return;
  const selection = window.getSelection();
  if (!selection || selection.isCollapsed || selection.rangeCount !== 1) {
    if (!quoteBar.value?.contains(document.activeElement)) resetQuote();
    return;
  }
  const range = selection.getRangeAt(0);
  const node = range.commonAncestorContainer;
  const element = node instanceof Element ? node : node.parentElement;
  const host = element?.closest<HTMLElement>(".week-origin .origin-body[data-entry-id]");
  const quote = range.toString().trim();
  if (!host?.dataset.entryId || !host.dataset.date || !quote) {
    resetQuote();
    return;
  }
  quoteRange = range.cloneRange();
  pendingQuote.value = { entryId: host.dataset.entryId, date: host.dataset.date, quote };
  pickingThreadForQuote.value = false;
  mentionError.value = "";
  void nextTick(positionQuote);
}

onMounted(() => {
  document.addEventListener("selectionchange", onSelectionChange);
  document.addEventListener("scroll", positionQuote, true);
  window.addEventListener("resize", positionQuote);
  observer = new ResizeObserver(positionQuote);
  if (weekPage.value) observer.observe(weekPage.value);
  void init();
});

onBeforeUnmount(() => {
  document.removeEventListener("selectionchange", onSelectionChange);
  document.removeEventListener("scroll", positionQuote, true);
  window.removeEventListener("resize", positionQuote);
  observer?.disconnect();
});
</script>

<template>
  <div ref="weekPage" class="week-page">
    <div class="week-head">
      <button
        class="icon-button"
        type="button"
        aria-label="前一周"
        title="前一周"
        :disabled="navDisabled"
        @click="goPrevious"
      >
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <path d="M15 6l-6 6 6 6" />
        </svg>
      </button>
      <div class="week-heading">
        <h1>{{ weekLabel }}</h1>
        <span class="wd">{{ weekMeta }}</span>
      </div>
      <button
        class="icon-button"
        type="button"
        aria-label="后一周"
        title="后一周"
        :disabled="navDisabled || !canGoNext"
        @click="goNext"
      >
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <path d="M9 6l6 6-6 6" />
        </svg>
      </button>
      <button
        v-if="!!weekStart && !isCurrentWeek"
        class="icon-button"
        type="button"
        aria-label="回到本周"
        title="回到本周"
        :disabled="navDisabled"
        @click="goCurrent"
      >
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <path d="M9 14l-4-4 4-4" />
          <path d="M5 10h9a5 5 0 0 1 0 10h-3" />
        </svg>
      </button>
      <span
        v-if="isCurrentWeek && loadState === 'ready'"
        class="week-badge"
      >
        本周尚未结束
      </span>
    </div>

    <p v-if="loadState === 'error'" class="week-error">
      读取周复盘失败：{{ loadError }}
    </p>
    <p v-else-if="loadState === 'loading'" class="week-loading">
      正在读取这一周…
    </p>

    <template v-if="week">
      <section class="card week-card">
        <div class="card-head"><span class="label">本周做了什么</span></div>
        <p class="placeholder">本周摘要将在接入 AI 后提供。</p>
      </section>

      <section class="card week-card">
        <div class="card-head"><span class="label">本周动过的线</span></div>
        <div v-if="week.threads.length === 0" class="empty-text">
          本周还没有动过的线。
        </div>
        <div v-else class="week-threads" role="list">
          <div
            v-for="thread in week.threads"
            :key="thread.id"
            class="week-thread-row"
            role="listitem"
          >
            <span class="thread-name">{{ thread.name }}</span>
            <span class="thread-kind">{{ kindLabel(thread.kind) }}</span>
            <span class="thread-stat">
              本周 {{ thread.mentionCount }} 次 · 最近 {{ shortDate(thread.lastDate) }}
            </span>
          </div>
        </div>

        <div class="week-divider"></div>

        <div class="card-head assign-head">
          <span class="label">归线</span>
          <span class="assign-hint">先点一条任务，再点一条线。</span>
        </div>
        <div class="assign-grid">
          <div class="assign-col">
            <div class="col-label">本周任务</div>
            <div v-if="tasks.length === 0" class="empty-text">
              本周还没有任务条目。
            </div>
            <div v-else class="assign-tasks" role="list">
              <div
                v-for="task in tasks"
                :key="task.id"
                class="assign-task-row"
                role="listitem"
              >
                <button
                  class="assign-task"
                  :class="{ selected: selectedTaskId === task.id }"
                  type="button"
                  :aria-pressed="selectedTaskId === task.id"
                  :disabled="actionBusy"
                  @click="selectTask(task)"
                >
                  <span class="task-date">{{ shortDate(task.date) }}</span>
                  <span class="task-detail">
                    <span class="task-text">{{ task.text }}</span>
                    <span v-if="task.stale" class="task-stale">原文已修改</span>
                    <span v-if="task.threadId" class="task-thread">
                      → {{ threadName(task.threadId) }}
                    </span>
                  </span>
                </button>
              </div>
            </div>
          </div>

          <div class="assign-col">
            <div class="col-label">主题线</div>
            <div class="thread-picker" role="list">
              <button
                v-for="thread in threads"
                :key="thread.id"
                class="thread-option"
                type="button"
                :disabled="actionBusy"
                @click="assignTo(thread.id)"
              >
                <span class="thread-name">{{ thread.name }}</span>
                <span class="thread-kind">{{ kindLabel(thread.kind) }}</span>
              </button>
              <button
                class="thread-option none"
                type="button"
                :disabled="actionBusy"
                @click="assignTo(null)"
              >
                <span class="thread-name">不归类</span>
              </button>
            </div>
            <div v-if="threads.length === 0" class="empty-text">
              还没有线，先在下面新建一条。
            </div>
            <div class="new-thread">
              <input
                v-model="newThreadName"
                class="new-thread-input"
                type="text"
                maxlength="40"
                placeholder="新建线名称"
                :disabled="newThreadBusy"
                @keydown="onNewThreadKeydown"
              />
              <div class="kind-seg" role="radiogroup" aria-label="线类型">
                <button
                  v-for="kind in KINDS"
                  :key="kind.value"
                  type="button"
                  role="radio"
                  :aria-checked="newThreadKind === kind.value"
                  :disabled="newThreadBusy"
                  @click="newThreadKind = kind.value"
                >
                  {{ kind.label }}
                </button>
              </div>
              <button
                class="mini-add"
                type="button"
                :disabled="newThreadBusy"
                @click="submitNewThread"
              >
                添加
              </button>
            </div>
            <p v-if="newThreadError" class="inline-error" role="status">
              {{ newThreadError }}
            </p>
          </div>
        </div>
        <p v-if="actionError" class="inline-error" role="status">
          {{ actionError }}
        </p>
      </section>

      <section v-if="week.repeatedWords.length > 0" class="card week-card">
        <div class="card-head"><span class="label">反复出现的词</span></div>
        <ul class="word-list">
          <li
            v-for="item in week.repeatedWords"
            :key="item.word"
            class="word-row"
          >
            <span class="word-text">{{ item.word }}</span>
            <span class="word-count">{{ item.count }} 次</span>
            <span class="word-dates">
              （{{ item.dates.map(shortDate).join("、") }}）
            </span>
          </li>
        </ul>
      </section>

      <section class="card week-card">
        <div class="card-head origin-head">
          <span class="label">原文</span>
          <button
            class="toggle-button"
            type="button"
            :aria-expanded="expandedOrigin"
            @click="toggleOrigin"
          >
            {{ expandedOrigin ? "收起" : "展开" }}
          </button>
        </div>

        <div v-if="expandedOrigin" class="week-origin">
          <div v-if="pendingQuote" ref="quoteBar" class="quote-bar" @mousedown.prevent>
            <span class="quote-label">
              {{ shortDate(pendingQuote.date) }} 已选：「{{ quotePreview(pendingQuote.quote) }}」
            </span>
            <template v-if="!pickingThreadForQuote">
              <button
                class="link-button"
                type="button"
                @click="pickingThreadForQuote = true"
              >
                挂到线
              </button>
              <button
                class="link-button subtle"
                type="button"
                @click="clearPendingQuote"
              >
                取消
              </button>
            </template>
            <template v-else>
              <div class="quote-thread-picker">
                <button
                  v-for="thread in threads"
                  :key="thread.id"
                  class="link-button"
                  type="button"
                  :disabled="mentionBusy"
                  @click="confirmMention(thread.id)"
                >
                  {{ thread.name }}
                </button>
                <button
                  class="link-button subtle"
                  type="button"
                  :disabled="mentionBusy"
                  @click="pickingThreadForQuote = false"
                >
                  返回
                </button>
              </div>
              <span v-if="threads.length === 0" class="empty-text">
                还没有线，先在上方新建一条线。
              </span>
              <button
                class="link-button subtle"
                type="button"
                :disabled="mentionBusy"
                @click="clearPendingQuote"
              >取消</button>
            </template>
            <p v-if="mentionError" class="inline-error" role="status">
              {{ mentionError }}
            </p>
          </div>

          <div
            v-for="day in originDays"
            :key="day.date"
            class="origin-day"
          >
            <div class="origin-day-head">
              <span class="origin-date">{{ dayLabel(day.date) }}</span>
              <span v-if="day.state === 'rest'" class="state-badge">休息日</span>
              <span v-else-if="day.state === 'tasks_only'" class="state-badge">
                仅任务
              </span>
            </div>
            <p v-if="day.mood" class="origin-mood">
              心情：{{ MOODS[day.mood - 1] ?? "" }}
            </p>
            <div
              v-if="day.entryId && day.body.trim()"
              class="origin-body"
              :data-entry-id="day.entryId"
              :data-date="day.date"
            >{{ day.body }}</div>
            <div v-if="day.tasks.length" class="origin-tasks">
              <span
                v-for="task in day.tasks"
                :key="task.id"
                class="origin-task"
                :class="{ stale: task.stale }"
              >
                — {{ task.text }}<span v-if="task.stale" class="task-stale">（原文已修改）</span>
              </span>
            </div>
          </div>
        </div>
      </section>
    </template>
  </div>
</template>

<style scoped>
.week-page {
  width: min(var(--page-max), 100%);
  margin: 0 auto;
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.week-head {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  flex-wrap: wrap;
  margin-bottom: 4px;
}
.week-heading {
  display: flex;
  align-items: baseline;
  gap: 10px;
  min-width: 0;
  flex-wrap: wrap;
}
.week-heading h1 {
  margin: 0;
  font-family: var(--font-date);
  font-size: 34px;
  line-height: 1.1;
  letter-spacing: -0.03em;
  font-weight: 600;
  white-space: nowrap;
}
.wd {
  font-size: var(--text-meta);
  color: var(--muted);
  font-weight: 500;
  white-space: nowrap;
}
.week-badge {
  margin-left: auto;
  font-size: var(--text-small);
  font-weight: 500;
  color: var(--accent);
  background: var(--accent-soft);
  border-radius: 999px;
  padding: 3px 10px;
  white-space: nowrap;
}
.week-error {
  margin: 0;
  font-size: var(--text-small);
  color: #b42318;
}
html[data-theme="dark"] .week-error { color: #ff8a80; }
.week-loading {
  margin: 0;
  font-size: var(--text-small);
  color: var(--muted);
}

.card {
  background: var(--card);
  border: 1px solid var(--line-soft);
  border-radius: var(--r-lg);
  box-shadow: var(--shadow-card);
  transition: background-color 0.18s ease, border-color 0.18s ease, box-shadow 0.18s ease;
}
.week-card { padding: 18px 22px 18px; }
.card-head {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 10px;
}
.label {
  font-size: var(--text-small);
  font-weight: 500;
  color: var(--muted);
  letter-spacing: 0.02em;
}
.placeholder,
.empty-text {
  margin: 0;
  font-size: var(--text-small);
  color: var(--muted);
  line-height: 1.6;
}

.week-threads {
  display: flex;
  flex-direction: column;
}
.week-thread-row {
  display: flex;
  align-items: baseline;
  gap: 10px;
  padding: 7px 0;
  font-size: 16px;
}
.week-thread-row + .week-thread-row {
  border-top: 1px solid var(--line-soft);
}
.thread-name {
  min-width: 0;
  color: var(--ink);
  font-weight: 500;
  overflow-wrap: anywhere;
}
.thread-kind {
  font-size: var(--text-small);
  color: var(--muted);
  flex: none;
}
.thread-stat {
  margin-left: auto;
  font-size: var(--text-small);
  color: var(--muted);
  white-space: nowrap;
}

.week-divider {
  height: 1px;
  background: var(--line-soft);
  margin: 14px 0 12px;
}
.assign-head { margin-bottom: 8px; }
.assign-hint {
  font-size: var(--text-small);
  color: var(--muted);
}
.assign-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 24px;
}
.assign-col { min-width: 0; }
.col-label {
  font-size: var(--text-small);
  font-weight: 500;
  color: var(--muted);
  margin-bottom: 6px;
}
.assign-tasks {
  display: flex;
  flex-direction: column;
  gap: 3px;
}
.assign-task {
  display: flex;
  align-items: baseline;
  gap: 8px;
  width: calc(100% + 16px);
  margin: 0 -8px;
  padding: 6px 8px;
  border: 1px solid transparent;
  border-radius: 8px;
  background: transparent;
  font: inherit;
  text-align: left;
  cursor: pointer;
  transition: background-color 0.12s ease, border-color 0.12s ease;
}
.assign-task:hover:not(:disabled) {
  background: color-mix(in srgb, var(--ink) 3%, transparent);
}
.assign-task.selected {
  border-color: var(--accent);
  background: var(--accent-softer);
}
.assign-task:disabled { opacity: 0.6; cursor: not-allowed; }
.task-date {
  flex: none;
  font-family: var(--font-mono);
  font-size: var(--text-small);
  color: var(--muted);
}
.task-detail {
  flex: 1;
  min-width: 0;
  overflow-wrap: anywhere;
}
.task-text {
  font-size: 16px;
  line-height: 1.5;
  color: var(--ink);
  overflow-wrap: anywhere;
}
.task-stale {
  flex: none;
  font-size: var(--text-small);
  color: var(--muted);
  white-space: nowrap;
}
.task-thread {
  display: block;
  font-size: var(--text-small);
  color: var(--accent);
}

.thread-picker {
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.thread-option {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 8px;
  width: calc(100% + 16px);
  margin: 0 -8px;
  padding: 6px 8px;
  border: 1px solid transparent;
  border-radius: 8px;
  background: transparent;
  font: inherit;
  font-size: 16px;
  text-align: left;
  cursor: pointer;
  transition: background-color 0.12s ease;
}
.thread-option:hover:not(:disabled) {
  background: var(--accent-softer);
}
.thread-option:disabled { opacity: 0.5; cursor: not-allowed; }
.thread-option.none .thread-name { color: var(--muted); font-weight: 450; }

.new-thread {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
  margin-top: 10px;
  padding-top: 10px;
  border-top: 1px solid var(--line-soft);
}
.new-thread-input {
  flex: 1;
  min-width: 120px;
  border: 0;
  background: none;
  padding: 6px 0;
  font: inherit;
  font-size: 16px;
  color: var(--ink);
}
.new-thread-input::placeholder { color: var(--muted); }
.new-thread-input:disabled { cursor: not-allowed; opacity: 0.6; }
.kind-seg {
  display: inline-flex;
  flex: none;
  gap: 2px;
  padding: 2px;
  border: 1px solid var(--line-soft);
  border-radius: 8px;
  background: var(--surface);
}
.kind-seg button {
  padding: 4px 8px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--muted);
  font: inherit;
  font-size: var(--text-small);
  cursor: pointer;
}
.kind-seg button[aria-checked="true"] {
  background: var(--card);
  color: var(--ink);
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.1);
}
html[data-theme="dark"] .kind-seg button[aria-checked="true"] {
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.3);
}
.mini-add {
  flex: none;
  padding: 5px 10px;
  border: 1px solid var(--line-soft);
  border-radius: 8px;
  background: transparent;
  color: var(--muted);
  font: inherit;
  font-size: var(--text-small);
  cursor: pointer;
  transition: background-color 0.12s ease, color 0.12s ease;
}
.mini-add:hover:not(:disabled) {
  background: var(--accent-softer);
  color: var(--accent);
}
.mini-add:disabled { opacity: 0.5; cursor: not-allowed; }

.inline-error {
  margin: 8px 0 0;
  font-size: var(--text-small);
  line-height: 1.6;
  color: #b42318;
}
html[data-theme="dark"] .inline-error { color: #ff8a80; }

.word-list {
  margin: 0;
  padding: 0;
  list-style: none;
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.word-row {
  display: flex;
  align-items: baseline;
  gap: 8px;
  flex-wrap: wrap;
  font-size: 16px;
}
.word-text {
  color: var(--ink);
  font-weight: 500;
}
.word-count {
  font-size: var(--text-small);
  color: var(--accent);
  white-space: nowrap;
}
.word-dates {
  font-size: var(--text-small);
  color: var(--muted);
}

.origin-head { margin-bottom: 0; }
.toggle-button {
  margin-left: auto;
  padding: 4px 12px;
  border: 1px solid var(--line-soft);
  border-radius: 8px;
  background: transparent;
  color: var(--muted);
  font: inherit;
  font-size: var(--text-small);
  cursor: pointer;
  transition: background-color 0.12s ease, color 0.12s ease;
}
.toggle-button:hover {
  background: var(--accent-softer);
  color: var(--accent);
}
.week-origin {
  margin-top: 14px;
  display: flex;
  flex-direction: column;
  gap: 14px;
}
.origin-day + .origin-day {
  padding-top: 14px;
  border-top: 1px solid var(--line-soft);
}
.origin-day-head {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 4px;
}
.origin-date {
  font-size: var(--text-small);
  font-weight: 500;
  color: var(--muted);
}
.state-badge {
  font-size: var(--text-small);
  color: var(--muted);
  background: var(--surface);
  border-radius: 999px;
  padding: 1px 8px;
}
.origin-mood {
  margin: 2px 0 0;
  font-size: var(--text-small);
  color: var(--muted);
}
.origin-body {
  margin-top: 6px;
  font-size: 17px;
  line-height: 1.9;
  max-width: 62ch;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  user-select: text;
}
.origin-tasks {
  display: flex;
  flex-direction: column;
  gap: 4px;
  margin-top: 8px;
}
.origin-task {
  font-size: 16px;
  line-height: 1.5;
  color: var(--ink);
  overflow-wrap: anywhere;
}
.origin-task.stale { color: var(--muted); }
.origin-task .task-stale { margin-left: 4px; }

.quote-bar {
  position: fixed;
  z-index: 1;
  visibility: hidden;
  width: min(420px, 100vw - 16px);
  overflow: auto;
  overscroll-behavior: contain;
  overflow-wrap: anywhere;
  user-select: none;
  box-shadow: var(--shadow-card);
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
  padding: 8px 12px;
  border: 1px solid var(--line-soft);
  border-radius: 10px;
  background: var(--card);
  font-size: var(--text-small);
}
.quote-label {
  color: var(--ink);
  min-width: 0;
  overflow-wrap: anywhere;
}
.quote-thread-picker {
  flex-basis: 100%;
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
}
.link-button {
  max-width: 100%;
  overflow-wrap: anywhere;
  padding: 4px 10px;
  border: 1px solid color-mix(in srgb, var(--accent) 35%, var(--line-soft));
  border-radius: 8px;
  background: var(--card);
  color: var(--accent);
  font: inherit;
  font-size: var(--text-small);
  cursor: pointer;
  transition: background-color 0.12s ease;
}
.link-button:hover:not(:disabled) { background: var(--accent-soft); }
.link-button:disabled { opacity: 0.5; cursor: not-allowed; }
.link-button.subtle {
  color: var(--muted);
  border-color: var(--line-soft);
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
