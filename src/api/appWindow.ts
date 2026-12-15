import { invoke } from "@tauri-apps/api/core";

export function hideMainWindow(): Promise<void> {
  return invoke<void>("hide_main_window");
}

export function quitApp(): Promise<void> {
  return invoke<void>("quit_app");
}
