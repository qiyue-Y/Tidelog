import { invoke } from "@tauri-apps/api/core";

export interface SyncPeer {
  deviceId: string;
  deviceName: string;
  lastAddr: string;
  lastSyncedAt: string | null;
}

export interface SyncPair {
  role: "initiator" | "responder";
  state: "waiting_code" | "verifying" | "paired" | "rejected" | "expired";
  deviceName: string;
  code?: string;
  expiresAt: string;
  error?: string;
}

export interface SyncPendingPair {
  deviceName: string;
  expiresAt: string;
}

export interface SyncDiscoveredPeer {
  deviceId: string;
  deviceName: string;
  addr: string;
  proto: number;
  schemaVersion: number;
}

export interface SyncState {
  deviceId: string;
  deviceName: string;
  listening: boolean;
  port: number | null;
  addresses: string[];
  peer: SyncPeer | null;
  pair: SyncPair | null;
  pendingPair: SyncPendingPair | null;
  unresolvedConflicts: number;
}

export interface TransferSize {
  rows: number;
  bytes: number;
}

export interface SyncPreview {
  peerName: string;
  outgoing: TransferSize;
  incoming: TransferSize;
  needsConfirm: boolean;
}

export interface SyncReport {
  applied: number;
  conflicts: number;
  outgoingRows: number;
  incomingRows: number;
}

export interface PairStart {
  code: string;
  expiresAt: string;
}

export interface ListenStart {
  port: number;
  addresses: string[];
}

export interface ConflictCopy {
  id: string;
  table: string;
  rowId: string;
  createdAt: string;
  label: string;
  content: string;
  detail: string;
}

export function startSyncListen(): Promise<ListenStart> {
  return invoke<ListenStart>("start_sync_listen");
}

export function stopSyncListen(): Promise<void> {
  return invoke<void>("stop_sync_listen");
}

export function getSyncState(): Promise<SyncState> {
  return invoke<SyncState>("get_sync_state");
}

export async function ensureLocalNetworkPermission(): Promise<void> {
  await invoke("ensure_local_network_permission");
}

export function scanSyncPeers(): Promise<SyncDiscoveredPeer[]> {
  return invoke<SyncDiscoveredPeer[]>("scan_sync_peers");
}

export function requestPair(addr: string): Promise<PairStart> {
  return invoke<PairStart>("request_pair", { addr });
}

export function cancelPair(): Promise<void> {
  return invoke<void>("cancel_pair");
}

export function submitPairCode(code: string): Promise<void> {
  return invoke<void>("submit_pair_code", { code });
}

export function rejectPair(): Promise<void> {
  return invoke<void>("reject_pair");
}

export function previewSync(addr?: string): Promise<SyncPreview> {
  return invoke<SyncPreview>("preview_sync", { addr: addr ?? null });
}

export function runSync(addr: string | undefined, confirmed: boolean): Promise<SyncReport> {
  return invoke<SyncReport>("run_sync", { addr: addr ?? null, confirmed });
}

export function listConflictCopies(): Promise<ConflictCopy[]> {
  return invoke<ConflictCopy[]>("list_conflict_copies");
}

export function resolveConflictCopy(
  id: string,
  action: "apply" | "dismiss",
): Promise<void> {
  return invoke<void>("resolve_conflict_copy", { id, action });
}
