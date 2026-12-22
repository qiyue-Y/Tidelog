<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from "vue";
import { getLogicalDate } from "../api/entries";
import { getWeek, type WeekTask, type WeekView } from "../api/week";
import {
  generateWeek,
  getAiKeyStatus,
  getSummary,
  listSummaries,
  saveManualSummary,
  updateSummary,
  type SummaryBrief,
  type SummaryView,
} from "../api/ai";
import { getSettings } from "../api/settings";
import {
  addMention,
  assignTaskThread,
  createThread,
  listThreads,
  type ThreadCard,
  type ThreadKind,
} from "../api/threads";
import { shiftDate } from "../lib/date";
import MoodFace from "./MoodFace.vue";

const emit = defineEmits<{ openDate: [date?: string] }>();
const MOODS = ["很低", "偏低", "一般", "不错", "很好"];
const WEEKDAYS = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"];
const week = ref<WeekView | null>(null);
const weekStart = ref("");
const currentWeekStart = ref("");
const loadError = ref("");
const refreshError = ref("");
const threads = ref<ThreadCard[]>([]);
const busy = ref(false);
const taskError = ref<{ id: string; message: string } | null>(null);
const draft = ref<{ taskId: string; name: string; kind: ThreadKind; created?: ThreadCard } | null>(null);
const expanded = ref<Record<string, boolean>>({});
const longDays = ref<string[]>([]);
const pendingQuote = ref<{ entryId: string; date: string; quote: string } | null>(null);
const pickingThreadForQuote = ref(false);
const mentionError = ref("");
const quoteBar = ref<HTMLElement | null>(null);
const weekPage = ref<HTMLElement | null>(null);
let quoteRange: Range | null = null;
let observer: ResizeObserver | undefined;

const isCurrentWeek = computed(() => weekStart.value === currentWeekStart.value);
const weekMeta = computed(() => {
  if (!week.value) return "";
  const start = week.value.weekStart.slice(0, 4);
  const end = week.value.weekEnd.slice(0, 4);
  return start === end ? start : `${start}–${end}`;
});
const records = computed(() => week.value?.days.filter(day =>
  day.state !== "future" && (day.body.trim() || day.tasks.length || day.mood !== null),
) ?? []);
const taskDays = computed(() => records.value.filter(day => day.tasks.length));
const summaries = computed(() => {
  const tasks = taskDays.value.flatMap(day => day.tasks);
  return week.value?.threads.filter(thread => thread.mentionCount > 0).map(thread => ({
    ...thread,
    tasks: tasks.filter(task => task.threadId === thread.id),
  })) ?? [];
});

function errorMessage(error: unknown): string {
  const message = error && typeof error === "object" && "message" in error
    ? String(error.message) : String(error);
  return message.replace(/^(线)(?=名称|类型|不存在)|(?<=同名的|活跃的)线$/g, "主题");
}

function formatMonthDay(date: string): string {
  const [, month, day] = date.split("-").map(Number);
  return `${month} 月 ${day} 日`;
}

function shortDate(date: string): string {
  return date.slice(5).replace("-", "/");
}

function weekdayLabel(date: string): string {
  return WEEKDAYS[new Date(`${date}T00:00:00`).getDay()];
}

function dayLabel(date: string): string {
  return `${formatMonthDay(date)} · ${weekdayLabel(date)}`;
}

const quotePreview = computed(() => {
  const chars = Array.from(pendingQuote.value?.quote ?? "");
  return chars.length > 26 ? `${chars.slice(0, 26).join("")}…` : chars.join("");
});

