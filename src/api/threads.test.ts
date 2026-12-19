import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

import { invoke } from "@tauri-apps/api/core";
import type { TaskView } from "./entries";
import {
  addMention,
  assignTaskThread,
  createThread,
  listThreads,
  type ThreadCard,
  type ThreadMention,
} from "./threads";

const invokeMock = vi.mocked(invoke);

beforeEach(() => {
  invokeMock.mockReset();
});

const thread: ThreadCard = {
  id: "th-1",
  name: "毕设",
  kind: "event",
  status: "active",
  recentDates: ["2026-12-08"],
};

const task: TaskView = {
  id: "task-1",
  text: "写完了周报",
  source: "manual",
  stale: false,
  threadId: "th-1",
};

const mention: ThreadMention = {
  id: "m-1",
  threadId: "th-1",
  entryId: "entry-1",
  logDate: "2026-12-08",
  taskId: null,
  quote: "拖延了进度",
  source: "manual",
};

describe("threads api", () => {
  it("lists threads with the requested filter", async () => {
    invokeMock.mockResolvedValue([thread]);

    await expect(listThreads()).resolves.toEqual([thread]);
    await listThreads("all");
    expect(invokeMock).toHaveBeenNthCalledWith(1, "list_threads", {
      filter: "active",
    });
    expect(invokeMock).toHaveBeenNthCalledWith(2, "list_threads", {
      filter: "all",
    });
  });

  it("passes name and kind to create_thread", async () => {
    invokeMock.mockResolvedValue(thread);

    await expect(createThread("毕设", "event")).resolves.toEqual(thread);
    expect(invokeMock).toHaveBeenCalledWith("create_thread", {
      name: "毕设",
      kind: "event",
    });
  });

  it("passes taskId and threadId to assign_task_thread", async () => {
    invokeMock.mockResolvedValue(task);

    await expect(assignTaskThread("task-1", "th-1")).resolves.toEqual(task);
    await assignTaskThread("task-1", null);
    expect(invokeMock).toHaveBeenNthCalledWith(1, "assign_task_thread", {
      taskId: "task-1",
      threadId: "th-1",
    });
    expect(invokeMock).toHaveBeenNthCalledWith(2, "assign_task_thread", {
      taskId: "task-1",
      threadId: null,
    });
  });

  it("passes threadId, entryId and quote to add_mention", async () => {
    invokeMock.mockResolvedValue(mention);

    await expect(addMention("th-1", "entry-1", "拖延了进度")).resolves.toEqual(
      mention,
    );
    expect(invokeMock).toHaveBeenCalledWith("add_mention", {
      threadId: "th-1",
      entryId: "entry-1",
      quote: "拖延了进度",
    });
  });
});
