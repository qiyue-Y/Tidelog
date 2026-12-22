import { invoke } from "@tauri-apps/api/core";

export interface AiKeyStatus {
  configured: boolean;
}

export interface Candidate {
  start: number;
  end: number;
  text: string;
}

export interface ThreadNote {
  id: string;
  note: string;
}

export interface SummaryBasis {
  claim: number;
  entryDates: string[];
  taskIds: string[];
}

export interface SummaryBody {
  did: string[];
  threadNotes: ThreadNote[];
  basis: SummaryBasis[];
}

export interface SummaryView {
  id: string;
  kind: "week" | "month" | "year";
  periodStart: string;
  periodEnd: string;
  version: number;
  edited: boolean;
  generatedAt: string | null;
  body: SummaryBody;
}

export interface SummaryBrief {
  id: string;
  periodStart: string;
  periodEnd: string;
  version: number;
  edited: boolean;
  generatedAt: string | null;
}

export function setAiKey(key: string): Promise<void> {
  return invoke<void>("set_ai_key", { key });
}

export function getAiKeyStatus(): Promise<AiKeyStatus> {
  return invoke<AiKeyStatus>("get_ai_key_status");
}

export function testAiConnection(): Promise<void> {
  return invoke<void>("test_ai_connection");
}

export function listAiModels(): Promise<string[]> {
  return invoke<string[]>("list_ai_models");
}

export function extractTasks(date: string): Promise<Candidate[]> {
  return invoke<Candidate[]>("extract_tasks", { date });
}

export function generateWeek(weekStart: string): Promise<SummaryView> {
  return invoke<SummaryView>("generate_week", { weekStart });
}

export function updateSummary(summaryId: string, body: string): Promise<SummaryView> {
  return invoke<SummaryView>("update_summary", { summaryId, body });
}

export function saveManualSummary(weekStart: string, body: string): Promise<SummaryView> {
  return invoke<SummaryView>("save_manual_summary", { weekStart, body });
}

export function getSummary(summaryId: string): Promise<SummaryView> {
  return invoke<SummaryView>("get_summary", { summaryId });
}

export function listSummaries(kind: string, limit: number): Promise<SummaryBrief[]> {
  return invoke<SummaryBrief[]>("list_summaries", { kind, limit });
}