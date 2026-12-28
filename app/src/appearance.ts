// Erscheinungsbild. Es gehört zu diesem Rechner und liegt im Speicher des Fensters.

import { useState } from "react";

export type Theme = "system" | "light" | "dark";
export type Size = "normal" | "large" | "beamer";

const dark = window.matchMedia("(prefers-color-scheme: dark)");

export function read(key: string): string | null {
  try { return window.localStorage.getItem(key); } catch { return null; }
}
export function write(key: string, value: string) {
  try { window.localStorage.setItem(key, value); } catch { /* ohne Speicher gilt es bis zum Schließen */ }
}

function apply() {
  const theme = (read("theme") as Theme | null) ?? "system";
  document.documentElement.dataset.theme = theme === "system" ? (dark.matches ? "dark" : "light") : theme;
  document.documentElement.dataset.size = read("size") ?? "normal";
}

export function startAppearance() {
  apply();
  dark.addEventListener("change", apply);
}

/** Eine gemerkte Einstellung samt Wirkung auf das Fenster. */
export function useSetting<T extends string>(key: string, initial: T): [T, (value: T) => void] {
  const [value, setValue] = useState<T>(() => (read(key) as T | null) ?? initial);
  return [value, (next) => { write(key, next); setValue(next); apply(); }];
}
