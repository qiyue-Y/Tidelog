<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import { getSettings, setSettings } from "../api/settings";
import {
  cancelPair,
  getSyncState,
  listConflictCopies,
  previewSync as previewSyncPlan,
  requestPair,
  resolveConflictCopy,
  runSync,
  type ConflictCopy,
  type SyncPreview,
  type SyncState,
} from "../api/sync";
import type { ThemePreference } from "../lib/theme";
import {
  errorMessage,
  formatSyncBytes,
  formatSyncTime,
} from "./shared";

const props = defineProps<{
  themePreference: ThemePreference;
  themeError: string;
}>();

const emit = defineEmits<{
  changeTheme: [value: ThemePreference];
  goToday: [];
}>();

const THEME_OPTIONS: Array<{ value: ThemePreference; label: string }> = [
  { value: "system", label: "跟随系统" },
  { value: "light", label: "浅色" },
  { value: "dark", label: "暗色" },
];

const deviceName = ref("");
const deviceNameError = ref("");
const syncState = ref<SyncState | null>(null);
const syncBusy = ref<"" | "pair" | "sync" | "copy">("");
const syncError = ref("");
const syncPollError = ref("");
const syncMessage = ref("");
const addrInput = ref("");
const syncPreview = ref<SyncPreview | null>(null);
const conflicts = ref<ConflictCopy[]>([]);
const expandedConflict = ref("");

let syncPollTimer: number | null = null;
let deviceNameTimer: number | null = null;
let syncPolling = false;

function scheduleDeviceNameSave() {
  if (deviceNameTimer !== null) window.clearTimeout(deviceNameTimer);
  deviceNameTimer = window.setTimeout(() => {
    deviceNameTimer = null;
    void saveDeviceName();
  }, 600);
}

async function saveDeviceName() {
  if (deviceNameTimer !== null) {
    window.clearTimeout(deviceNameTimer);
    deviceNameTimer = null;
  }
  const value = deviceName.value.trim();
  if (value.length < 1 || value.length > 40) {
    deviceNameError.value = "设备名需为 1..=40 个字符";
    return;
  }
  deviceNameError.value = "";
  try {
    await setSettings({ theme: props.themePreference, deviceName: value });
    await refreshSyncState();
  } catch (error) {
    deviceNameError.value = errorMessage(error);
  }
}

async function refreshSyncState() {
  if (syncPolling) return;
  syncPolling = true;
  try {
    const next = await getSyncState();
    syncState.value = next;
    if (!addrInput.value && next.peer?.lastAddr) {
      addrInput.value = next.peer.lastAddr;
    }
    syncPollError.value = "";
    if (next.unresolvedConflicts > 0) {
      conflicts.value = await listConflictCopies();
    } else {
      conflicts.value = [];
      expandedConflict.value = "";
    }
  } catch (error) {
    syncPollError.value = errorMessage(error);
  } finally {
    syncPolling = false;
  }
}

async function startPairing() {
  const target = addrInput.value.trim();
  if (!target) {
    syncError.value = "请输入电脑地址（IP:端口）";
    return;
  }
  syncError.value = "";
  syncMessage.value = "";
  syncPreview.value = null;
  syncBusy.value = "pair";
  try {
    await requestPair(target);
    syncMessage.value = "已生成配对码，请在电脑端输入";
    await refreshSyncState();
  } catch (error) {
    syncError.value = errorMessage(error);
  } finally {
    syncBusy.value = "";
  }
}

async function cancelPairing() {
  syncError.value = "";
  syncBusy.value = "pair";
  try {
    await cancelPair();
    syncMessage.value = "";
    await refreshSyncState();
  } catch (error) {
    syncError.value = errorMessage(error);
  } finally {
    syncBusy.value = "";
  }
}

function handleConnect() {
  if (syncState.value?.peer) void syncNow();
  else void startPairing();
}

async function performSync(target: string | undefined, confirmed: boolean) {
  const report = await runSync(target, confirmed);
  syncPreview.value = null;
  syncMessage.value = `已合并 ${report.applied} 条，冲突 ${report.conflicts} 条`;
  await refreshSyncState();
}

async function syncNow() {
  if (syncBusy.value) return;
  syncError.value = "";
  syncMessage.value = "";
  syncPreview.value = null;
  syncBusy.value = "sync";
  const target = addrInput.value.trim() || undefined;
  try {
    const plan = await previewSyncPlan(target);
    if (plan.needsConfirm) {
      syncPreview.value = plan;
      return;
    }
    await performSync(target, false);
  } catch (error) {
    syncError.value = errorMessage(error);
  } finally {
    syncBusy.value = "";
  }
}

