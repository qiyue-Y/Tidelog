import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

import { invoke } from "@tauri-apps/api/core";
import { getAutostartEnabled, setAutostartEnabled } from "./autostart";

const invokeMock = vi.mocked(invoke);

beforeEach(() => {
  invokeMock.mockReset();
});

describe("autostart api", () => {
  it("reads autostart state", async () => {
    invokeMock.mockResolvedValue(true);

    await expect(getAutostartEnabled()).resolves.toBe(true);
    expect(invokeMock).toHaveBeenCalledWith("get_autostart_enabled");
  });

  it("passes enabled to set_autostart_enabled", async () => {
    invokeMock.mockResolvedValue(false);

    await expect(setAutostartEnabled(false)).resolves.toBe(false);
    expect(invokeMock).toHaveBeenCalledWith("set_autostart_enabled", {
      enabled: false,
    });
  });
});
