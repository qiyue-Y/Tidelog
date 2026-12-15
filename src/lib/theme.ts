export type Theme = "light" | "dark";
export type ThemePreference = Theme | "system";

export const THEME_KEY = "tidelog-theme";

export function resolveTheme(
  preference: string | null,
  prefersDark: boolean,
): Theme {
  if (preference === "light" || preference === "dark") return preference;
  return prefersDark ? "dark" : "light";
}

export function resolveThemePreference(
  stored: string | null,
  legacy: string | null,
): ThemePreference {
  if (stored === "system" || stored === "light" || stored === "dark") {
    return stored;
  }
  if (legacy === "light" || legacy === "dark") return legacy;
  return "system";
}
