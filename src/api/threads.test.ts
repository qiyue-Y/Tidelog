import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

import { invoke } from "@tauri-apps/api/core";
import type { TaskView } from "./entries";
import {
  addMention,
  archiveThread,
  assignTaskThread,
  createThread,
  getThread,
  listThreads,
  mergeThreads,
  renameThread,
  unarchiveThread,
  undoMerge,
  type ThreadCard,
  type ThreadDetail,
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
  dormant: false,
  mentionCount: 1,
  firstDate: "2026-12-08",
  lastDate: "2026-12-08",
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

const detail: ThreadDetail = {
  ...thread,
  mentions: [mention],
  merge: { mergeLogId: "merge-1", sourceNames: ["论文"] },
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

  it("passes id to get_thread", async () => {
    invokeMock.mockResolvedValue(detail);

    await expect(getThread("th-1")).resolves.toEqual(detail);
    expect(invokeMock).toHaveBeenCalledWith("get_thread", { id: "th-1" });
  });

  it("passes name and kind to create_thread", async () => {
    invokeMock.mockResolvedValue(thread);

    await expect(createThread("毕设", "event")).resolves.toEqual(thread);
    expect(invokeMock).toHaveBeenCalledWith("create_thread", {
      name: "毕设",
      kind: "event",
    });
  });

  it("passes id and name to rename_thread", async () => {
    invokeMock.mockResolvedValue(thread);

    await expect(renameThread("th-1", "毕设论文")).resolves.toEqual(thread);
    expect(invokeMock).toHaveBeenCalledWith("rename_thread", {
      id: "th-1",
      name: "毕设论文",
    });
  });

  it("passes targetId and sourceIds to merge_threads", async () => {
    invokeMock.mockResolvedValue(thread);

    await expect(mergeThreads("th-1", ["th-2", "th-3"])).resolves.toEqual(
      thread,
    );
    expect(invokeMock).toHaveBeenCalledWith("merge_threads", {
      targetId: "th-1",
      sourceIds: ["th-2", "th-3"],
    });
  });

  it("passes mergeLogId to undo_merge", async () => {
    invokeMock.mockResolvedValue(thread);

    await expect(undoMerge("merge-1")).resolves.toEqual(thread);
    expect(invokeMock).toHaveBeenCalledWith("undo_merge", {
      mergeLogId: "merge-1",
    });
  });

  it("passes id to archive_thread and unarchive_thread", async () => {
    invokeMock.mockResolvedValue(thread);

    await expect(archiveThread("th-1")).resolves.toEqual(thread);
    await expect(unarchiveThread("th-1")).resolves.toEqual(thread);
    expect(invokeMock).toHaveBeenNthCalledWith(1, "archive_thread", {
      id: "th-1",
    });
    expect(invokeMock).toHaveBeenNthCalledWith(2, "unarchive_thread", {
      id: "th-1",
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