async function confirmLargeSync() {
  if (syncBusy.value) return;
  syncError.value = "";
  syncMessage.value = "";
  syncBusy.value = "sync";
  const target = addrInput.value.trim() || undefined;
  try {
    await performSync(target, true);
  } catch (error) {
    syncError.value = errorMessage(error);
  } finally {
    syncBusy.value = "";
  }
}

function cancelPreview() {
  syncPreview.value = null;
}

async function resolveCopy(id: string, action: "apply" | "dismiss") {
  syncError.value = "";
  syncBusy.value = "copy";
  try {
    await resolveConflictCopy(id, action);
    syncMessage.value = action === "apply" ? "已切回该版本" : "已忽略该冲突副本";
    await refreshSyncState();
  } catch (error) {
    syncError.value = errorMessage(error);
  } finally {
    syncBusy.value = "";
  }
}

function toggleConflict(id: string) {
  expandedConflict.value = expandedConflict.value === id ? "" : id;
}

onMounted(() => {
  void getSettings()
    .then((settings) => {
      if (typeof settings.deviceName === "string") {
        deviceName.value = settings.deviceName;
      }
    })
    .catch(() => undefined);
  void refreshSyncState();
  syncPollTimer = window.setInterval(() => {
    void refreshSyncState();
  }, 1000);
});

onBeforeUnmount(() => {
  if (syncPollTimer !== null) window.clearInterval(syncPollTimer);
  if (deviceNameTimer !== null) window.clearTimeout(deviceNameTimer);
});
</script>

<template>
  <div class="mobile-view mobile-settings">
    <h1 class="m-h1">设置</h1>

    <section class="m-card">
      <div class="m-card-head">
        <h2 class="m-section-title">外观</h2>
      </div>
      <div class="m-row">
        <span class="m-hint">主题</span>
        <div class="m-seg" role="radiogroup" aria-label="主题">
          <button
            v-for="option in THEME_OPTIONS"
            :key="option.value"
            type="button"
            role="radio"
            :aria-checked="props.themePreference === option.value"
            @click="emit('changeTheme', option.value)"
          >
            {{ option.label }}
          </button>
        </div>
      </div>
      <p v-if="props.themeError" class="m-error" role="status">
        主题保存失败：{{ props.themeError }}
      </p>
    </section>

    <section class="m-card">
      <div class="m-card-head">
        <h2 class="m-section-title">设备名</h2>
      </div>
      <input
        v-model="deviceName"
        class="m-input"
        type="text"
        maxlength="40"
        aria-label="设备名"
        @input="scheduleDeviceNameSave"
        @change="saveDeviceName"
        @keydown.enter.prevent="saveDeviceName"
      />
      <p class="m-hint">电脑端配对与同步时会看到这个名字（1–40 字）。</p>
      <p v-if="deviceNameError" class="m-error" role="status">
        {{ deviceNameError }}
      </p>
    </section>

    <section class="m-card">
      <div class="m-card-head">
        <h2 class="m-section-title">局域网同步</h2>
      </div>
      <p class="m-hint">
        手机只作为发起方：先在电脑设置页「局域网同步」点「开启接收」开启监听。
      </p>

      <template v-if="syncState?.pair && syncState.pair.state === 'waiting_code'">
        <div class="pair-box">
          <p class="m-hint">与 {{ syncState.pair.deviceName }} 配对</p>
          <p class="pair-code" aria-label="配对码">{{ syncState.pair.code }}</p>
          <p class="m-hint">
            在电脑端输入这个 6 位配对码；5 分钟内有效，连续 5 次错误作废。
          </p>
          <div class="m-buttons">
            <button
              type="button"
              class="m-btn ghost"
              :disabled="syncBusy !== ''"
              @click="cancelPairing"
            >
              取消
            </button>
          </div>
        </div>
      </template>
      <p
        v-else-if="syncState?.pair && syncState.pair.state === 'paired'"
        class="m-ok"
        role="status"
      >
        已与 {{ syncState.pair.deviceName }} 配对成功
      </p>
      <p
        v-else-if="syncState?.pair && (syncState.pair.state === 'rejected' || syncState.pair.state === 'expired')"
        class="m-error"
        role="status"
      >
        {{ syncState.pair.error || (syncState.pair.state === "expired" ? "配对码已过期，请重新发起" : "配对失败") }}
      </p>

      <div v-if="!syncState?.peer || !syncState.peer.lastAddr" class="addr-row">
        <input
          v-model="addrInput"
          class="m-input"
          type="text"
          placeholder="电脑地址，如 192.168.1.5:47821"
          aria-label="电脑地址"
          @keydown.enter.prevent="handleConnect"
        />
        <button
          type="button"
          class="m-btn"
          :disabled="syncBusy !== ''"
          @click="handleConnect"
        >
          {{ syncBusy === "pair" ? "配对中…" : syncState?.peer ? "同步" : "连接并配对" }}
        </button>
      </div>

      <template v-if="syncState?.peer">
        <div class="m-row peer-row">
          <div class="peer-copy">
            <div class="peer-name">{{ syncState.peer.deviceName }}</div>
            <p class="m-hint">
              上次同步：{{ syncState.peer.lastSyncedAt ? formatSyncTime(syncState.peer.lastSyncedAt) : "尚未同步" }}
            </p>
          </div>
          <button
            type="button"
            class="m-btn"
            :disabled="syncBusy !== ''"
            @click="syncNow"
          >
            {{ syncBusy === "sync" ? "同步中…" : "立即同步" }}
          </button>
        </div>
        <div v-if="syncPreview" class="confirm-box">
          <p class="m-hint">
            本次将传输约
            {{ syncPreview.outgoing.rows + syncPreview.incoming.rows }} 条 /
            {{ formatSyncBytes(syncPreview.outgoing.bytes + syncPreview.incoming.bytes) }}，继续？
          </p>
          <div class="m-buttons">
            <button
              type="button"
              class="m-btn"
              :disabled="syncBusy !== ''"
              @click="confirmLargeSync"
            >
              开始同步
            </button>
            <button
              type="button"
              class="m-btn ghost"
              :disabled="syncBusy !== ''"
              @click="cancelPreview"
            >
              取消
            </button>
          </div>
        </div>
      </template>

      <p v-if="syncMessage" class="m-ok" role="status">{{ syncMessage }}</p>
      <p v-if="syncError || syncPollError" class="m-error" role="status">
        {{ syncError || syncPollError }}
      </p>

      <template v-if="conflicts.length">
        <hr class="m-divider" />
        <div class="m-card-head">
          <span class="m-section-title">冲突副本（{{ conflicts.length }}）</span>
        </div>
        <div v-for="copy in conflicts" :key="copy.id" class="conflict-item">
          <div class="m-row">
            <span class="conflict-label">{{ copy.label }}</span>
            <span class="m-hint">{{ formatSyncTime(copy.createdAt) }}</span>
          </div>
          <p v-if="copy.detail" class="m-hint">{{ copy.detail }}</p>
          <p
            class="conflict-content"
            :class="{ expanded: expandedConflict === copy.id }"
          >
            {{ copy.content || "（空）" }}
          </p>
          <div class="m-buttons">
            <button
              type="button"
              class="m-btn ghost"
              @click="toggleConflict(copy.id)"
            >
              {{ expandedConflict === copy.id ? "收起" : "查看" }}
            </button>
            <button
              type="button"
              class="m-btn"
              :disabled="syncBusy !== ''"
              @click="resolveCopy(copy.id, 'apply')"
            >
              设为当前
            </button>
            <button
              type="button"
              class="m-btn ghost"
              :disabled="syncBusy !== ''"
              @click="resolveCopy(copy.id, 'dismiss')"
            >
              忽略
            </button>
          </div>
        </div>
      </template>
    </section>
  </div>
