<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import { getSettings, setSettings } from "../api/settings";
import {
  cancelPair,
  ensureLocalNetworkPermission,
  getSyncState,
  listConflictCopies,
  previewSync as previewSyncPlan,
  requestPair,
  resolveConflictCopy,
  runSync,
  scanSyncPeers,
  type ConflictCopy,
  type SyncDiscoveredPeer,
  type SyncPreview,
  type SyncState,
} from "../api/sync";
import type { ThemePreference } from "../lib/theme";
import {
  errorMessage,
  formatSyncBytes,
  formatSyncTime,
} from "./shared";
import {
  checkUpdate,
  downloadUpdate,
  installUpdate,
  openInstallPermission,
  updateError,
  updateInfo,
  updateNotice,
  updatePercent,
  updatePhase,
  updateProgress,
  updateVersion,
  updateVersionCode,
} from "./useAppUpdate";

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
const scanBusy = ref(false);
const hasScanned = ref(false);
const scanError = ref("");
const discovered = ref<SyncDiscoveredPeer[]>([]);
const syncPreview = ref<SyncPreview | null>(null);
const syncPendingAddr = ref<string | undefined>(undefined);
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

async function scanPeers() {
  if (scanBusy.value) return;
  scanBusy.value = true;
  scanError.value = "";
  try {
    await ensureLocalNetworkPermission();
    discovered.value = await scanSyncPeers();
    hasScanned.value = true;
  } catch (error) {
    scanError.value = errorMessage(error);
  } finally {
    scanBusy.value = false;
  }
}

function isPaired(peer: SyncDiscoveredPeer): boolean {
  return syncState.value?.peer?.deviceId === peer.deviceId;
}

