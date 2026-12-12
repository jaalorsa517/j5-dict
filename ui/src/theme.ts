import type { ThemePreference } from "./bridge";

export function applyThemePreference(pref: ThemePreference): void {
  const root = document.documentElement;
  if (pref === "light" || pref === "dark") {
    root.dataset.theme = pref;
  } else {
    root.dataset.theme = "system";
  }
}

export function isDarkEffective(pref: ThemePreference): boolean {
  if (pref === "dark") return true;
  if (pref === "light") return false;
  return window.matchMedia?.("(prefers-color-scheme: dark)").matches ?? false;
}
