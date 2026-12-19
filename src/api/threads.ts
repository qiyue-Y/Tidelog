import { invoke } from "@tauri-apps/api/core";
import type { TaskView } from "./entries";

export type ThreadKind = "event" | "issue";
export type ThreadFilter = "active" | "all" | "archived";

export interface ThreadCard {
  id: string;
  name: string;
  kind: ThreadKind;
  status: "active" | "archived";
  recentDates: string[];
}

export interface ThreadMention {
  id: string;
  threadId: string;
  entryId: string;
  logDate: string;
  taskId: string | null;
  quote: string;
  source: "manual" | "ai_confirmed";
}

export function listThreads(filter: ThreadFilter = "active"): Promise<ThreadCard[]> {
  return invoke<ThreadCard[]>("list_threads", { filter });
}

export function createThread(name: string, kind: ThreadKind): Promise<ThreadCard> {
  return invoke<ThreadCard>("create_thread", { name, kind });
}

export function assignTaskThread(
  taskId: string,
  threadId: string | null,
): Promise<TaskView> {
  return invoke<TaskView>("assign_task_thread", { taskId, threadId });
}

export function addMention(
  threadId: string,
  entryId: string,
  quote: string,
): Promise<ThreadMention> {
  return invoke<ThreadMention>("add_mention", { threadId, entryId, quote });
}
