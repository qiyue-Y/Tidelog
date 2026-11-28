import { describe, expect, it } from "vitest";
import { shiftDate } from "./date";

describe("shiftDate", () => {
  it("crosses month and year boundaries", () => {
    expect(shiftDate("2026-11-01", -1)).toBe("2026-10-31");
    expect(shiftDate("2026-12-31", 1)).toBe("2027-01-01");
  });

  it("handles leap day", () => {
    expect(shiftDate("2028-02-28", 1)).toBe("2028-02-29");
    expect(shiftDate("2028-03-01", -1)).toBe("2028-02-29");
  });

  it("keeps an invalid key unchanged", () => {
    expect(shiftDate("not-a-date", 1)).toBe("not-a-date");
  });
});
