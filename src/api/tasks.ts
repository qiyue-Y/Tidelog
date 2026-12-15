import { invoke } from "@tauri-apps/api/core";
import type { TaskView } from "./entries";

export function createManualTask(
  entryId: string,
  text: string,
): Promise<TaskView> {
  return invoke<TaskView>("create_manual_task", { entryId, text });
}

export function deleteTask(taskId: string): Promise<void> {
  return invoke<void>("delete_task", { taskId });
}
