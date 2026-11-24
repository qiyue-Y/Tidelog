import { invoke } from "@tauri-apps/api/core";
import type { Theme } from "../lib/theme";

export interface Settings {
  theme: Theme | null;
}

export function getSettings(): Promise<Settings> {
  return invoke<Settings>("get_settings");
}

export function setSettings(settings: Settings): Promise<Settings> {
  return invoke<Settings>("set_settings", { settings });
}
