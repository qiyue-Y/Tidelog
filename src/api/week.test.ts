import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

import { invoke } from "@tauri-apps/api/core";
import { getWeek, type WeekView } from "./week";

const invokeMock = vi.mocked(invoke);

beforeEach(() => {
  invokeMock.mockReset();
});

const view: WeekView = {
  weekStart: "2026-12-07",
  weekEnd: "2026-12-13",
  days: [],
  restCount: 0,
  threads: [],
  repeatedWords: [],
};

describe("week api", () => {
  it("passes weekStart to get_week", async () => {
    invokeMock.mockResolvedValue(view);

    await expect(getWeek("2026-12-07")).resolves.toEqual(view);
    expect(invokeMock).toHaveBeenCalledWith("get_week", {
      weekStart: "2026-12-07",
    });
  });
});
