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