</template>

<style scoped>
.pair-box {
  padding: 14px;
  border: 1px solid var(--line-soft);
  border-radius: var(--r-md);
  background: var(--surface);
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.pair-code {
  margin: 0;
  font-family: var(--font-mono);
  font-size: 40px;
  line-height: 1.1;
  letter-spacing: 0.16em;
  color: var(--ink);
  text-align: center;
  padding: 6px 0;
}

.addr-row {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.peer-row {
  align-items: center;
}

.peer-copy {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 3px;
}

.peer-name {
  font-size: 16px;
  font-weight: 500;
  overflow-wrap: anywhere;
}

.confirm-box {
  padding: 12px;
  border: 1px solid var(--line-soft);
  border-radius: var(--r-md);
  background: var(--surface);
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.conflict-item {
  padding: 12px;
  border: 1px solid var(--line-soft);
  border-radius: var(--r-md);
  background: var(--surface);
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.conflict-label {
  font-size: 16px;
  font-weight: 500;
}

.conflict-content {
  margin: 0;
  padding: 8px 10px;
  border-radius: 8px;
  background: var(--card);
  font-size: var(--text-small);
  line-height: 1.55;
  white-space: pre-wrap;
  word-break: break-word;
  display: -webkit-box;
  -webkit-line-clamp: 3;
  -webkit-box-orient: vertical;
  overflow: hidden;
}

.conflict-content.expanded {
  display: block;
  -webkit-line-clamp: unset;
  max-height: 200px;
  overflow: auto;
}

@media (min-width: 420px) {
  .addr-row {
    flex-direction: row;
    align-items: center;
  }

  .addr-row .m-input {
    flex: 1;
    min-width: 0;
  }
}
</style>
