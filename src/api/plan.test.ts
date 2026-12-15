import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

import { invoke } from "@tauri-apps/api/core";
import {
  addPlanItem,
  deletePlanItem,
  getPlan,
  setPlanItemDone,
  type PlanItem,
} from "./plan";

const invokeMock = vi.mocked(invoke);

beforeEach(() => {
  invokeMock.mockReset();
});

const item: PlanItem = {
  id: "plan-1",
  date: "2026-11-28",
  text: "写周报",
  done: false,
  carried: false,
  position: 0,
};

describe("plan api", () => {
  it("passes the date to get_plan", async () => {
    invokeMock.mockResolvedValue([item]);

    await expect(getPlan("2026-11-28")).resolves.toEqual([item]);
    expect(invokeMock).toHaveBeenCalledWith("get_plan", { date: "2026-11-28" });
  });

  it("passes date and text to add_plan_item", async () => {
    invokeMock.mockResolvedValue(item);

    await expect(addPlanItem("2026-11-28", "写周报")).resolves.toEqual(item);
    expect(invokeMock).toHaveBeenCalledWith("add_plan_item", {
      date: "2026-11-28",
      text: "写周报",
    });
  });

  it("passes id and done to set_plan_item_done", async () => {
    invokeMock.mockResolvedValue({ ...item, done: true });

    await expect(setPlanItemDone("plan-1", true)).resolves.toMatchObject({
      done: true,
    });
    expect(invokeMock).toHaveBeenCalledWith("set_plan_item_done", {
      id: "plan-1",
      done: true,
    });
  });

  it("passes the id to delete_plan_item", async () => {
    invokeMock.mockResolvedValue(undefined);

    await expect(deletePlanItem("plan-1")).resolves.toBeUndefined();
    expect(invokeMock).toHaveBeenCalledWith("delete_plan_item", {
      id: "plan-1",
    });
  });
});
