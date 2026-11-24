import { describe, expect, it } from "vitest";
import { resolveInitialTheme, resolveTheme } from "./theme";

describe("resolveTheme", () => {
  it("keeps a saved choice", () => {
    expect(resolveTheme("dark", false)).toBe("dark");
    expect(resolveTheme("light", true)).toBe("light");
  });

  it("follows the system when nothing is saved", () => {
    expect(resolveTheme(null, true)).toBe("dark");
    expect(resolveTheme(null, false)).toBe("light");
  });

  it("ignores an unknown saved value", () => {
    expect(resolveTheme("sepia", true)).toBe("dark");
  });
});

describe("resolveInitialTheme", () => {
  it("prefers the value in SQLite", () => {
    expect(resolveInitialTheme("light", "dark", true)).toBe("light");
  });

  it("migrates the old localStorage value when the database has none", () => {
    expect(resolveInitialTheme(null, "dark", false)).toBe("dark");
  });

  it("falls back to the system preference", () => {
    expect(resolveInitialTheme(null, null, true)).toBe("dark");
    expect(resolveInitialTheme(null, "sepia", false)).toBe("light");
  });
});