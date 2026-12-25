<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import {
  archiveThread,
  getThread,
  listThreads,
  mergeThreads,
  renameThread,
  unarchiveThread,
  undoMerge,
  type ThreadCard,
  type ThreadDetail,
  type ThreadFilter,
} from "../api/threads";

const emit = defineEmits<{ openDate: [date?: string]; openWeek: [] }>();
const FILTERS: { value: ThreadFilter; label: string }[] = [
  { value: "active", label: "活跃" },
  { value: "archived", label: "已归档" },
  { value: "all", label: "全部" },
];
const KINDS: Record<string, string> = { event: "事件", issue: "问题" };
const WEEKDAYS = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"];

const filter = ref<ThreadFilter>("active");
const threads = ref<ThreadCard[]>([]);
const loading = ref(false);
const loadError = ref("");
const detailId = ref<string | null>(null);
const detail = ref<ThreadDetail | null>(null);
const detailLoading = ref(false);
const detailError = ref("");
const busy = ref(false);
const actionError = ref("");
const renaming = ref(false);
const renameName = ref("");
const merging = ref(false);
const mergeSelection = ref<string[]>([]);
const pageEl = ref<HTMLElement | null>(null);

const mergeCandidates = computed(() =>
  threads.value.filter(
    (thread) => thread.status === "active" && thread.id !== detailId.value,
  ),
);

function errorMessage(error: unknown): string {
  const message =
    error && typeof error === "object" && "message" in error
      ? String(error.message)
      : String(error);
  return message;
}

function formatDate(date: string | null): string {
  if (!date) return "—";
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
  return `${formatDate(date)} · ${weekdayLabel(date)}`;
}

async function loadList() {
  if (loading.value) return;
  loading.value = true;
  loadError.value = "";
  try {
    threads.value = await listThreads(filter.value);
  } catch (error) {
    loadError.value = `读取主题失败：${errorMessage(error)}`;
  } finally {
    loading.value = false;
  }
}

function setFilter(next: ThreadFilter) {
  if (next === filter.value) return;
  filter.value = next;
  detailId.value = null;
  detail.value = null;
  detailError.value = "";
  actionError.value = "";
  renaming.value = false;
  merging.value = false;
  mergeSelection.value = [];
  void loadList();
}

async function loadDetail() {
  const id = detailId.value;
  if (!id) return;
  detailLoading.value = true;
  detailError.value = "";
  try {
    detail.value = await getThread(id);
  } catch (error) {
    detailError.value = `读取主题失败：${errorMessage(error)}`;
  } finally {
    detailLoading.value = false;
  }
}

async function openDetail(id: string) {
  detailId.value = id;
  detail.value = null;
  detailError.value = "";
  actionError.value = "";
  renaming.value = false;
  merging.value = false;
  mergeSelection.value = [];
  pageEl.value?.parentElement?.scrollTo(0, 0);
  await loadDetail();
}

function closeDetail() {
  if (busy.value) return;
  detailId.value = null;
  detail.value = null;
  detailError.value = "";
  actionError.value = "";
  renaming.value = false;
  merging.value = false;
  mergeSelection.value = [];
  void loadList();
}

async function refreshAfterChange() {
  await loadDetail();
  await loadList();
}

function startRename() {
  if (!detail.value || busy.value) return;
  errorReset();
  renameName.value = detail.value.name;
  renaming.value = true;
  merging.value = false;
}

function startMerge() {
  if (!detail.value || busy.value) return;
  errorReset();
  mergeSelection.value = [];
  merging.value = true;
  renaming.value = false;
}

function errorReset() {
  actionError.value = "";
}

async function saveRename() {
  const current = detail.value;
  if (!current || busy.value) return;
  const name = renameName.value.trim();
  if (!name) {
    actionError.value = "请输入主题名称";
    return;
  }
  busy.value = true;
  actionError.value = "";
  try {
    await renameThread(current.id, name);
    renaming.value = false;
    await refreshAfterChange();
  } catch (error) {
    actionError.value = `保存失败：${errorMessage(error)}`;
  } finally {
    busy.value = false;
  }
}

async function saveMerge() {
  const current = detail.value;
  if (!current || busy.value) return;
  if (!mergeSelection.value.length) {
    actionError.value = "请至少选择一个要合并的主题";
    return;
  }
  busy.value = true;
  actionError.value = "";
  try {
    await mergeThreads(current.id, mergeSelection.value);
    merging.value = false;
    mergeSelection.value = [];
    await refreshAfterChange();
  } catch (error) {
    actionError.value = `合并失败：${errorMessage(error)}`;
  } finally {
    busy.value = false;
  }
}

