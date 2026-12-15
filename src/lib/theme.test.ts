import { describe, expect, it } from "vitest";
import { resolveTheme, resolveThemePreference } from "./theme";

describe("resolveTheme", () => {
  it("keeps an explicit choice", () => {
    expect(resolveTheme("dark", false)).toBe("dark");
    expect(resolveTheme("light", true)).toBe("light");
  });

  it("resolves system to the current preference", () => {
    expect(resolveTheme("system", true)).toBe("dark");
    expect(resolveTheme("system", false)).toBe("light");
  });

  it("falls back to system for an unknown value", () => {
    expect(resolveTheme("sepia", true)).toBe("dark");
    expect(resolveTheme(null, false)).toBe("light");
  });
});

describe("resolveThemePreference", () => {
  it("prefers the value in SQLite", () => {
    expect(resolveThemePreference("light", "dark")).toBe("light");
    expect(resolveThemePreference("system", "dark")).toBe("system");
  });

  it("migrates the old localStorage value when the database has none", () => {
    expect(resolveThemePreference(null, "dark")).toBe("dark");
  });

  it("defaults to system when nothing is stored", () => {
    expect(resolveThemePreference(null, null)).toBe("system");
    expect(resolveThemePreference(null, "sepia")).toBe("system");
  });
});
