<script setup lang="ts">
import { onMounted, ref } from "vue";
import { ping } from "./api/ping";
import { resolveTheme, THEME_KEY, type Theme } from "./lib/theme";

type PingState = "checking" | "ok" | "error";

const now = new Date();
const weekdays = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"];
const dateLabel = `${now.getMonth() + 1} 月 ${now.getDate()} 日`;
const weekday = weekdays[now.getDay()];

const theme = ref<Theme>(
  resolveTheme(
    localStorage.getItem(THEME_KEY),
    window.matchMedia("(prefers-color-scheme: dark)").matches,
  ),
);
const isRest = ref(false);
const mood = ref<number | null>(null);
const moods = ["很低", "偏低", "一般", "不错", "很好"] as const;
const pingState = ref<PingState>("checking");
const pingText = ref("连接中");
const pingTitle = ref("正在检查 Rust 通道");

function setTheme(next: Theme, persist = true) {
  theme.value = next;
  document.documentElement.dataset.theme = next;
  if (persist) localStorage.setItem(THEME_KEY, next);
}

function toggleTheme() {
  setTheme(theme.value === "dark" ? "light" : "dark");
}

function toggleRest() {
  isRest.value = !isRest.value;
}

function pickMood(index: number) {
  mood.value = mood.value === index ? null : index;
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
    const message = error instanceof Error ? error.message : String(error);
    pingTitle.value = `${message}；点击重试`;
  }
}

onMounted(() => {
  document.documentElement.dataset.theme = theme.value;
  void checkPing();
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
          :title="theme === 'dark' ? '切换到浅色' : '切换到暗色'"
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
          <button class="nav-item" type="button" aria-current="page">
            <svg viewBox="0 0 24 24">
              <circle cx="12" cy="12" r="4" />
              <path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" />
            </svg>
            今天
          </button>
          <button class="nav-item" type="button" disabled title="第 2 轮">
            <svg viewBox="0 0 24 24">
              <rect x="3" y="5" width="18" height="16" rx="2" />
              <path d="M8 3v4M16 3v4M3 10h18" />
            </svg>
            本周
          </button>
          <button class="nav-item" type="button" disabled title="第 3 轮">
            <svg viewBox="0 0 24 24">
              <path d="M10 13a5 5 0 0 0 7.5.5l2-2a5 5 0 0 0-7-7l-1.2 1.2" />
              <path d="M14 11a5 5 0 0 0-7.5-.5l-2 2a5 5 0 0 0 7 7l1.2-1.2" />
            </svg>
            线
          </button>
          <button class="nav-item" type="button" disabled title="第 2 轮">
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
          <p>没有账号，也不上传。第 1 轮暂不落盘。</p>
        </div>
      </aside>

      <main class="content">
        <div class="page">
          <div class="day-row">
            <div class="day">
              <h1>{{ dateLabel }}</h1>
              <span class="wd">{{ weekday }}</span>
            </div>
            <div class="day-actions">
              <button
                id="rest"
                class="switch"
                role="switch"
                type="button"
                :aria-checked="isRest"
                @click="toggleRest"
              >
                <span class="track"></span>
                <span>{{ isRest ? "休息日" : "今天休息" }}</span>
              </button>
            </div>
          </div>

          <section class="card entry">
            <div class="card-head"><span class="label">今天</span></div>
            <div
              class="body"
              contenteditable="true"
              spellcheck="false"
              role="textbox"
              aria-multiline="true"
              aria-label="今天的正文"
              data-placeholder="今天干了啥"
              :style="{ opacity: isRest ? 0.55 : 1 }"
            ></div>
            <div class="entry-foot">
              <button class="btn" type="button" disabled title="第 2 轮接入 AI 提取">
                提取任务
              </button>
              <span class="foot-hint">第 2 轮接入 AI 提取</span>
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
                  @click="pickMood(index)"
                >
                  {{ item }}
                </button>
              </div>
            </section>

            <section class="card plan-card">
              <div class="card-head"><span class="label">计划</span></div>
              <div
                class="plan"
                contenteditable="true"
                spellcheck="false"
                role="textbox"
                aria-multiline="true"
                aria-label="明天的计划"
                data-placeholder="明天想干点什么（可空）"
              ></div>
            </section>

            <section class="card tasks-card">
              <div class="card-head">
                <span class="label">任务条目</span><span class="count">0 条</span>
              </div>
              <p class="empty">还没有任务条目。</p>
            </section>
          </div>

          <p class="proto-note">第 1 轮：窗口、侧栏与 Rust 通道已接通；数据暂不落盘。</p>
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
  font-size: 11.5px;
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
  font-size: 11.5px;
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
  font-size: 12.5px;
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
  font-size: 10.5px;
  color: var(--muted);
  letter-spacing: 0.08em;
  padding: 6px 10px;
  font-weight: 600;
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
  font-weight: 600;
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
  font-size: 11px;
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
  align-items: flex-end;
  gap: 18px;
  margin-bottom: 20px;
}
.day {
  display: flex;
  align-items: baseline;
  gap: 10px;
  min-width: 0;
}
.day h1 {
  margin: 0;
  font-family: var(--font-display);
  font-size: 38px;
  line-height: 1.08;
  letter-spacing: -0.035em;
  font-weight: 600;
  white-space: nowrap;
}
.wd {
  font-size: 14.5px;
  color: var(--muted);
  font-weight: 500;
}
.day-actions {
  margin-left: auto;
  display: flex;
  align-items: center;
  gap: 16px;
  padding-bottom: 4px;
}

.card {
  background: var(--card);
  border: 1px solid var(--line-soft);
  border-radius: var(--r-lg);
  box-shadow: var(--shadow-card);
  transition: background-color 0.18s ease, border-color 0.18s ease, box-shadow 0.18s ease;
}
.label {
  font-size: 11.5px;
  font-weight: 600;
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
  font-size: 10.5px;
  color: var(--muted);
  background: var(--surface);
  border-radius: 999px;
  padding: 2px 7px;
}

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
  transition: opacity 0.18s ease;
}
.body:empty::before,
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
  opacity: 0.5;
  cursor: not-allowed;
  box-shadow: none;
}
.btn:not(:disabled):hover {
  background: color-mix(in srgb, var(--accent) 86%, var(--ink));
  transform: translateY(-1px);
}
.btn:not(:disabled):active { transform: translateY(1px) scale(0.985); }
.foot-hint { font-size: 11.5px; color: var(--muted); }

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
  font-size: 12.5px;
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
  box-shadow: 0 1px 2px rgba(38, 37, 30, 0.12);
}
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
}
.empty {
  margin: 6px 0 0;
  font-size: 13.5px;
  color: var(--muted);
}
.proto-note {
  margin: 24px 0 0;
  font-size: 11.5px;
  color: var(--muted);
}

@media (max-width: 1080px) {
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
    font-size: 10px;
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
  .mood button { height: 38px; font-size: 11.5px; }
  .proto-note { margin-top: 18px; }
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