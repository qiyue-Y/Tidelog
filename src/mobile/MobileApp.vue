<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import { getSettings, setSettings } from "../api/settings";
import {
  resolveTheme,
  resolveThemePreference,
  THEME_KEY,
  type Theme,
  type ThemePreference,
} from "../lib/theme";
import MobileSettings from "./MobileSettings.vue";
import MobileToday from "./MobileToday.vue";
import MobileWeek from "./MobileWeek.vue";
import { errorMessage } from "./shared";
import { initAppUpdate, updateHasAvailable } from "./useAppUpdate";

type Tab = "today" | "week" | "settings";

const darkQuery = window.matchMedia("(prefers-color-scheme: dark)");
const legacyTheme = localStorage.getItem(THEME_KEY);
const themePreference = ref<ThemePreference>(
  resolveThemePreference(null, legacyTheme),
);
const theme = ref<Theme>(resolveTheme(themePreference.value, darkQuery.matches));
const themeError = ref("");
const tab = ref<Tab>("today");
const todayRef = ref<InstanceType<typeof MobileToday> | null>(null);
const switching = ref(false);
let themeTouched = false;

function applyTheme(next: Theme) {
  theme.value = next;
  document.documentElement.dataset.theme = next;
}

async function loadThemeSettings() {
  try {
    const settings = await getSettings();
    if (themeTouched) return;
    const preference = resolveThemePreference(settings.theme, legacyTheme);
    themePreference.value = preference;
    applyTheme(resolveTheme(preference, darkQuery.matches));
    localStorage.removeItem(THEME_KEY);
    if (settings.theme !== preference) {
      await setSettings({ theme: preference });
    }
    themeError.value = "";
  } catch (error) {
    themeError.value = errorMessage(error);
  }
}

async function changeTheme(next: ThemePreference) {
  themeTouched = true;
  themePreference.value = next;
  applyTheme(resolveTheme(next, darkQuery.matches));
  try {
    await setSettings({ theme: next });
    themeError.value = "";
  } catch (error) {
    themeError.value = errorMessage(error);
  }
}

function handleSystemThemeChange() {
  if (themePreference.value === "system") {
    applyTheme(darkQuery.matches ? "dark" : "light");
  }
}

async function switchTab(next: Tab) {
  if (next === tab.value || switching.value) return;
  if (tab.value === "today") {
    switching.value = true;
    let saved = true;
    try {
      saved = (await todayRef.value?.flushSave()) ?? true;
    } finally {
      switching.value = false;
    }
    if (!saved) return;
  }
  tab.value = next;
}

onMounted(() => {
  document.documentElement.dataset.theme = theme.value;
  darkQuery.addEventListener("change", handleSystemThemeChange);
  void loadThemeSettings();
  initAppUpdate();
});

onBeforeUnmount(() => {
  darkQuery.removeEventListener("change", handleSystemThemeChange);
});
</script>

<template>
  <div class="mobile-app">
    <main class="mobile-main">
      <MobileToday v-if="tab === 'today'" ref="todayRef" />
      <MobileWeek v-else-if="tab === 'week'" @go-today="switchTab('today')" />
      <MobileSettings
        v-else
        :theme-preference="themePreference"
        :theme-error="themeError"
        @change-theme="changeTheme"
        @go-today="switchTab('today')"
      />
    </main>
    <nav class="mobile-nav" aria-label="主导航">
      <button
        type="button"
        :aria-current="tab === 'today' ? 'page' : undefined"
        @click="switchTab('today')"
      >
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <circle cx="12" cy="12" r="4" />
          <path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" />
        </svg>
        <span>今天</span>
      </button>
      <button
        type="button"
        :aria-current="tab === 'week' ? 'page' : undefined"
        @click="switchTab('week')"
      >
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <rect x="3" y="5" width="18" height="16" rx="2" />
          <path d="M8 3v4M16 3v4M3 10h18" />
        </svg>
        <span>本周</span>
      </button>
      <button
        type="button"
        :aria-current="tab === 'settings' ? 'page' : undefined"
        @click="switchTab('settings')"
      >
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <circle cx="12" cy="12" r="3" />
          <path d="M19.4 15a1.7 1.7 0 0 0 .3 1.9l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.9-.3 1.7 1.7 0 0 0-1 1.6V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.6 1.7 1.7 0 0 0-1.9.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.9 1.7 1.7 0 0 0-1.6-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.6-1.1 1.7 1.7 0 0 0-.3-1.9l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.9.3H9a1.7 1.7 0 0 0 1-1.6V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.6 1.7 1.7 0 0 0 1.9-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.9V9a1.7 1.7 0 0 0 1.6 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z" />
        </svg>
        <span>设置</span>
        <span
          v-if="updateHasAvailable"
          class="nav-dot"
          role="status"
          aria-label="有可用更新"
        ></span>
      </button>
    </nav>
  </div>
</template>
