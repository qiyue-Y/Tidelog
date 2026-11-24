import { invoke } from "@tauri-apps/api/core";

export interface TaskView {
  id: string;
  text: string;
  source: "ai" | "manual";
  stale: boolean;
  threadId: string | null;
}

export interface Entry {
  id: string;
  date: string;
  body: string;
  mood: number | null;
  isRest: boolean;
  plan: string;
  tasks: TaskView[];
}

export interface EntryBrief {
  date: string;
  isRest: boolean;
  hasBody: boolean;
  taskCount: number;
}

export interface SaveEntryInput extends Record<string, unknown> {
  date: string;
  body: string;
  mood: number | null;
  plan: string;
  isRest: boolean;
}

export interface LogicalDate {
  date: string;
  weekStart: string;
}

export function getLogicalDate(): Promise<LogicalDate> {
  return invoke<LogicalDate>("get_logical_date");
}

export function getEntry(date: string): Promise<Entry | null> {
  return invoke<Entry | null>("get_entry", { date });
}

export function saveEntry(input: SaveEntryInput): Promise<Entry> {
  return invoke<Entry>("save_entry", input);
}

export function listEntries(from: string, to: string): Promise<EntryBrief[]> {
  return invoke<EntryBrief[]>("list_entries", { from, to });
}

export function deleteEntry(date: string): Promise<void> {
  return invoke<void>("delete_entry", { date });
}