async function undoLastMerge() {
  const current = detail.value;
  if (!current?.merge || busy.value) return;
  busy.value = true;
  actionError.value = "";
  try {
    await undoMerge(current.merge.mergeLogId);
    await refreshAfterChange();
  } catch (error) {
    actionError.value = `撤销失败：${errorMessage(error)}`;
  } finally {
    busy.value = false;
  }
}

async function toggleArchive() {
  const current = detail.value;
  if (!current || busy.value) return;
  busy.value = true;
  actionError.value = "";
  const label = current.status === "archived" ? "取消归档" : "归档";
  try {
    if (current.status === "archived") await unarchiveThread(current.id);
    else await archiveThread(current.id);
    await refreshAfterChange();
  } catch (error) {
    actionError.value = `${label}失败：${errorMessage(error)}`;
  } finally {
    busy.value = false;
  }
}

onMounted(() => {
  void loadList();
});
</script>

<template>
  <div ref="pageEl" class="threads-page">
    <header class="threads-head">
      <div class="threads-title">
        <h1>主题</h1>
        <span class="year">{{ detailId ? "主题详情" : `${threads.length} 个主题` }}</span>
      </div>
    </header>

    <template v-if="!detailId">
      <div class="filter-seg" role="group" aria-label="主题筛选">
        <button
          v-for="item in FILTERS"
          :key="item.value"
          type="button"
          :aria-pressed="filter === item.value"
          :disabled="loading"
          @click="setFilter(item.value)"
        >
          {{ item.label }}
        </button>
      </div>

      <p v-if="loadError" role="alert">
        {{ loadError }} <button type="button" @click="loadList">重试</button>
      </p>
      <p v-else-if="loading && !threads.length" role="status">正在读取主题…</p>
      <section v-else-if="!threads.length" class="empty-threads">
        <h2>{{ filter === "archived" ? "没有已归档的主题" : "还没有主题" }}</h2>
        <p v-if="filter === 'archived'">归档的事件主题会出现在这里。</p>
        <p v-else>在本周页给任务选择主题，或选中日记片段挂到主题。</p>
        <button
          v-if="filter === 'active'"
          type="button"
          class="primary"
          @click="emit('openWeek')"
        >
          去本周页
        </button>
      </section>
      <ul v-else class="thread-list">
        <li v-for="thread in threads" :key="thread.id">
          <button type="button" class="thread-row" @click="openDetail(thread.id)">
            <span class="thread-row-head">
              <span class="thread-name">{{ thread.name }}</span>
              <span class="tag kind-tag">{{ KINDS[thread.kind] ?? thread.kind }}</span>
              <span v-if="thread.status === 'archived'" class="tag archived-tag">已归档</span>
              <span v-else-if="thread.dormant" class="tag dormant-tag">休眠</span>
            </span>
            <span class="thread-meta">
              提及 {{ thread.mentionCount }} 次 · 首次 {{ formatDate(thread.firstDate) }} · 最近
              {{ formatDate(thread.lastDate) }}
            </span>
            <span v-if="thread.recentDates.length" class="thread-recent">
              最近提及：{{ thread.recentDates.map(shortDate).join("、") }}
            </span>
          </button>
        </li>
      </ul>
    </template>

    <template v-else>
      <button type="button" class="back-button" :disabled="busy" @click="closeDetail">
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M15 6l-6 6 6 6" /></svg>
        返回主题列表
      </button>
      <p v-if="detailError" role="alert">
        {{ detailError }} <button type="button" @click="loadDetail">重试</button>
      </p>
      <p v-else-if="detailLoading && !detail" role="status">正在读取主题…</p>
      <template v-else-if="detail">
        <div v-if="detail.merge" class="merge-banner" role="status">
          <span>
            已合并 {{ detail.merge.sourceNames.length }} 个主题（{{ detail.merge.sourceNames.join("、") }}）
          </span>
          <button type="button" :disabled="busy" @click="undoLastMerge">撤销</button>
        </div>
        <section class="card thread-detail">
          <div class="detail-head">
            <div class="detail-title">
              <h2>{{ detail.name }}</h2>
              <span class="tag kind-tag">{{ KINDS[detail.kind] ?? detail.kind }}</span>
              <span v-if="detail.status === 'archived'" class="tag archived-tag">已归档</span>
              <span v-else-if="detail.dormant" class="tag dormant-tag">休眠</span>
            </div>
            <p class="thread-meta">
              提及 {{ detail.mentionCount }} 次 · 首次 {{ formatDate(detail.firstDate) }} · 最近
              {{ formatDate(detail.lastDate) }}
            </p>
            <div class="detail-actions">
              <button type="button" class="ghost" :disabled="busy" @click="startRename">改名</button>
              <button
                v-if="detail.status === 'active' && mergeCandidates.length"
                type="button"
                class="ghost"
                :disabled="busy"
                @click="startMerge"
              >
                合并
              </button>
              <button
                v-if="detail.kind === 'event'"
                type="button"
                class="ghost"
                :disabled="busy"
                @click="toggleArchive"
              >
                {{ detail.status === "archived" ? "取消归档" : "归档" }}
              </button>
            </div>
            <form
              v-if="renaming"
              class="rename-form"
              @submit.prevent="saveRename"
              @keydown.esc="!busy && (renaming = false)"
            >
              <input
                v-model="renameName"
                maxlength="40"
                aria-label="主题名称"
                placeholder="主题名称"
                :disabled="busy"
              />
              <button type="submit" :disabled="busy">保存</button>
              <button
                type="button"
                class="subtle"
                :disabled="busy"
                @click="renaming = false"
              >
                取消
              </button>
            </form>
            <form
              v-if="merging"
              class="merge-form"
              @submit.prevent="saveMerge"
              @keydown.esc="!busy && (merging = false)"
            >
              <p class="merge-hint">选择要合并进「{{ detail.name }}」的主题，合并后可撤销。</p>
              <div class="merge-options">
                <label v-for="candidate in mergeCandidates" :key="candidate.id">
                  <input
                    v-model="mergeSelection"
                    type="checkbox"
                    :value="candidate.id"
                    :disabled="busy"
                  />
                  {{ candidate.name }}
                </label>
              </div>
              <div class="detail-actions">
                <button type="submit" :disabled="busy || !mergeSelection.length">合并</button>
                <button
                  type="button"
                  class="subtle"
                  :disabled="busy"
                  @click="merging = false"
                >
                  取消
                </button>
              </div>
            </form>
            <p v-if="actionError" role="alert">{{ actionError }}</p>
          </div>
          <div class="mention-section">
            <h3>全部提及</h3>
            <p v-if="!detail.mentions.length" class="empty-mentions">
              还没有提及。可以在本周页给任务选主题，或选中日记片段挂到主题。
            </p>
            <ol v-else class="mention-list">
              <li v-for="mention in detail.mentions" :key="mention.id">
                <div class="mention-head">
                  <button
                    type="button"
                    class="mention-date"
                    :title="`打开 ${mention.logDate}`"
                    @click="emit('openDate', mention.logDate)"
                  >
                    {{ dayLabel(mention.logDate) }}
                  </button>
                  <span class="tag source-tag">{{ mention.taskId ? "任务" : "日记" }}</span>
                </div>
                <p class="mention-quote">{{ mention.quote }}</p>
              </li>
            </ol>
          </div>
        </section>
      </template>
    </template>
  </div>
