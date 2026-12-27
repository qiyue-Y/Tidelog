<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { getLogicalDate } from "../api/entries";
import { getWeek, type WeekView } from "../api/week";
import MoodFace from "../components/MoodFace.vue";
import { shiftDate } from "../lib/date";
import {
  dayLabel,
  errorMessage,
  formatMonthDay,
  shortDate,
} from "./shared";

const emit = defineEmits<{ goToday: [] }>();

const MOODS = ["很低", "偏低", "一般", "不错", "很好"] as const;

const week = ref<WeekView | null>(null);
const weekStart = ref("");
const currentWeekStart = ref("");
const loadError = ref("");
const busy = ref(false);
const expanded = ref<Record<string, boolean>>({});

const isCurrentWeek = computed(() => weekStart.value === currentWeekStart.value);
const weekMeta = computed(() => {
  if (!week.value) return "";
  const start = week.value.weekStart.slice(0, 4);
  const end = week.value.weekEnd.slice(0, 4);
  return start === end ? start : `${start}–${end}`;
});
const records = computed(
  () =>
    week.value?.days.filter(
      (day) =>
        day.state !== "future" &&
        (day.body.trim() || day.tasks.length || day.mood !== null),
    ) ?? [],
);
const summaryLines = computed(() => week.value?.ai.summary?.body.did ?? []);
const summaryNotes = computed(() => week.value?.ai.summary?.body.threadNotes ?? []);

function errorText(error: unknown): string {
  return errorMessage(error);
}

async function loadWeek(start?: string) {
  if (busy.value) return;
  busy.value = true;
  week.value = null;
  loadError.value = "";
  expanded.value = {};
  try {
    if (!start) {
      currentWeekStart.value = (await getLogicalDate()).weekStart;
    }
    weekStart.value = start || currentWeekStart.value;
    week.value = await getWeek(weekStart.value);
  } catch (error) {
    loadError.value = `读取本周失败：${errorText(error)}`;
  } finally {
    busy.value = false;
  }
}

function toggleDay(date: string) {
  expanded.value[date] = !expanded.value[date];
}

function moodLabel(mood: number): string {
  return MOODS[mood - 1] ?? "";
}

onMounted(() => {
  void loadWeek();
});
</script>

<template>
  <div class="mobile-view mobile-week">
    <header class="week-head">
      <div class="week-title">
        <h1 class="m-h1">
          {{ week ? `${formatMonthDay(week.weekStart)} – ${formatMonthDay(week.weekEnd)}` : "周复盘" }}
        </h1>
        <p class="m-hint week-meta">
          <span>{{ weekMeta }}</span>
          <span v-if="week && isCurrentWeek" class="week-badge">本周尚未结束</span>
        </p>
      </div>
      <div class="week-nav">
        <button
          type="button"
          class="m-icon-btn"
          aria-label="前一周"
          title="前一周"
          :disabled="busy || !week"
          @click="loadWeek(shiftDate(weekStart, -7))"
        >
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M15 6l-6 6 6 6" /></svg>
        </button>
        <button
          type="button"
          class="m-icon-btn"
          aria-label="后一周"
          title="后一周"
          :disabled="busy || !week || weekStart >= currentWeekStart"
          @click="loadWeek(shiftDate(weekStart, 7))"
        >
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9 6l6 6-6 6" /></svg>
        </button>
      </div>
      <button
        v-if="week && !isCurrentWeek"
        type="button"
        class="m-link week-back"
        :disabled="busy"
        @click="loadWeek()"
      >
        回到本周
      </button>
    </header>

    <p v-if="loadError" class="m-error" role="alert">
      {{ loadError }}
      <button type="button" class="m-link" @click="loadWeek(weekStart)">重试</button>
    </p>
    <p v-else-if="!week" class="m-hint" role="status">正在读取这一周…</p>
    <section v-else-if="!records.length" class="m-card empty-week">
      <h2 class="m-section-title">这周还没有记录</h2>
      <p class="m-hint">在电脑端写下这一周，同步后会出现在这里。</p>
      <button type="button" class="m-btn" @click="emit('goToday')">去写今天</button>
    </section>
    <template v-else>
      <section class="m-card summary-card">
        <div class="m-card-head">
          <h2 class="m-section-title">本周做了什么</h2>
        </div>
        <template v-if="week.ai.summary && summaryLines.length">
          <ul class="summary-list">
            <li v-for="(line, index) in summaryLines" :key="index">{{ line }}</li>
          </ul>
          <p v-for="note in summaryNotes" :key="note.id" class="m-hint">
            {{ note.note }}
          </p>
        </template>
        <p v-else-if="week.ai.summary" class="m-hint">（摘要为空）</p>
        <p v-else class="m-hint">电脑端还没有生成本周摘要</p>
      </section>

      <section v-if="week.threads.length" class="m-card">
        <div class="m-card-head">
          <h2 class="m-section-title">本周动过的主题</h2>
        </div>
        <div v-for="thread in week.threads" :key="thread.id" class="thread-row">
          <div class="thread-main">
            <span class="thread-name">{{ thread.name }}</span>
            <span class="m-tag">{{ thread.kind === "event" ? "事件" : "问题" }}</span>
          </div>
          <span class="m-hint">
            提及 {{ thread.mentionCount }} 次 · 最近 {{ shortDate(thread.lastDate) }}
          </span>
        </div>
      </section>

      <section v-if="week.repeatedWords.length" class="m-card">
        <div class="m-card-head">
          <h2 class="m-section-title">反复出现的词</h2>
        </div>
        <div class="word-list">
          <span
            v-for="item in week.repeatedWords"
            :key="item.word"
            class="m-tag"
            :title="item.dates.map(shortDate).join('、')"
          >
            {{ item.word }} · {{ item.count }} 次
          </span>
        </div>
      </section>

      <section class="day-list">
        <h2 class="m-section-title">每日记录</h2>
        <article v-for="day in records" :key="day.date" class="m-card day-card">
          <button
            type="button"
            class="day-head"
            :aria-expanded="!!expanded[day.date]"
            @click="toggleDay(day.date)"
          >
            <span class="day-title">{{ dayLabel(day.date) }}</span>
            <span
              v-if="day.mood"
              class="day-mood"
              role="img"
              :aria-label="`心情：${moodLabel(day.mood)}`"
              :title="moodLabel(day.mood)"
            >
              <MoodFace :level="day.mood - 1" />
            </span>
            <span class="day-toggle">{{ expanded[day.date] ? "收起" : "展开" }}</span>
          </button>
          <template v-if="expanded[day.date]">
            <p v-if="day.body.trim()" class="day-body">{{ day.body }}</p>
            <p v-else class="m-hint">这天没有正文</p>
            <ul v-if="day.tasks.length" class="day-tasks">
              <li v-for="task in day.tasks" :key="task.id">
                {{ task.text }}
                <span v-if="task.stale" class="m-hint">原文已修改</span>
              </li>
            </ul>
          </template>
          <div v-else-if="day.body.trim()" class="day-preview">
            <p class="m-hint day-preview-text">{{ day.body }}</p>
          </div>
        </article>
      </section>
    </template>
  </div>
