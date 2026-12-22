import { invoke } from "@tauri-apps/api/core";
import type { SummaryView } from "./ai";

export type DayState = "rest" | "tasks_only" | "recorded" | "future";

export interface WeekTask {
  id: string;
  date: string;
  text: string;
  source: "ai" | "manual";
  stale: boolean;
  threadId: string | null;
}

export interface WeekDay {
  date: string;
  state: DayState;
  entryId: string | null;
  mood: number | null;
  body: string;
  tasks: WeekTask[];
}

export interface WeekThreadQuote {
  entryId: string;
  date: string;
  quote: string;
}

export interface WeekThreadDelta {
  id: string;
  name: string;
  kind: "event" | "issue";
  mentionCount: number;
  lastDate: string;
  quotes: WeekThreadQuote[];
}

export interface RepeatedWord {
  word: string;
  count: number;
  dates: string[];
}

export interface WeekAi {
  summary: SummaryView | null;
  error?: string;
}

export interface WeekView {
  weekStart: string;
  weekEnd: string;
  days: WeekDay[];
  restCount: number;
  threads: WeekThreadDelta[];
  repeatedWords: RepeatedWord[];
  ai: WeekAi;
}

export function getWeek(weekStart: string): Promise<WeekView> {
  return invoke<WeekView>("get_week", { weekStart });
}
