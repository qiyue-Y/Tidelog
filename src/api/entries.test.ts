import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

import { invoke } from "@tauri-apps/api/core";
import { getEntry, getLogicalDate, saveEntry, type Entry } from "./entries";

const invokeMock = vi.mocked(invoke);

beforeEach(() => {
  invokeMock.mockReset();
});

const entry: Entry = {
  id: "entry-1",
  date: "2026-11-22",
  body: "今天写了点东西",
  mood: 4,
  isRest: false,
  plan: "明天整理数据",
  tasks: [],
};

describe("entries api", () => {
  it("asks Rust for the logical date instead of computing it in the UI", async () => {
    const logical = { date: "2026-11-22", weekStart: "2026-11-16" };
    invokeMock.mockResolvedValue(logical);

    await expect(getLogicalDate()).resolves.toEqual(logical);
    expect(invokeMock).toHaveBeenCalledWith("get_logical_date");
  });

  it("passes the date to get_entry", async () => {
    invokeMock.mockResolvedValue(entry);

    await expect(getEntry("2026-11-22")).resolves.toEqual(entry);
    expect(invokeMock).toHaveBeenCalledWith("get_entry", { date: "2026-11-22" });
  });

  it("sends camelCase fields to save_entry", async () => {
    const input = {
      date: "2026-11-22",
      body: "今天写了点东西",
      mood: 4,
      plan: "明天整理数据",
      isRest: false,
    };
    invokeMock.mockResolvedValue(entry);

    await expect(saveEntry(input)).resolves.toEqual(entry);
    expect(invokeMock).toHaveBeenCalledWith("save_entry", input);
  });
});