async function loadWeek(start?: string) {
  if (busy.value) return;
  busy.value = true;
  week.value = null;
  loadError.value = refreshError.value = "";
  taskError.value = draft.value = null;
  expanded.value = {};
  longDays.value = [];
  clearPendingQuote();
  weekPage.value?.parentElement?.scrollTo(0, 0);
  try {
    if (!start) currentWeekStart.value = (await getLogicalDate()).weekStart;
    weekStart.value = start || currentWeekStart.value;
    const [view, threadList] = await Promise.all([
      getWeek(weekStart.value), listThreads("active"),
    ]);
    week.value = view;
    threads.value = threadList;
    summaryEditor.value = null;
    summaryError.value = "";
    syncSummaryView();
    void loadVersions();
  } catch (error) {
    loadError.value = `读取周复盘失败：${errorMessage(error)}`;
  } finally {
    busy.value = false;
  }
}

// 写入已成功，重读失败时不要把它报成保存失败或重复提交。
async function refreshWeek() {
  busy.value = true;
  try {
    week.value = await getWeek(weekStart.value);
    refreshError.value = "";
  } catch (error) {
    refreshError.value = `已保存，刷新本周主题失败：${errorMessage(error)}`;
  } finally {
    busy.value = false;
  }
}

function chooseThread(event: Event, task: WeekTask) {
  const select = event.target as HTMLSelectElement;
  const choice = select.value;
  select.value = task.threadId ?? "";
  taskError.value = null;
  draft.value = null;
  if (choice === "new") {
    draft.value = { taskId: task.id, name: "", kind: "event" };
    void nextTick(() => weekPage.value?.querySelector<HTMLInputElement>(".new-thread input")?.focus());
  } else {
    void assignTo(task, choice === "none" ? null : choice);
  }
}

function closeForm() {
  draft.value = null;
  taskError.value = null;
}

async function assignTo(task: WeekTask, threadId?: string | null) {
  if (busy.value) return;
  busy.value = true;
  taskError.value = null;
  try {
    if (threadId === undefined) {
      const form = draft.value;
      if (!form || form.taskId !== task.id) return;
      const name = form.name.trim();
      if (!name) {
        taskError.value = { id: task.id, message: "请输入主题名称" };
        return;
      }
      // 新建成功但归属失败时，重试只补第二步。
      if (form.created?.name !== name || form.created.kind !== form.kind) {
        form.created = await createThread(name, form.kind);
        threads.value.push(form.created);
      }
      threadId = form.created.id;
    }
    const saved = await assignTaskThread(task.id, threadId);
    task.threadId = saved.threadId;
    closeForm();
    await refreshWeek();
  } catch (error) {
    const action = threadId === undefined ? "新建主题" : "保存主题";
    taskError.value = { id: task.id, message: `${action}失败：${errorMessage(error)}` };
  } finally {
    busy.value = false;
  }
}

function measurePreviews() {
  const bodies = weekPage.value?.querySelectorAll<HTMLElement>(".origin-body.preview");
  if (bodies) longDays.value = Array.from(bodies)
    .filter(body => body.scrollHeight > body.clientHeight)
    .map(body => body.dataset.date!);
  positionQuote();
}

function toggleDay(date: string) {
  clearPendingQuote();
  expanded.value[date] = !expanded.value[date];
  void nextTick(measurePreviews);
}

function clearPendingQuote() {
  resetQuote();
  window.getSelection()?.removeAllRanges();
}

function resetQuote() {
  quoteRange = null;
  pendingQuote.value = null;
  pickingThreadForQuote.value = false;
  mentionError.value = "";
}

