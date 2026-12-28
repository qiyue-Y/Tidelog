import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

import { invoke } from "@tauri-apps/api/core";
import {
  cancelPair,
  ensureLocalNetworkPermission,
  listConflictCopies,
  previewSync,
  rejectPair,
  requestPair,
  resolveConflictCopy,
  runSync,
  scanSyncPeers,
  startSyncListen,
  stopSyncListen,
  submitPairCode,
} from "./sync";

const invokeMock = vi.mocked(invoke);

beforeEach(() => {
  invokeMock.mockReset();
  invokeMock.mockResolvedValue(undefined);
});

describe("sync api", () => {
  it("starts and stops listening", async () => {
    await startSyncListen();
    expect(invokeMock).toHaveBeenCalledWith("start_sync_listen");
    await stopSyncListen();
    expect(invokeMock).toHaveBeenCalledWith("stop_sync_listen");
  });

  it("scans nearby desktops", async () => {
    await ensureLocalNetworkPermission();
    expect(invokeMock).toHaveBeenCalledWith("ensure_local_network_permission");
    await scanSyncPeers();
    expect(invokeMock).toHaveBeenCalledWith("scan_sync_peers");
  });

  it("wraps pairing commands", async () => {
    await requestPair("192.168.1.5:47821");
    expect(invokeMock).toHaveBeenCalledWith("request_pair", {
      addr: "192.168.1.5:47821",
    });
    await submitPairCode("123456");
    expect(invokeMock).toHaveBeenCalledWith("submit_pair_code", { code: "123456" });
    await rejectPair();
    expect(invokeMock).toHaveBeenCalledWith("reject_pair");
    await cancelPair();
    expect(invokeMock).toHaveBeenCalledWith("cancel_pair");
  });

  it("previews and runs sync with optional address", async () => {
    await previewSync();
    expect(invokeMock).toHaveBeenCalledWith("preview_sync", { addr: null });
    await previewSync("10.0.0.2:47821");
    expect(invokeMock).toHaveBeenCalledWith("preview_sync", { addr: "10.0.0.2:47821" });
    await runSync(undefined, false);
    expect(invokeMock).toHaveBeenCalledWith("run_sync", { addr: null, confirmed: false });
    await runSync("10.0.0.2:47821", true);
    expect(invokeMock).toHaveBeenCalledWith("run_sync", {
      addr: "10.0.0.2:47821",
      confirmed: true,
    });
  });

  it("lists and resolves conflict copies", async () => {
    await listConflictCopies();
    expect(invokeMock).toHaveBeenCalledWith("list_conflict_copies");
    await resolveConflictCopy("copy-1", "apply");
    expect(invokeMock).toHaveBeenCalledWith("resolve_conflict_copy", {
      id: "copy-1",
      action: "apply",
    });
  });
});
