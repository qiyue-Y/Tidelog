import { invoke } from "@tauri-apps/api/core";
import type { TaskView } from "./entries";

export type ThreadKind = "event" | "issue";
export type ThreadFilter = "active" | "all" | "archived";

export interface ThreadCard {
  id: string;
  name: string;
  kind: ThreadKind;
  status: "active" | "archived";
  dormant: boolean;
  mentionCount: number;
  firstDate: string | null;
  lastDate: string | null;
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

export interface ThreadMergeInfo {
  mergeLogId: string;
  sourceNames: string[];
}

export interface ThreadDetail {
  id: string;
  name: string;
  kind: ThreadKind;
  status: "active" | "archived";
  dormant: boolean;
  mentionCount: number;
  firstDate: string | null;
  lastDate: string | null;
  mentions: ThreadMention[];
  merge?: ThreadMergeInfo;
}

export function listThreads(filter: ThreadFilter = "active"): Promise<ThreadCard[]> {
  return invoke<ThreadCard[]>("list_threads", { filter });
}

export function getThread(id: string): Promise<ThreadDetail> {
  return invoke<ThreadDetail>("get_thread", { id });
}

export function createThread(name: string, kind: ThreadKind): Promise<ThreadCard> {
  return invoke<ThreadCard>("create_thread", { name, kind });
}

export function renameThread(id: string, name: string): Promise<ThreadCard> {
  return invoke<ThreadCard>("rename_thread", { id, name });
}

export function mergeThreads(targetId: string, sourceIds: string[]): Promise<ThreadCard> {
  return invoke<ThreadCard>("merge_threads", { targetId, sourceIds });
}

export function undoMerge(mergeLogId: string): Promise<ThreadCard> {
  return invoke<ThreadCard>("undo_merge", { mergeLogId });
}

export function archiveThread(id: string): Promise<ThreadCard> {
  return invoke<ThreadCard>("archive_thread", { id });
}

export function unarchiveThread(id: string): Promise<ThreadCard> {
  return invoke<ThreadCard>("unarchive_thread", { id });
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
