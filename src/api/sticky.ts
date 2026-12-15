import { invoke } from "@tauri-apps/api/core";

export type StickyEdge = "right" | "left" | "top";

export interface StickyNoteState {
  enabled: boolean;
  edge: StickyEdge;
}

export function getStickyNote(): Promise<StickyNoteState> {
  return invoke<StickyNoteState>("get_sticky_note");
}

export function setStickyNote(enabled: boolean): Promise<StickyNoteState> {
  return invoke<StickyNoteState>("set_sticky_note", { enabled });
}

export function setStickyCollapsed(collapsed: boolean): Promise<StickyEdge> {
  return invoke<StickyEdge>("set_sticky_collapsed", { collapsed });
}

export function saveStickyPosition(): Promise<void> {
  return invoke<void>("save_sticky_position");
}

export function openMainWindow(): Promise<void> {
  return invoke<void>("open_main_window");
}
