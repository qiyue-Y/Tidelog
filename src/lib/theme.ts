export type Theme = "light" | "dark";

export const THEME_KEY = "tidelog-theme";

export function resolveTheme(saved: string | null, prefersDark: boolean): Theme {
  if (saved === "light" || saved === "dark") return saved;
  return prefersDark ? "dark" : "light";
}

export function resolveInitialTheme(
  stored: string | null,
  legacy: string | null,
  prefersDark: boolean,
): Theme {
  if (stored === "light" || stored === "dark") return stored;
  return resolveTheme(legacy, prefersDark);
}