</template>

<style scoped>
.week-head {
  display: flex;
  align-items: flex-start;
  gap: 2px 10px;
  flex-wrap: wrap;
}

.week-title {
  flex: 1;
  min-width: 0;
}

.week-title .m-h1 {
  font-size: clamp(16px, 5.2vw, 22px);
  line-height: 44px;
  white-space: nowrap;
}

.week-meta {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.week-nav {
  display: flex;
  gap: 2px;
  flex: none;
}

.week-back {
  flex-basis: 100%;
  align-self: flex-start;
  padding: 0;
}

.week-badge {
  padding: 2px 8px;
  border-radius: 999px;
  background: var(--accent-soft);
  color: var(--accent);
  font-size: var(--text-small);
  white-space: nowrap;
}

.empty-week {
  align-items: flex-start;
}

.summary-list {
  margin: 0;
  padding-left: 1.2em;
  display: flex;
  flex-direction: column;
  gap: 6px;
  font-size: 16px;
  line-height: 1.7;
}

.summary-list li::marker {
  color: var(--muted);
}

.thread-row {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
  padding-top: 10px;
  border-top: 1px solid var(--line-soft);
}

.thread-row:first-of-type {
  padding-top: 0;
  border-top: 0;
}

.thread-main {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.thread-name {
  font-size: 16px;
  font-weight: 500;
  overflow-wrap: anywhere;
}

.word-list {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.day-list {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.day-card {
  gap: 10px;
  padding: 0;
}

.day-head {
  min-height: 56px;
  width: 100%;
  padding: 12px 16px;
  border: 0;
  background: transparent;
  color: var(--ink);
  display: flex;
  align-items: center;
  gap: 10px;
  font: inherit;
  text-align: left;
  cursor: pointer;
}

.day-title {
  flex: 1;
  font-size: 16px;
  font-weight: 500;
}

.day-mood {
  display: grid;
  place-items: center;
  color: var(--ink);
}

.day-mood :deep(.mood-face) {
  width: 24px;
  height: 24px;
}

.day-toggle {
  color: var(--accent);
  font-size: var(--text-small);
  white-space: nowrap;
}

.day-body {
  margin: 0;
  padding: 0 16px 16px;
  font-size: 16px;
  line-height: 1.8;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}

.day-preview {
  padding: 0 16px 14px;
  overflow: hidden;
}

.day-preview-text {
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
}

.day-tasks {
  margin: 0;
  padding: 0 16px 16px 34px;
  display: flex;
  flex-direction: column;
  gap: 6px;
  font-size: var(--text-small);
  line-height: 1.6;
}

.day-tasks li::marker {
  color: var(--muted);
}
</style>
