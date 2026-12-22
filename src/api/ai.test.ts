import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

import { invoke } from "@tauri-apps/api/core";
import {
  extractTasks,
  generateWeek,
  getAiKeyStatus,
  getSummary,
  listAiModels,
  listSummaries,
  saveManualSummary,
  setAiKey,
  testAiConnection,
  updateSummary,
} from "./ai";

const invokeMock = vi.mocked(invoke);

beforeEach(() => {
  invokeMock.mockReset();
});

describe("ai api", () => {
  it("writes and reads key status without exposing the key", async () => {
    invokeMock.mockResolvedValue(undefined);
    await setAiKey("secret");
    expect(invokeMock).toHaveBeenCalledWith("set_ai_key", { key: "secret" });

    invokeMock.mockResolvedValue({ configured: true });
    await expect(getAiKeyStatus()).resolves.toEqual({ configured: true });
    expect(invokeMock).toHaveBeenCalledWith("get_ai_key_status");
  });

  it("tests connection and lists models", async () => {
    invokeMock.mockResolvedValue(undefined);
    await testAiConnection();
    expect(invokeMock).toHaveBeenCalledWith("test_ai_connection");

    invokeMock.mockResolvedValue(["deepseek-chat"]);
    await expect(listAiModels()).resolves.toEqual(["deepseek-chat"]);
    expect(invokeMock).toHaveBeenCalledWith("list_ai_models");
  });

  it("passes date to extract_tasks", async () => {
    invokeMock.mockResolvedValue([{ start: 0, end: 3, text: "改完综述" }]);
    await expect(extractTasks("2026-12-15")).resolves.toHaveLength(1);
    expect(invokeMock).toHaveBeenCalledWith("extract_tasks", { date: "2026-12-15" });
  });

  it("wraps summary commands in camelCase arguments", async () => {
    invokeMock.mockResolvedValue({});
    await generateWeek("2026-12-14");
    expect(invokeMock).toHaveBeenCalledWith("generate_week", { weekStart: "2026-12-14" });

    await updateSummary("sum-1", "一行\n二行");
    expect(invokeMock).toHaveBeenCalledWith("update_summary", { summaryId: "sum-1", body: "一行\n二行" });

    await saveManualSummary("2026-12-14", "手动");
    expect(invokeMock).toHaveBeenCalledWith("save_manual_summary", { weekStart: "2026-12-14", body: "手动" });

    await getSummary("sum-1");
    expect(invokeMock).toHaveBeenCalledWith("get_summary", { summaryId: "sum-1" });

    await listSummaries("week", 20);
    expect(invokeMock).toHaveBeenCalledWith("list_summaries", { kind: "week", limit: 20 });
  });
});