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
  threads: [{
    id: "topic", name: "实验", kind: "event", mentionCount: 1, lastDate: "2026-12-07",
    quotes: [{ entryId: "entry", date: "2026-12-07", quote: "记录参数" }],
  }],
  repeatedWords: [],
  ai: { summary: null },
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
