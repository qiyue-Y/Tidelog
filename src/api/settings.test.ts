import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

import { invoke } from "@tauri-apps/api/core";
import {
  getCloseAction,
  getSettings,
  setCloseAction,
  setSettings,
} from "./settings";

const invokeMock = vi.mocked(invoke);

beforeEach(() => {
  invokeMock.mockReset();
});

describe("settings api", () => {
  it("reads settings from Rust", async () => {
    const settings = { theme: "dark" as const };
    invokeMock.mockResolvedValue(settings);

    await expect(getSettings()).resolves.toEqual(settings);
    expect(invokeMock).toHaveBeenCalledWith("get_settings");
  });

  it("wraps settings in the command argument", async () => {
    const settings = { theme: "system" as const };
    invokeMock.mockResolvedValue(settings);

    await expect(setSettings(settings)).resolves.toEqual(settings);
    expect(invokeMock).toHaveBeenCalledWith("set_settings", { settings });
  });

  it("reads the close action", async () => {
    invokeMock.mockResolvedValue("tray");

    await expect(getCloseAction()).resolves.toBe("tray");
    expect(invokeMock).toHaveBeenCalledWith("get_close_action");
  });

  it("passes the close action to Rust", async () => {
    invokeMock.mockResolvedValue("exit");

    await expect(setCloseAction("exit")).resolves.toBe("exit");
    expect(invokeMock).toHaveBeenCalledWith("set_close_action", {
      action: "exit",
    });
  });
});