</template>

<style scoped>
.threads-page {
  width: min(var(--page-max), 100%);
  margin: 0 auto;
  display: flex;
  flex-direction: column;
  gap: 20px;
  overflow-wrap: anywhere;
  font-size: 16px;
}
.threads-title { display: flex; align-items: baseline; gap: 10px; }
h1 {
  margin: 0;
  font: 600 38px/1.08 var(--font-date);
  letter-spacing: -0.035em;
  white-space: nowrap;
}
.year { color: var(--muted); font-size: var(--text-meta); }
h2 { margin: 0; font-size: 20px; font-weight: 600; }
h3 { margin: 0; color: var(--muted); font-size: var(--text-small); font-weight: 500; }
p { margin: 0; }
button, input { font-family: inherit; font-size: var(--text-small); }
button:disabled { opacity: 0.55; cursor: not-allowed; }
.filter-seg {
  display: inline-flex;
  align-self: flex-start;
  gap: 4px;
  padding: 4px;
  border: 1px solid var(--line);
  border-radius: var(--r-btn);
  background: var(--card);
}
.filter-seg button {
  border: 0;
  background: transparent;
  color: var(--muted);
  border-radius: var(--r-sm);
  padding: 5px 14px;
  cursor: pointer;
}
.filter-seg button[aria-pressed="true"] {
  background: var(--accent-soft);
  color: var(--accent);
  font-weight: 500;
}
.filter-seg button:hover:not(:disabled):not([aria-pressed="true"]) {
  background: var(--accent-softer);
  color: var(--ink);
}
.thread-list {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.thread-row {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 6px;
  width: 100%;
  padding: 16px 20px;
  text-align: left;
  border: 1px solid var(--line-soft);
  border-radius: var(--r-lg);
  background: var(--card);
  box-shadow: var(--shadow-card);
  color: var(--ink);
  cursor: pointer;
}
.thread-row:hover { border-color: var(--line); background: var(--accent-softer); }
.thread-row-head { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
.thread-name { font-size: 17px; font-weight: 600; }
.tag {
  display: inline-flex;
  align-items: center;
  padding: 1px 8px;
  border-radius: 999px;
  font-size: 13px;
  font-weight: 500;
  line-height: 1.6;
}
.kind-tag, .dormant-tag, .source-tag { background: var(--surface); color: var(--muted); }
.archived-tag { background: var(--accent-soft); color: var(--accent); }
.thread-meta, .thread-recent { color: var(--muted); font-size: var(--text-small); }
.empty-threads {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 10px;
  padding: 12vh 0;
  text-align: center;
}
.empty-threads p { color: var(--muted); }
button.primary {
  border: 0;
  border-radius: var(--r-btn);
  background: var(--accent);
  color: var(--accent-ink);
  padding: 8px 20px;
  font-weight: 500;
  cursor: pointer;
}
button.primary:hover:not(:disabled) { filter: brightness(1.08); }
.back-button {
  align-self: flex-start;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  border: 0;
  background: transparent;
  color: var(--muted);
  padding: 2px 4px;
  cursor: pointer;
}
.back-button svg {
  width: 16px;
  height: 16px;
  stroke: currentColor;
  fill: none;
  stroke-width: 1.7;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.back-button:hover:not(:disabled) { color: var(--ink); }
.merge-banner {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
  padding: 10px 14px;
  border: 1px solid var(--line-soft);
  border-radius: var(--r-md);
  background: var(--accent-soft);
  color: var(--ink);
  font-size: var(--text-small);
}
.merge-banner button {
  border: 1px solid var(--accent);
  border-radius: var(--r-sm);
  background: var(--card);
  color: var(--accent);
  padding: 4px 12px;
  cursor: pointer;
}
.card {
  padding: 18px 22px;
  background: var(--card);
  border: 1px solid var(--line-soft);
  border-radius: var(--r-lg);
  box-shadow: var(--shadow-card);
}
.thread-detail { display: flex; flex-direction: column; gap: 16px; }
.detail-head {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding-bottom: 14px;
  border-bottom: 1px solid var(--line-soft);
}
.detail-title { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
.detail-actions { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
.detail-actions button, .rename-form button, .merge-form button {
  border: 1px solid var(--line);
  border-radius: var(--r-sm);
  background: var(--card);
  color: var(--accent);
  padding: 5px 12px;
  cursor: pointer;
}
.detail-actions button:hover:not(:disabled),
.rename-form button:hover:not(:disabled),
.merge-form button:hover:not(:disabled) { background: var(--accent-softer); }
.detail-actions button.subtle, .rename-form button.subtle, .merge-form button.subtle {
  color: var(--muted);
  background: transparent;
}
.rename-form, .merge-form { display: flex; flex-direction: column; gap: 10px; }
.rename-form {
  flex-direction: row;
  align-items: center;
  flex-wrap: wrap;
}
.rename-form input {
  flex: 1;
  min-width: 0;
  max-width: 320px;
  padding: 5px 10px;
  border: 1px solid var(--line);
  border-radius: var(--r-sm);
  background: var(--card);
  color: var(--ink);
}
.merge-form { padding-top: 12px; border-top: 1px solid var(--line-soft); }
.merge-hint { color: var(--muted); font-size: var(--text-small); }
.merge-options { display: flex; flex-direction: column; gap: 6px; }
.merge-options label { display: flex; align-items: center; gap: 8px; cursor: pointer; }
.merge-options input[type="checkbox"] {
  width: 16px;
  height: 16px;
  accent-color: var(--accent);
}
.mention-section { display: flex; flex-direction: column; gap: 10px; }
.empty-mentions { color: var(--muted); font-size: var(--text-small); }
.mention-list {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
}
.mention-list li {
  display: flex;
  flex-direction: column;
  gap: 4px;
  padding: 10px 0;
  border-top: 1px solid var(--line-soft);
}
.mention-list li:first-child { border-top: 0; padding-top: 0; }
.mention-head { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
.mention-date {
  border: 0;
  background: transparent;
  color: var(--accent);
  padding: 0;
  cursor: pointer;
  white-space: nowrap;
}
.mention-date:hover { text-decoration: underline; }
.mention-quote { white-space: pre-wrap; }
</style>
