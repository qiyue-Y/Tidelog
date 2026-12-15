<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from "vue";

const props = defineProps<{
  value: string;
  max: string;
  disabled?: boolean;
}>();

const emit = defineEmits<{
  select: [date: string];
}>();

const weekdays = ["一", "二", "三", "四", "五", "六", "日"];

const rootEl = ref<HTMLElement | null>(null);
const triggerEl = ref<HTMLButtonElement | null>(null);
const open = ref(false);
const viewYear = ref(2000);
const viewMonth = ref(1);
const focusDate = ref("");

function pad(value: number): string {
  return String(value).padStart(2, "0");
}

function parseKey(key: string): Date | null {
  const [year, month, day] = key.split("-").map(Number);
  if (!year || !month || !day) return null;
  const date = new Date(year, month - 1, day, 12);
  if (
    date.getFullYear() !== year ||
    date.getMonth() !== month - 1 ||
    date.getDate() !== day
  ) {
    return null;
  }
  return date;
}

function keyOf(date: Date): string {
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

function addDays(key: string, days: number): string {
  const date = parseKey(key);
  if (!date) return key;
  date.setDate(date.getDate() + days);
  return keyOf(date);
}

function addMonths(key: string, months: number): string {
  const date = parseKey(key);
  if (!date) return key;
  const day = date.getDate();
  date.setDate(1);
  date.setMonth(date.getMonth() + months);
  const lastDay = new Date(date.getFullYear(), date.getMonth() + 1, 0).getDate();
  date.setDate(Math.min(day, lastDay));
  return keyOf(date);
}

function setViewFrom(key: string) {
  const date = parseKey(key);
  if (!date) return;
  viewYear.value = date.getFullYear();
  viewMonth.value = date.getMonth() + 1;
}

const monthLabel = computed(() => `${viewYear.value} 年 ${viewMonth.value} 月`);

const canNextMonth = computed(() => {
  const firstOfMonth = `${viewYear.value}-${pad(viewMonth.value)}-01`;
  return addMonths(firstOfMonth, 1) <= props.max;
});

const cells = computed(() => {
  const first = new Date(viewYear.value, viewMonth.value - 1, 1, 12);
  const offset = (first.getDay() + 6) % 7;
  const daysInMonth = new Date(viewYear.value, viewMonth.value, 0).getDate();
  const list: Array<{
    key: string;
    date: string | null;
    day: number;
    label: string;
    selected: boolean;
    today: boolean;
    future: boolean;
  }> = [];
  for (let i = 0; i < offset; i += 1) {
    list.push({ key: `blank-${i}`, date: null, day: 0, label: "", selected: false, today: false, future: false });
  }
  for (let day = 1; day <= daysInMonth; day += 1) {
    const date = new Date(viewYear.value, viewMonth.value - 1, day, 12);
    const key = keyOf(date);
    list.push({
      key,
      date: key,
      day,
      label: `${key} 周${weekdays[(date.getDay() + 6) % 7]}`,
      selected: key === props.value,
      today: key === props.max,
      future: key > props.max,
    });
  }
  return list;
});

function focusDay(date: string) {
  focusDate.value = date;
  if (date.slice(0, 7) !== `${viewYear.value}-${pad(viewMonth.value)}`) {
    setViewFrom(date);
  }
  nextTick(() => {
    rootEl.value
      ?.querySelector<HTMLButtonElement>(`[data-date="${date}"]`)
      ?.focus();
  });
}

function openPicker() {
  if (props.disabled) return;
  const start = parseKey(props.value) ? props.value : props.max;
  focusDate.value = start;
  setViewFrom(start);
  open.value = true;
  document.addEventListener("mousedown", onOutside, true);
  document.addEventListener("keydown", onDocumentKeydown, true);
  nextTick(() => {
    rootEl.value
      ?.querySelector<HTMLButtonElement>(`[data-date="${focusDate.value}"]`)
      ?.focus();
  });
}

function closePicker(returnFocus = false) {
  if (!open.value) return;
  open.value = false;
  document.removeEventListener("mousedown", onOutside, true);
  document.removeEventListener("keydown", onDocumentKeydown, true);
  if (returnFocus) triggerEl.value?.focus();
}

function toggle() {
  if (open.value) closePicker();
  else openPicker();
}

function onOutside(event: MouseEvent) {
  if (!rootEl.value?.contains(event.target as Node)) closePicker();
}

function onDocumentKeydown(event: KeyboardEvent) {
  if (event.key === "Escape") {
    event.preventDefault();
    closePicker(true);
  }
}

function shiftMonth(delta: number) {
  if (delta > 0 && !canNextMonth.value) return;
  const firstOfMonth = `${viewYear.value}-${pad(viewMonth.value)}-01`;
  setViewFrom(addMonths(firstOfMonth, delta));
}

function pick(date: string) {
  if (date > props.max) return;
  emit("select", date);
  closePicker(true);
}

function onGridKeydown(event: KeyboardEvent) {
  if (!focusDate.value) return;
  let next = "";
  switch (event.key) {
    case "ArrowLeft":
      next = addDays(focusDate.value, -1);
      break;
    case "ArrowRight":
      next = addDays(focusDate.value, 1);
      break;
    case "ArrowUp":
      next = addDays(focusDate.value, -7);
      break;
    case "ArrowDown":
      next = addDays(focusDate.value, 7);
      break;
    case "PageUp":
      next = addMonths(focusDate.value, -1);
      break;
    case "PageDown":
      next = addMonths(focusDate.value, 1);
      break;
    default:
      return;
  }
  event.preventDefault();
  if (next > props.max) return;
  focusDay(next);
}

watch(
  () => props.disabled,
  (disabled) => {
    if (disabled) closePicker();
  },
);

onBeforeUnmount(() => {
  document.removeEventListener("mousedown", onOutside, true);
  document.removeEventListener("keydown", onDocumentKeydown, true);
});
</script>

<template>
  <div ref="rootEl" class="picker">
    <button
      ref="triggerEl"
      class="icon-button"
      type="button"
      :disabled="disabled"
      aria-label="选择日期"
      aria-haspopup="dialog"
      :aria-expanded="open"
      @click="toggle"
    >
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <rect x="3" y="5" width="18" height="16" rx="2" />
        <path d="M8 3v4M16 3v4M3 10h18" />
      </svg>
    </button>

    <div v-if="open" class="popover" role="dialog" aria-label="选择日期">
      <div class="head">
        <button
          class="icon-button small"
          type="button"
          aria-label="上个月"
          @click="shiftMonth(-1)"
        >
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path d="M15 6l-6 6 6 6" />
          </svg>
        </button>
        <span class="title">{{ monthLabel }}</span>
        <button
          class="icon-button small"
          type="button"
          aria-label="下个月"
          :disabled="!canNextMonth"
          @click="shiftMonth(1)"
        >
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path d="M9 6l6 6-6 6" />
          </svg>
        </button>
      </div>

      <div class="weekdays" aria-hidden="true">
        <span v-for="weekday in weekdays" :key="weekday">{{ weekday }}</span>
      </div>

      <div class="grid" role="group" aria-label="日期" @keydown="onGridKeydown">
        <template v-for="cell in cells" :key="cell.key">
          <span v-if="!cell.date" class="cell blank" aria-hidden="true"></span>
          <button
            v-else
            class="cell day"
            :class="{ selected: cell.selected, today: cell.today, future: cell.future }"
            type="button"
            :data-date="cell.date"
            :disabled="cell.future"
            :tabindex="cell.date === focusDate ? 0 : -1"
            :aria-label="cell.label"
            :aria-pressed="cell.selected"
            @click="pick(cell.date)"
            @focus="focusDate = cell.date"
          >
            {{ cell.day }}
          </button>
        </template>
      </div>
    </div>
  </div>
</template>

<style scoped>
.picker {
  position: relative;
  flex: none;
}
.popover {
  position: absolute;
  top: calc(100% + 8px);
  left: 0;
  z-index: 30;
  width: 268px;
  padding: 12px;
  background: var(--card);
  border: 1px solid var(--line-soft);
  border-radius: 12px;
  box-shadow: 0 12px 32px rgba(0, 0, 0, 0.12);
  animation: pop-in 0.14s var(--ease);
}
@keyframes pop-in {
  from {
    opacity: 0;
    transform: translateY(-4px);
  }
  to {
    opacity: 1;
    transform: none;
  }
}
.head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 6px;
}
.title {
  font-size: var(--text-small);
  font-weight: 600;
}
.icon-button.small {
  width: 28px;
  height: 28px;
}
.icon-button.small svg {
  width: 16px;
  height: 16px;
}
.weekdays,
.grid {
  display: grid;
  grid-template-columns: repeat(7, 1fr);
}
.weekdays span {
  height: 28px;
  display: grid;
  place-items: center;
  font-size: var(--text-small);
  color: var(--muted);
}
.cell {
  height: 32px;
  display: grid;
  place-items: center;
  margin: 0;
  padding: 0;
  border: 0;
  border-radius: 8px;
  background: none;
  color: var(--ink);
  font: inherit;
  font-size: var(--text-small);
}
button.cell {
  cursor: pointer;
  transition: background-color 0.12s ease;
}
button.cell:hover:not(:disabled) {
  background: var(--accent-softer);
}
.day.selected {
  background: var(--accent);
  color: var(--accent-ink);
  font-weight: 600;
}
.day.today:not(.selected) {
  box-shadow: inset 0 0 0 1px var(--accent);
}
.day.future {
  opacity: 0.3;
  cursor: not-allowed;
}
@media (prefers-reduced-motion: reduce) {
  .popover {
    animation: none;
  }
}
</style>
