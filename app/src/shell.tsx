// Was jede Seite braucht: Wege durch die App, Antworten auf Arbeitsschritte, Dateidialoge.

import { createContext, useContext, useState } from "react";
import type { Pulse } from "./api";

export type Route =
  | { page: "home" }
  | { page: "course"; id: string }
  | { page: "project"; id: string; part: string }
  | { page: "settings" }
  | { page: "help" };

export interface Shell {
  route: Route;
  go: (route: Route) => void;
  revision: number;
  pulse: Pulse;
  /** Nach einer Handlung gleich nachsehen, nicht erst beim nächsten Takt. */
  touch: () => void;
  say: (kind: "error" | "notice" | "warning", text: string) => void;
  hush: () => void;
}

export const ShellContext = createContext<Shell | null>(null);

export function useShell(): Shell {
  const shell = useContext(ShellContext);
  if (!shell) throw new Error("außerhalb der App");
  return shell;
}

/** Führt einen Arbeitsschritt aus: sperrt solange, meldet Fehler, sieht danach nach Neuem. */
export function useAct() {
  const { say, hush, touch } = useShell();
  const [busy, setBusy] = useState(false);
  async function act<T>(work: () => Promise<T>, success?: string | ((result: T) => string)): Promise<T | undefined> {
    if (busy) return undefined;
    setBusy(true);
    hush();
    try {
      const result = await work();
      if (success) say("notice", typeof success === "string" ? success : success(result));
      return result;
    } catch (e) {
      say("error", String(e));
      return undefined;
    } finally {
      setBusy(false);
      touch();
    }
  }
  return { busy, act };
}

export async function pickSave(name: string): Promise<string | null> {
  const { save } = await import("@tauri-apps/plugin-dialog");
  return save({ defaultPath: name });
}

export async function pickOpen(extension: string, name: string): Promise<string | null> {
  const { open } = await import("@tauri-apps/plugin-dialog");
  const path = await open({ multiple: false, directory: false, filters: [{ name, extensions: [extension] }] });
  return typeof path === "string" ? path : null;
}
