import { invoke } from "@tauri-apps/api/core";

export interface PlanItem {
  id: string;
  date: string;
  text: string;
  done: boolean;
  carried: boolean;
  position: number;
}

export function getPlan(date: string): Promise<PlanItem[]> {
  return invoke<PlanItem[]>("get_plan", { date });
}

export function addPlanItem(date: string, text: string): Promise<PlanItem> {
  return invoke<PlanItem>("add_plan_item", { date, text });
}

export function setPlanItemDone(id: string, done: boolean): Promise<PlanItem> {
  return invoke<PlanItem>("set_plan_item_done", { id, done });
}

export function deletePlanItem(id: string): Promise<void> {
  return invoke<void>("delete_plan_item", { id });
}
