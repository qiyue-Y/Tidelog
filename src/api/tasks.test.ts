import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

import { invoke } from "@tauri-apps/api/core";
import type { TaskView } from "./entries";
import { createManualTask, deleteTask } from "./tasks";

const invokeMock = vi.mocked(invoke);

beforeEach(() => {
  invokeMock.mockReset();
});

const task: TaskView = {
  id: "task-1",
  text: "写完了任务条目",
  source: "manual",
  stale: false,
  threadId: null,
};

describe("tasks api", () => {
  it("passes entryId and text to create_manual_task", async () => {
    invokeMock.mockResolvedValue(task);

    await expect(createManualTask("entry-1", "写完了任务条目")).resolves.toEqual(
      task,
    );
    expect(invokeMock).toHaveBeenCalledWith("create_manual_task", {
      entryId: "entry-1",
      text: "写完了任务条目",
    });
  });

  it("passes taskId to delete_task", async () => {
    invokeMock.mockResolvedValue(undefined);

    await expect(deleteTask("task-1")).resolves.toBeUndefined();
    expect(invokeMock).toHaveBeenCalledWith("delete_task", { taskId: "task-1" });
  });
});