async function confirmMention(threadId: string) {
  const selected = pendingQuote.value;
  if (!selected || busy.value) return;
  busy.value = true;
  mentionError.value = "";
  try {
    await addMention(threadId, selected.entryId, selected.quote);
    clearPendingQuote();
    await refreshWeek();
  } catch (error) {
    mentionError.value = `添加到主题失败：${errorMessage(error)}`;
  } finally {
    busy.value = false;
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
  if (busy.value) return;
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

const aiReady = ref(false);
const summaryBusy = ref(false);
const summaryError = ref("");
const weekVersions = ref<SummaryBrief[]>([]);
const selectedVersion = ref("");
const viewSummary = ref<SummaryView | null>(null);
const summaryEditor = ref<{ mode: "edit" | "manual"; draft: string } | null>(null);
const currentSummary = computed(() => week.value?.ai.summary ?? null);

async function loadAiReady() {
  try {
    const settings = await getSettings();
    aiReady.value =
      (await getAiKeyStatus()).configured &&
      !!(settings.aiBaseUrl ?? "").trim() &&
      !!(settings.aiModel ?? "").trim();
  } catch {
    aiReady.value = false;
  }
}

async function loadVersions() {
  try {
    const all = await listSummaries("week", 50);
    weekVersions.value = all.filter((item) => item.periodStart === weekStart.value);
  } catch {
    weekVersions.value = [];
  }
}

function syncSummaryView() {
  viewSummary.value = currentSummary.value;
  selectedVersion.value = currentSummary.value?.id ?? "";
}

async function loadVersion(id: string) {
  if (!id) {
    syncSummaryView();
    return;
  }
  try {
    viewSummary.value = await getSummary(id);
    summaryError.value = "";
  } catch (error) {
    summaryError.value = errorMessage(error);
  }
}

async function afterSummaryWrite() {
  await refreshWeek();
  syncSummaryView();
  await loadVersions();
}

async function generate() {
  if (summaryBusy.value || !aiReady.value) return;
  summaryBusy.value = true;
  summaryError.value = "";
  try {
    await generateWeek(weekStart.value);
    await afterSummaryWrite();
  } catch (error) {
    summaryError.value = errorMessage(error);
  } finally {
    summaryBusy.value = false;
  }
}

function openEdit() {
  const current = currentSummary.value;
  if (!current) return;
  summaryEditor.value = { mode: "edit", draft: current.body.did.join("\n") };
}

function openManual() {
  summaryEditor.value = {
    mode: "manual",
    draft: currentSummary.value?.body.did.join("\n") ?? "",
  };
}

async function saveEditor() {
  const editor = summaryEditor.value;
  if (!editor || summaryBusy.value) return;
  summaryBusy.value = true;
  summaryError.value = "";
  try {
    if (editor.mode === "edit" && currentSummary.value) {
      await updateSummary(currentSummary.value.id, editor.draft);
    } else {
      await saveManualSummary(weekStart.value, editor.draft);
    }
    summaryEditor.value = null;
    await afterSummaryWrite();
  } catch (error) {
    summaryError.value = errorMessage(error);
  } finally {
    summaryBusy.value = false;
  }
}

function threadName(id: string): string {
  return (
    week.value?.threads.find((thread) => thread.id === id)?.name ??
    threads.value.find((thread) => thread.id === id)?.name ??
    id
  );
}

onMounted(() => {
  document.addEventListener("selectionchange", onSelectionChange);
  document.addEventListener("scroll", positionQuote, true);
  window.addEventListener("resize", positionQuote);
  observer = new ResizeObserver(measurePreviews);
  if (weekPage.value) observer.observe(weekPage.value);
  void loadWeek();
  void loadAiReady();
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
    <header class="week-head">
      <button class="icon-button" type="button" aria-label="前一周" title="前一周"
        :disabled="busy || !week" @click="loadWeek(shiftDate(weekStart, -7))">
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M15 6l-6 6 6 6" /></svg>
      </button>
      <h1>{{ week ? `${formatMonthDay(week.weekStart)} – ${formatMonthDay(week.weekEnd)}` : '周复盘' }}</h1>
      <span class="year">{{ weekMeta }}</span>
      <button class="icon-button" type="button" aria-label="后一周" title="后一周"
        :disabled="busy || !week || weekStart >= currentWeekStart" @click="loadWeek(shiftDate(weekStart, 7))">
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9 6l6 6-6 6" /></svg>
      </button>
      <button v-if="week && !isCurrentWeek" class="icon-button" type="button" aria-label="回到本周"
        title="回到本周" :disabled="busy" @click="loadWeek()">
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <path d="M9 14l-4-4 4-4" /><path d="M5 10h9a5 5 0 0 1 0 10h-3" />
        </svg>
      </button>
      <span v-if="week && isCurrentWeek" class="week-badge">本周尚未结束</span>
    </header>

    <p v-if="loadError" role="alert">
      {{ loadError }} <button type="button" @click="loadWeek(weekStart)">重试</button>
    </p>
    <p v-else-if="!week" role="status">正在读取这一周…</p>
    <section v-else-if="!records.length" class="empty-week">
      <h2>这周还没有记录</h2>
      <p>写下今天发生的事，就能在这里回顾。</p>
      <button type="button" class="primary" @click="emit('openDate')">去写今天</button>
    </section>
    <template v-else>
      <section class="card week-summary">
        <h2>本周做了什么</h2>
        <div v-if="viewSummary" class="summary-body">
          <div class="summary-meta">
            <select
              v-model="selectedVersion"
              class="thread-picker"
              aria-label="摘要版本"
              @change="loadVersion(selectedVersion)"
            >
              <option v-for="item in weekVersions" :key="item.id" :value="item.id">
                v{{ item.version }}{{ item.edited ? " · 已编辑" : "" }}
              </option>
            </select>
            <span v-if="viewSummary.edited" class="summary-tag">已编辑</span>
            <span v-if="isCurrentWeek" class="summary-note">统计截至逻辑今天</span>
          </div>
          <ul class="summary-did">
            <li v-for="(line, index) in viewSummary.body.did" :key="index">{{ line }}</li>
          </ul>
          <ul v-if="viewSummary.body.threadNotes.length" class="summary-notes">
            <li v-for="note in viewSummary.body.threadNotes" :key="note.id">
              {{ threadName(note.id) }} · {{ note.note }}
            </li>
          </ul>
          <div class="summary-actions">
            <button type="button" class="primary" :disabled="summaryBusy || !aiReady" @click="generate">
              {{ summaryBusy ? "生成中…" : "重新生成" }}
            </button>
            <button type="button" class="ghost" @click="openEdit">编辑</button>
            <button type="button" class="ghost" @click="openManual">手动填写</button>
          </div>
        </div>
        <div v-else class="summary-empty">
          <p>AI 只压缩本周记录，不评价、不建议。</p>
          <div class="summary-actions">
            <button type="button" class="primary" :disabled="summaryBusy || !aiReady" @click="generate">
              {{ summaryBusy ? "生成中…" : "生成摘要" }}
            </button>
            <button type="button" class="ghost" @click="openManual">手动填写</button>
          </div>
          <p v-if="!aiReady" class="summary-note">配置 AI 后可生成；现在可手动填写。</p>
        </div>
        <div v-if="summaryEditor" class="summary-editor">
          <textarea v-model="summaryEditor.draft" rows="4" aria-label="摘要正文"></textarea>
          <div class="summary-actions">
            <button type="button" class="primary" :disabled="summaryBusy" @click="saveEditor">保存</button>
            <button type="button" class="ghost" @click="summaryEditor = null">取消</button>
          </div>
        </div>
        <p v-if="summaryError" role="status">{{ summaryError }}</p>
        <p v-if="week.ai.error" role="status">{{ week.ai.error }}</p>
      </section>

      <nav class="week-moods" aria-label="周心情">
        <button v-for="day in week.days" :key="day.date" type="button"
          :disabled="day.state === 'future' || busy"
          :aria-label="dayLabel(day.date) + (day.mood && day.state !== 'future' ? `，心情：${MOODS[day.mood - 1]}` : '')"
          @click="emit('openDate', day.date)">
          <span>{{ weekdayLabel(day.date) }}</span>
          <time :datetime="day.date">{{ shortDate(day.date) }}</time>
          <MoodFace v-if="day.mood && day.state !== 'future'" :level="day.mood - 1" />
        </button>
      </nav>

      <section v-if="taskDays.length" class="card">
        <h2>本周任务</h2>
        <div v-for="day in taskDays" :key="day.date" class="task-day">
          <h3>{{ dayLabel(day.date) }}</h3>
          <div v-for="task in day.tasks" :key="task.id" class="task-row">
            <div class="task-line">
              <span>{{ task.text }} <small v-if="task.stale">原文已修改</small></span>
              <select class="thread-picker" :aria-label="`${task.text}的主题`" :value="task.threadId ?? ''"
                :disabled="busy" @change="chooseThread($event, task)">
                <option disabled value="">添加主题</option>
                <option v-if="task.threadId && !threads.some(t => t.id === task.threadId)" disabled :value="task.threadId">主题不可用</option>
                <option v-for="thread in threads" :key="thread.id" :value="thread.id">{{ thread.name }}</option>
                <option value="none">暂不分类</option>
                <option value="new">新建主题</option>
              </select>
            </div>
            <form v-if="draft?.taskId === task.id" class="new-thread" @submit.prevent="assignTo(task)"
              @keydown.esc="!busy && closeForm()">
              <input v-model="draft.name" aria-label="主题名称" placeholder="主题名称" maxlength="40" :disabled="busy" />
              <select v-model="draft.kind" aria-label="主题类型" :disabled="busy">
                <option value="event">事件</option><option value="issue">问题</option>
              </select>
              <button type="submit" :disabled="busy">{{ draft.created ? '保存归属' : '创建并归属' }}</button>
              <button type="button" class="subtle" :disabled="busy" @click="closeForm">取消</button>
              <p v-if="taskError?.id === task.id" role="alert">{{ taskError.message }}</p>
            </form>
            <p v-else-if="taskError?.id === task.id" role="alert">{{ taskError.message }}</p>
          </div>
        </div>
      </section>

      <p v-if="refreshError" role="alert">
        {{ refreshError }} <button type="button" :disabled="busy" @click="refreshWeek">重试</button>
      </p>
      <section v-if="summaries.length" class="card week-threads">
        <h2>本周主题</h2>
        <div v-for="thread in summaries" :key="thread.id" class="thread-row">
          <details v-if="thread.tasks.length || thread.quotes.length">
            <summary>{{ thread.name }}</summary>
            <template v-if="thread.tasks.length">
              <h3>关联任务</h3>
              <ul>
                <li v-for="task in thread.tasks" :key="task.id">
                  <small>{{ shortDate(task.date) }}</small> {{ task.text }} <small v-if="task.stale">原文已修改</small>
                </li>
              </ul>
            </template>
            <template v-if="thread.quotes.length">
              <h3>日记片段</h3>
              <ul>
                <li v-for="item in thread.quotes" :key="`${item.entryId}:${item.quote}`">
                  <small>{{ shortDate(item.date) }}</small> <span class="excerpt">{{ item.quote }}</span>
                </li>
              </ul>
            </template>
          </details>
          <span v-else>{{ thread.name }}</span>
          <small>提及 {{ thread.mentionCount }} 次 · 最近 {{ shortDate(thread.lastDate) }}</small>
        </div>
      </section>

      <section v-if="week.repeatedWords.length" class="words">
        <h2>反复出现的词</h2>
        <ul class="word-list">
          <li v-for="item in week.repeatedWords" :key="item.word" :title="item.dates.map(shortDate).join('、')">
            {{ item.word }} <small>{{ item.count }} 次</small>
          </li>
        </ul>
      </section>

      <section class="week-origin">
        <h2>每日记录</h2>
        <article v-for="day in records" :key="day.date" class="card origin-day">
          <h3>
            {{ dayLabel(day.date) }}
            <span v-if="day.mood" role="img" :aria-label="`心情：${MOODS[day.mood - 1]}`" :title="MOODS[day.mood - 1]">
              <MoodFace :level="day.mood - 1" />
            </span>
          </h3>
          <template v-if="day.body.trim()">
            <div class="origin-body" :class="{ preview: !expanded[day.date] }" :id="`body-${day.date}`"
              :data-entry-id="day.entryId" :data-date="day.date" tabindex="0">{{ day.body }}</div>
            <button v-if="expanded[day.date] || longDays.includes(day.date)" type="button" class="toggle-button"
              :aria-controls="`body-${day.date}`" :aria-expanded="!!expanded[day.date]" @click="toggleDay(day.date)">
              {{ expanded[day.date] ? '收起' : '展开全文' }}
            </button>
          </template>
          <ul v-if="day.tasks.length">
            <li v-for="task in day.tasks" :key="task.id">{{ task.text }} <small v-if="task.stale">原文已修改</small></li>
          </ul>
        </article>
        <div v-if="pendingQuote" ref="quoteBar" class="quote-bar" role="group" aria-label="选中片段"
          @mousedown.prevent @keydown.esc="clearPendingQuote">
          <span>{{ shortDate(pendingQuote.date) }} 已选：「{{ quotePreview }}」</span>
          <button v-if="!pickingThreadForQuote" type="button" @click="pickingThreadForQuote = true">添加到主题</button>
          <template v-else>
            <div class="quote-thread-picker">
              <button v-for="thread in threads" :key="thread.id" type="button" :disabled="busy"
                @click="confirmMention(thread.id)">{{ thread.name }}</button>
              <small v-if="!threads.length">暂无主题，可在任务旁新建主题。</small>
              <button type="button" class="subtle" :disabled="busy" @click="pickingThreadForQuote = false">返回</button>
            </div>
          </template>
          <button type="button" class="subtle" :disabled="busy" @click="clearPendingQuote">取消</button>
          <p v-if="mentionError" role="alert">{{ mentionError }}</p>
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
  gap: 20px;
  overflow-wrap: anywhere;
  font-size: 16px;
}
.week-head, h3, .task-line, .thread-row, .new-thread, .words, .word-list,
.quote-bar, .quote-thread-picker {
  display: flex;
  align-items: center;
  gap: 8px;
}
.week-head, .new-thread, .words, .word-list, .quote-bar, .quote-thread-picker { flex-wrap: wrap; }
h1, h2, h3, p, ul { margin: 0; }
h1 {
  font: 600 38px/1.08 var(--font-date);
  letter-spacing: -0.035em;
  white-space: nowrap;
}
h2 { font-size: 18px; font-weight: 600; }
h3, small, .year, .empty-week p, [role="status"] { color: var(--muted); }
h3, small, button, select, input, [role="alert"] { font-size: var(--text-small); }
h3, .year, .week-badge { font-weight: 500; }
.year { font-size: var(--text-meta); }
.week-badge {
  margin-left: auto;
  font-size: var(--text-small);
  color: var(--accent);
  background: var(--accent-soft);
  border-radius: 999px;
  padding: 3px 10px;
}
.empty-week { text-align: center; padding: 12vh 0; }
.empty-week h2 { font-size: 22px; }
.empty-week p { margin: 8px 0 20px; }
button:not(.icon-button), select, input {
  border: 1px solid var(--line);
  background: var(--card);
  color: var(--ink);
  border-radius: var(--r-sm);
  padding: 5px 10px;
  max-width: 100%;
  font-family: inherit;
  cursor: pointer;
  overflow-wrap: anywhere;
}
button:not(.icon-button), summary, .thread-picker { color: var(--accent); }
button.subtle:not(.icon-button), input::placeholder { color: var(--muted); }
button:where(:not(.icon-button, .primary)):hover:enabled, select:hover:enabled { background: var(--accent-softer); }
button.primary:not(.icon-button) {
  background: var(--accent);
  color: var(--accent-ink);
  padding: 8px 20px;
  font-weight: 500;
}
button.primary:hover:enabled { filter: brightness(1.08); }
button:disabled, select:disabled { opacity: 0.55; cursor: not-allowed; }
[role="alert"] { flex-basis: 100%; margin-top: 6px; font-weight: 500; }
.week-moods {
  display: grid;
  grid-template-columns: repeat(7, minmax(0, 1fr));
  padding-bottom: 12px;
  border-bottom: 1px solid var(--line-soft);
}
.week-moods button:not(.icon-button) {
  display: grid;
  justify-items: center;
  align-content: start;
  gap: 3px;
  padding: 8px 0;
  color: var(--muted);
  border: 0;
  background: transparent;
}
.week-moods time { font: 500 16px var(--font-date); }
.week-moods time, .mood-face { color: var(--ink); }
.week-moods button:disabled { cursor: not-allowed; }
.card {
  padding: 18px 22px;
  background: var(--card);
  border: 1px solid var(--line-soft);
  border-radius: var(--r-lg);
  box-shadow: var(--shadow-card);
}
.task-day, .origin-day { margin-top: 12px; }
.task-day + .task-day, .thread-row + .thread-row {
  border-top: 1px solid var(--line-soft);
  padding-top: 12px;
}
.task-row, .thread-row { margin-top: 8px; }
.task-line, .thread-row { justify-content: space-between; gap: 16px; }
.thread-picker { flex: none; max-width: 38%; text-overflow: ellipsis; }
.new-thread { margin-top: 8px; }
.new-thread input { flex: 1; min-width: 120px; cursor: text; }
.thread-row { align-items: baseline; }
.thread-row > small { flex: none; }
.thread-row details { min-width: 0; overflow-wrap: anywhere; }
.thread-row h3 { margin-top: 8px; }
.excerpt { white-space: pre-wrap; }
summary { cursor: pointer; }
ul { padding-left: 1.3em; margin-top: 8px; }
li::marker { color: var(--muted); }
.words { gap: 16px; padding: 4px 0; }
.word-list { margin: 0; padding: 0; list-style: none; }
.word-list li { padding: 3px 10px; background: var(--surface); border-radius: var(--r-sm); }
.word-list small { margin-left: 4px; }
.origin-body {
  margin-top: 6px;
  font-size: 17px;
  line-height: 1.9;
  max-width: 62ch;
  white-space: pre-wrap;
  user-select: text;
}
.preview {
  display: -webkit-box;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 3;
  overflow: hidden;
}
button.toggle-button:not(.icon-button) { border: 0; padding: 4px 0; }
.quote-bar {
  position: fixed;
  z-index: 1;
  visibility: hidden;
  width: min(420px, 100vw - 16px);
  overflow: auto;
  overscroll-behavior: contain;
  user-select: none;
  box-shadow: var(--shadow-card);
  padding: 8px 12px;
  border: 1px solid var(--line-soft);
  border-radius: var(--r-btn);
  background: var(--card);
  font-size: var(--text-small);
}
.quote-thread-picker { flex-basis: 100%; min-width: 0; }
.week-summary { display: flex; flex-direction: column; gap: 10px; }
.summary-meta { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
.summary-tag {
  padding: 1px 8px;
  border-radius: 999px;
  background: var(--accent-soft);
  color: var(--accent);
  font-size: 13px;
}
.summary-note { color: var(--muted); font-size: 13px; }
.summary-did { margin: 0; padding-left: 1.3em; display: flex; flex-direction: column; gap: 4px; }
.summary-did li { font-size: 16px; }
.summary-notes { margin: 0; padding-left: 1.3em; color: var(--muted); }
.summary-actions { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
.summary-empty p { color: var(--muted); }
.summary-editor textarea {
  width: 100%;
  min-height: 96px;
  padding: 8px 10px;
  border: 1px solid var(--line);
  border-radius: var(--r-sm);
  background: var(--surface);
  color: var(--ink);
  font: inherit;
  font-size: var(--text-small);
  resize: vertical;
}
@media (prefers-reduced-motion: reduce) {
  * { transition-duration: 0ms !important; }
}
</style>
