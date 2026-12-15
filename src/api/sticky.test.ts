import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

import { invoke } from "@tauri-apps/api/core";
import {
  getStickyNote,
  openMainWindow,
  saveStickyPosition,
  setStickyCollapsed,
  setStickyNote,
} from "./sticky";

const invokeMock = vi.mocked(invoke);

beforeEach(() => {
  invokeMock.mockReset();
});

describe("sticky api", () => {
  it("reads the sticky state", async () => {
    invokeMock.mockResolvedValue({ enabled: true, edge: "right" });

    await expect(getStickyNote()).resolves.toEqual({
      enabled: true,
      edge: "right",
    });
    expect(invokeMock).toHaveBeenCalledWith("get_sticky_note");
  });

  it("passes enabled to set_sticky_note", async () => {
    invokeMock.mockResolvedValue({ enabled: false, edge: "top" });

    await expect(setStickyNote(false)).resolves.toEqual({
      enabled: false,
      edge: "top",
    });
    expect(invokeMock).toHaveBeenCalledWith("set_sticky_note", {
      enabled: false,
    });
  });

  it("returns the chosen edge from set_sticky_collapsed", async () => {
    invokeMock.mockResolvedValue("left");

    await expect(setStickyCollapsed(true)).resolves.toBe("left");
    expect(invokeMock).toHaveBeenCalledWith("set_sticky_collapsed", {
      collapsed: true,
    });
  });

  it("saves the sticky position", async () => {
    invokeMock.mockResolvedValue(undefined);

    await expect(saveStickyPosition()).resolves.toBeUndefined();
    expect(invokeMock).toHaveBeenCalledWith("save_sticky_position");
  });

  it("brings the main window forward", async () => {
    invokeMock.mockResolvedValue(undefined);

    await expect(openMainWindow()).resolves.toBeUndefined();
    expect(invokeMock).toHaveBeenCalledWith("open_main_window");
  });
});
