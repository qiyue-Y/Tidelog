<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from "vue";

type Option = { value: string; label: string; disabled?: boolean };

const props = defineProps<{
  modelValue: string;
  options: Option[];
  menuLabel: string;
  placeholder?: string;
  align?: "left" | "right";
  disabled?: boolean;
}>();

const emit = defineEmits<{ "update:modelValue": [value: string] }>();

const rootEl = ref<HTMLElement | null>(null);
const triggerEl = ref<HTMLButtonElement | null>(null);
const open = ref(false);
const activeValue = ref("");

const selected = computed(() =>
  props.options.find((option) => option.value === props.modelValue),
);
const label = computed(() => selected.value?.label ?? props.placeholder ?? "");
const enabled = computed(() => props.options.filter((option) => !option.disabled));

function focusActive() {
  rootEl.value
    ?.querySelector<HTMLButtonElement>(
      `[role="option"][data-value="${CSS.escape(activeValue.value)}"]`,
    )
    ?.focus();
}

function openMenu() {
  if (props.disabled || open.value) return;
  open.value = true;
  activeValue.value =
    selected.value && !selected.value.disabled
      ? selected.value.value
      : enabled.value[0]?.value ?? "";
  document.addEventListener("mousedown", onOutside, true);
  document.addEventListener("keydown", onDocumentKeydown, true);
  void nextTick(focusActive);
}

function closeMenu(returnFocus = false) {
  if (!open.value) return;
  open.value = false;
  document.removeEventListener("mousedown", onOutside, true);
  document.removeEventListener("keydown", onDocumentKeydown, true);
  if (returnFocus) triggerEl.value?.focus();
}

function toggle() {
  if (open.value) closeMenu();
  else openMenu();
}

function onOutside(event: MouseEvent) {
  if (!rootEl.value?.contains(event.target as Node)) closeMenu();
}

function onDocumentKeydown(event: KeyboardEvent) {
  if (event.key === "Escape") {
    event.preventDefault();
    closeMenu(true);
  }
}

function choose(option: Option) {
  if (option.disabled) return;
  emit("update:modelValue", option.value);
  closeMenu(true);
}

function onTriggerKeydown(event: KeyboardEvent) {
  if (event.key === "ArrowDown") {
    event.preventDefault();
    openMenu();
  }
}

function move(delta: number) {
  const list = enabled.value;
  if (!list.length) return;
  const index = list.findIndex((option) => option.value === activeValue.value);
  activeValue.value = list[(index + delta + list.length) % list.length].value;
  void nextTick(focusActive);
}

function onMenuKeydown(event: KeyboardEvent) {
  if (event.key === "ArrowDown") {
    event.preventDefault();
    move(1);
  } else if (event.key === "ArrowUp") {
    event.preventDefault();
    move(-1);
  } else if (event.key === "Home") {
    event.preventDefault();
    activeValue.value = enabled.value[0]?.value ?? "";
    void nextTick(focusActive);
  } else if (event.key === "End") {
    event.preventDefault();
    activeValue.value = enabled.value[enabled.value.length - 1]?.value ?? "";
    void nextTick(focusActive);
  } else if (event.key === "Tab") {
    closeMenu();
  }
}

watch(
  () => props.disabled,
  (disabled) => {
    if (disabled) closeMenu();
  },
);

onBeforeUnmount(() => {
  document.removeEventListener("mousedown", onOutside, true);
  document.removeEventListener("keydown", onDocumentKeydown, true);
});
</script>

<template>
  <div ref="rootEl" class="select-menu" :class="align ?? 'left'">
    <button
      ref="triggerEl"
      type="button"
      class="trigger"
      :class="{ open }"
      :disabled="disabled"
      :aria-label="menuLabel"
      aria-haspopup="listbox"
      :aria-expanded="open"
      @click="toggle"
      @keydown="onTriggerKeydown"
    >
      <span class="label">{{ label }}</span>
      <svg class="chevron" viewBox="0 0 24 24" aria-hidden="true"><path d="M6 9l6 6 6-6" /></svg>
    </button>
    <ul v-if="open" class="menu" role="listbox" :aria-label="menuLabel" @keydown="onMenuKeydown">
      <li v-for="option in options" :key="option.value" role="none">
        <button
          type="button"
          role="option"
          :data-value="option.value"
          :aria-selected="option.value === modelValue"
          :disabled="option.disabled"
          :tabindex="option.value === activeValue ? 0 : -1"
          :class="{ selected: option.value === modelValue }"
          @click="choose(option)"
          @focus="activeValue = option.value"
        >
          {{ option.label }}
        </button>
      </li>
    </ul>
  </div>
</template>

<style scoped>
.select-menu {
  position: relative;
  display: inline-flex;
  max-width: 100%;
  font-size: var(--text-small);
}
.trigger {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  max-width: 100%;
  padding: 5px 10px;
  border: 1px solid var(--line);
  border-radius: var(--r-sm);
  background: var(--card);
  color: var(--accent);
  font: inherit;
  cursor: pointer;
}
.trigger:hover:enabled { background: var(--accent-softer); }
.trigger:disabled { opacity: 0.55; cursor: not-allowed; }
.label { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.chevron {
  flex: none;
  width: 14px;
  height: 14px;
  stroke: currentColor;
  fill: none;
  stroke-width: 1.8;
  stroke-linecap: round;
  stroke-linejoin: round;
  transition: transform 0.14s var(--ease);
}
.trigger.open .chevron { transform: rotate(180deg); }
.menu {
  position: absolute;
  top: calc(100% + 6px);
  left: 0;
  z-index: 20;
  min-width: 100%;
  width: max-content;
  max-width: 280px;
  max-height: 260px;
  margin: 0;
  padding: 5px;
  overflow: auto;
  list-style: none;
  border: 1px solid var(--line);
  border-radius: var(--r-md);
  background: var(--card);
  box-shadow: var(--shadow-pop);
}
.select-menu.right .menu { left: auto; right: 0; }
.menu button {
  display: block;
  width: 100%;
  padding: 6px 10px;
  border: 0;
  border-radius: var(--r-sm);
  background: transparent;
  color: var(--ink);
  font: inherit;
  text-align: left;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  cursor: pointer;
}
.menu button:hover:not(:disabled),
.menu button:focus-visible { background: var(--accent-softer); }
.menu button:focus-visible { outline-offset: -2px; }
.menu button.selected { color: var(--accent); background: var(--accent-soft); font-weight: 500; }
.menu button:disabled { color: var(--muted); cursor: not-allowed; opacity: 0.7; }
@media (prefers-reduced-motion: reduce) {
  .chevron { transition: none; }
}
</style>
