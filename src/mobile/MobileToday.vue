<script setup lang="ts">
import { nextTick, onBeforeUnmount, onMounted, ref } from "vue";
import { getEntry, getLogicalDate, saveEntry } from "../api/entries";
import MoodFace from "../components/MoodFace.vue";
import { WEEKDAYS, errorMessage } from "./shared";

const MOODS = ["很低", "偏低", "一般", "不错", "很好"] as const;

const today = ref("");
const dateLabel = ref("—");
const weekday = ref("");
const year = ref("");
const lateHint = ref(false);
const bodyText = ref("");
const mood = ref<number | null>(null);
const originalPlan = ref("");
const loadState = ref<"loading" | "ready" | "error">("loading");
const loadError = ref("");
const saveError = ref("");
const bodyEl = ref<HTMLTextAreaElement | null>(null);

let saveTimer: number | null = null;
let savePromise: Promise<boolean> | null = null;
let clockTimer: number | null = null;
let dirty = false;

function formatDate(key: string): { label: string; weekday: string; year: string } {
  const [y, m, d] = key.split("-").map(Number);
  if (!y || !m || !d) return { label: "—", weekday: "", year: "" };
  const date = new Date(y, m - 1, d);
  return {
    label: `${m} 月 ${d} 日`,
    weekday: WEEKDAYS[date.getDay()] ?? "",
    year: String(y),
  };
}

function autoGrow() {
  const el = bodyEl.value;
  if (!el) return;
  el.style.height = "auto";
  el.style.height = `${Math.max(el.scrollHeight, 180)}px`;
}

async function load() {
  loadState.value = "loading";
  loadError.value = "";
  saveError.value = "";
  try {
    const logical = await getLogicalDate();
    today.value = logical.date;
    const formatted = formatDate(logical.date);
    dateLabel.value = formatted.label;
    weekday.value = formatted.weekday;
    year.value = formatted.year;
    lateHint.value = new Date().getHours() < 4;
    const entry = await getEntry(logical.date);
    bodyText.value = entry?.body ?? "";
    mood.value = entry?.mood ?? null;
    originalPlan.value = entry?.plan ?? "";
    dirty = false;
    loadState.value = "ready";
    await nextTick();
    autoGrow();
  } catch (error) {
    loadState.value = "error";
    loadError.value = errorMessage(error);
  }
}

function markDirty() {
  dirty = true;
  saveError.value = "";
  if (saveTimer !== null) window.clearTimeout(saveTimer);
  saveTimer = window.setTimeout(() => {
    saveTimer = null;
    void saveNow();
  }, 800);
}

function onInput(event: Event) {
  if (loadState.value !== "ready") return;
  bodyText.value = (event.target as HTMLTextAreaElement).value;
  autoGrow();
  markDirty();
}

function pickMood(level: number) {
  if (loadState.value !== "ready") return;
  mood.value = mood.value === level + 1 ? null : level + 1;
  markDirty();
}

async function saveNow(): Promise<boolean> {
  if (saveTimer !== null) {
    window.clearTimeout(saveTimer);
    saveTimer = null;
  }
  if (loadState.value !== "ready" || !today.value) return true;
  if (savePromise) {
    await savePromise;
    if (dirty) return saveNow();
    return true;
  }
  if (!dirty) return true;
  dirty = false;
  const snapshot = {
    date: today.value,
    body: bodyText.value,
    mood: mood.value,
    plan: originalPlan.value,
  };
  savePromise = (async () => {
    try {
      await saveEntry(snapshot);
      saveError.value = "";
      return true;
    } catch (error) {
      dirty = true;
      saveError.value = `保存失败：${errorMessage(error)}`;
      return false;
    } finally {
      savePromise = null;
    }
  })();
  const ok = await savePromise;
  if (ok && dirty) markDirty();
  return ok;
}

function onVisibilityChange() {
  if (document.visibilityState === "hidden") void saveNow();
}

function onPageHide() {
  void saveNow();
}

function onWindowBlur() {
  void saveNow();
}

onMounted(() => {
  document.addEventListener("visibilitychange", onVisibilityChange);
  window.addEventListener("pagehide", onPageHide);
  window.addEventListener("blur", onWindowBlur);
  clockTimer = window.setInterval(() => {
    lateHint.value = new Date().getHours() < 4;
  }, 60_000);
  void load();
});

onBeforeUnmount(() => {
  document.removeEventListener("visibilitychange", onVisibilityChange);
  window.removeEventListener("pagehide", onPageHide);
  window.removeEventListener("blur", onWindowBlur);
  if (clockTimer !== null) window.clearInterval(clockTimer);
  if (saveTimer !== null) window.clearTimeout(saveTimer);
  void saveNow();
});

defineExpose({ flushSave: saveNow });
</script>

<template>
  <div class="mobile-view mobile-today">
    <header class="today-head">
      <div>
        <h1 class="m-h1">{{ dateLabel }}</h1>
        <p class="m-hint">{{ [year, weekday].filter(Boolean).join(" · ") }}</p>
      </div>
      <span v-if="lateHint" class="late-hint">凌晨记录会归到昨天</span>
    </header>

    <p v-if="loadError" class="m-error" role="alert">
      {{ loadError }}
      <button type="button" class="m-link" @click="load">重试</button>
    </p>
    <p v-else-if="loadState === 'loading'" class="m-hint" role="status">
      正在读取今天…
    </p>
    <template v-else>
      <section class="m-card today-card">
        <div class="mood-row" role="group" aria-label="今天的心情">
          <button
            v-for="(label, index) in MOODS"
            :key="label"
            type="button"
            class="mood-btn"
            :class="{ active: mood === index + 1 }"
            :aria-label="label"
            :aria-pressed="mood === index + 1"
            :title="label"
            @click="pickMood(index)"
          >
            <MoodFace :level="index" />
          </button>
        </div>
        <textarea
          ref="bodyEl"
          class="today-body"
          :value="bodyText"
          placeholder="今天想记点什么？"
          aria-label="今天正文"
          :disabled="loadState !== 'ready'"
          @input="onInput"
          @blur="saveNow"
        ></textarea>
      </section>
      <p v-if="saveError" class="m-error" role="status">
        {{ saveError }}
        <button type="button" class="m-link" @click="saveNow">重试</button>
      </p>
    </template>
  </div>
</template>

<style scoped>
.today-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
}

.late-hint {
  padding: 3px 10px;
  border-radius: 999px;
  background: var(--accent-soft);
  color: var(--accent);
  font-size: var(--text-small);
  white-space: nowrap;
}

.today-card {
  gap: 14px;
}

.today-card:focus-within {
  border-color: color-mix(in srgb, var(--accent) 35%, var(--line));
}

.mood-row {
  display: flex;
  justify-content: space-between;
  gap: 8px;
}

.mood-btn {
  width: 48px;
  height: 48px;
  display: grid;
  place-items: center;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: var(--muted);
  cursor: pointer;
}

.mood-btn :deep(.mood-face) {
  width: 28px;
  height: 28px;
}

.mood-btn.active {
  color: var(--accent);
  background: var(--accent-soft);
}

.today-body {
  width: 100%;
  min-height: 180px;
  border: 0;
  outline: none;
  background: transparent;
  resize: none;
  overflow: hidden;
  color: var(--ink);
  font: inherit;
  font-size: 17px;
  line-height: 1.8;
}

.today-body::placeholder {
  color: var(--muted);
}

.today-body:disabled {
  opacity: 0.6;
}
</style>