async function startPairing(peer: SyncDiscoveredPeer) {
  syncError.value = "";
  scanError.value = "";
  syncMessage.value = "";
  syncPreview.value = null;
  syncPendingAddr.value = undefined;
  syncBusy.value = "pair";
  try {
    await requestPair(peer.addr);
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

async function performSync(target: string, confirmed: boolean) {
  const report = await runSync(target, confirmed);
  syncPreview.value = null;
  syncPendingAddr.value = undefined;
  syncMessage.value = `已合并 ${report.applied} 条，冲突 ${report.conflicts} 条`;
  await refreshSyncState();
}

async function syncNow(target: string) {
  if (syncBusy.value) return;
  syncError.value = "";
  scanError.value = "";
  syncMessage.value = "";
  syncPreview.value = null;
  syncPendingAddr.value = undefined;
  syncBusy.value = "sync";
  try {
    const plan = await previewSyncPlan(target);
    if (plan.needsConfirm) {
      syncPreview.value = plan;
      syncPendingAddr.value = target;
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
  const target = syncPendingAddr.value;
  if (!target) return;
  syncError.value = "";
  syncMessage.value = "";
  syncBusy.value = "sync";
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
  syncPendingAddr.value = undefined;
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

    <section class="m-card update-card">
      <div class="m-card-head">
        <h2 class="m-section-title">版本与更新</h2>
      </div>
      <div class="m-row update-version-row">
        <span class="m-hint">当前版本</span>
        <span class="update-version">
          {{
            updateVersion
              ? `v${updateVersion}${updateVersionCode !== null ? `（${updateVersionCode}）` : ""}`
              : "—"
          }}
        </span>
      </div>
      <p v-if="updatePhase === 'checking'" class="m-hint" role="status">
        正在检查更新…
      </p>
      <template v-else-if="updateInfo">
        <p class="m-ok" role="status">发现新版本 v{{ updateInfo.version }}</p>
        <p v-if="updateInfo.notes" class="m-hint update-notes">{{ updateInfo.notes }}</p>
        <p v-if="updateInfo.size" class="m-hint">
          更新包大小：{{ formatSyncBytes(updateInfo.size) }}
        </p>
        <template v-if="updatePhase === 'downloading'">
          <p class="m-hint" role="status">
            正在下载更新… {{ updatePercent }}%（{{ formatSyncBytes(updateProgress.downloaded) }} /
            {{ formatSyncBytes(updateProgress.total || updateInfo.size || 0) }}）
          </p>
          <div class="update-bar" aria-hidden="true">
            <div class="update-bar-fill" :style="{ width: `${updatePercent}%` }"></div>
          </div>
        </template>
        <p v-else-if="updatePhase === 'downloaded'" class="m-hint" role="status">
          已下载，可安装
        </p>
        <p v-else-if="updatePhase === 'permission-required'" class="m-hint" role="status">
          请允许 Tidelog 安装未知应用
        </p>
        <p v-else-if="updatePhase === 'installing'" class="m-hint" role="status">
          正在打开系统安装器…
        </p>
      </template>
      <p v-else-if="updatePhase === 'up-to-date'" class="m-hint" role="status">
        已是最新版本
      </p>
      <p v-if="updateNotice" class="m-ok" role="status">{{ updateNotice }}</p>
      <p v-if="updateError" class="m-error" role="status">{{ updateError }}</p>
      <div class="m-buttons">
        <template v-if="updatePhase === 'downloaded' || updatePhase === 'permission-required'">
          <button
            v-if="updatePhase === 'permission-required'"
            type="button"
            class="m-btn ghost"
            @click="openInstallPermission"
          >
            去允许安装
          </button>
          <button type="button" class="m-btn" @click="installUpdate">
            安装更新
          </button>
        </template>
        <button
          v-else-if="updatePhase === 'downloading' || updatePhase === 'installing'"
          type="button"
          class="m-btn"
          disabled
        >
          {{ updatePhase === "downloading" ? "下载中…" : "安装中…" }}
        </button>
        <button
          v-else-if="updateInfo"
          type="button"
          class="m-btn"
          @click="downloadUpdate"
        >
          {{ updateError ? "重试下载" : "下载更新" }}
        </button>
        <button
          v-else
          type="button"
          class="m-btn ghost"
          :disabled="updatePhase === 'checking'"
          @click="checkUpdate(false)"
        >
          {{ updatePhase === "checking" ? "检查中…" : "检查更新" }}
        </button>
      </div>
    </section>

    <section class="m-card">
      <div class="m-card-head">
        <h2 class="m-section-title">局域网同步</h2>
      </div>
      <p class="m-hint">
        手机只作为发起方：先在电脑设置页「局域网同步」点「开启接收」，再点下方「扫描附近电脑」查找本机。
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

      <div v-if="discovered.length" class="peer-list">
        <div
          v-for="peer in discovered"
          :key="peer.deviceId"
          class="m-row peer-row"
        >
          <div class="peer-copy">
            <div class="peer-name">{{ peer.deviceName }}</div>
            <p v-if="isPaired(peer)" class="m-hint">
              上次同步：{{ syncState?.peer?.lastSyncedAt ? formatSyncTime(syncState.peer.lastSyncedAt) : "尚未同步" }}
            </p>
            <p v-else class="m-hint">附近电脑</p>
          </div>
          <button
            v-if="isPaired(peer)"
            type="button"
            class="m-btn"
            :disabled="syncBusy !== '' || scanBusy"
            @click="syncNow(peer.addr)"
          >
            {{ syncBusy === "sync" ? "同步中…" : "立即同步" }}
          </button>
          <button
            v-else
            type="button"
            class="m-btn"
            :disabled="syncBusy !== '' || scanBusy"
            @click="startPairing(peer)"
          >
            {{ syncBusy === "pair" ? "配对中…" : "配对" }}
          </button>
        </div>
      </div>
      <p v-else-if="scanBusy" class="m-hint" role="status">正在扫描附近电脑…</p>
      <p v-else-if="!hasScanned" class="m-hint" role="status">
        尚未扫描。点「扫描附近电脑」查找同一 Wi-Fi 下已开启接收的电脑。
      </p>
      <p v-else class="m-hint" role="status">
        {{
          syncState?.peer
            ? `未发现上次配对的「${syncState.peer.deviceName}」，请确认电脑端已点「开启接收」且在同一 Wi-Fi。`
            : "未发现可同步的电脑，请确认电脑端已点「开启接收」且在同一 Wi-Fi。"
        }}
      </p>
      <div class="m-buttons">
        <button
          type="button"
          class="m-btn ghost"
          :disabled="scanBusy || syncBusy !== ''"
          @click="scanPeers"
        >
          {{ scanBusy ? "扫描中…" : hasScanned ? "重新扫描" : "扫描附近电脑" }}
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

      <p v-if="syncMessage" class="m-ok" role="status">{{ syncMessage }}</p>
      <p v-if="syncError || scanError || syncPollError" class="m-error" role="status">
        {{ syncError || scanError || syncPollError }}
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
.update-version-row {
  align-items: center;
}

.update-version {
  font-size: var(--text-small);
  font-weight: 500;
  color: var(--ink);
  font-family: var(--font-mono);
}

.update-notes {
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}

.update-bar {
  height: 6px;
  border-radius: 999px;
  background: var(--line-soft);
  overflow: hidden;
}

.update-bar-fill {
  height: 100%;
  border-radius: 999px;
  background: var(--accent);
  transition: width 0.2s ease;
}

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

.peer-list {
  display: flex;
  flex-direction: column;
  gap: 12px;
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

</style>
