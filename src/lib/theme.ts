export type Theme = "light" | "dark";

export const THEME_KEY = "tidelog-theme";

export function resolveTheme(saved: string | null, prefersDark: boolean): Theme {
  if (saved === "light" || saved === "dark") return saved;
  return prefersDark ? "dark" : "light";
}