import { invoke } from "@tauri-apps/api/core";
import type { ThemePreference } from "../lib/theme";

export interface Settings {
  theme: ThemePreference | null;
  aiBaseUrl?: string | null;
  aiModel?: string | null;
  deviceName?: string | null;
}

export type CloseAction = "tray" | "exit";

export function getSettings(): Promise<Settings> {
  return invoke<Settings>("get_settings");
}

export function setSettings(settings: Settings): Promise<Settings> {
  return invoke<Settings>("set_settings", { settings });
}

export function getCloseAction(): Promise<CloseAction> {
  return invoke<CloseAction>("get_close_action");
}

export function setCloseAction(action: CloseAction): Promise<CloseAction> {
  return invoke<CloseAction>("set_close_action", { action });
}
