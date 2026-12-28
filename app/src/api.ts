// Befehle des Rust-Teils und ihre Antworten. Die Oberfläche rechnet und entscheidet nichts selbst.

import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useRef, useState } from "react";

export type Role = "lead" | "documentation" | "member";
export type Viewer = "course_lead" | "lead" | "documentation" | "member" | "gone";
export type StageId = "define" | "measure" | "analyze" | "improve" | "control";
export type Scenario = "normal" | "fading_rubber" | "rubber_change" | "biased_person";

export interface Options { hints: boolean; transfer: boolean; release: boolean; scenarios: boolean }
export type Template = "short" | "full";
export interface Assignment { id: string; title: string; template: Template; simulated: boolean; options: Options }
export interface Person { id: string; name: string; role: Role; me: boolean }
export interface Course { id: string; title: string; leader: string; mine: boolean; can_found: boolean; assignments: Assignment[] }
export interface ProjectLine {
  id: string; course: string | null; title: string; assignment: string | null; assignment_title: string; viewer: Viewer;
  people: Person[]; simulated: boolean; done: number; of: number; next: string | null; inbox: number;
  changed: string | null; arriving: boolean;
}
export interface Start {
  version: string; signed_in: boolean; name: string; server: string | null; backed_up: boolean; folder: string;
  courses: Course[]; projects: ProjectLine[];
}
export interface CoursePage { course: Course; code: string | null; server: string | null; published: boolean; projects: ProjectLine[] }
export interface Pulse {
  revision: number; unsent: number;
  sync: { state: "local" | "connecting" | "online" | "unknown" | "offline" } | { state: "refused"; text: string };
}

export interface StepLine { id: string; title: string; done: boolean; blocked: string | null }
export interface StageView {
  stage: StageId; title: string; status: "locked" | "open" | "closed" | "recheck"; steps: StepLine[]; missing: string[]; needs_release: boolean;
}
export interface Project {
  id: string; title: string; assignment: string; assignment_id: string; simulated: boolean; template: Template; course: string | null; options: Options;
  viewer: Viewer; people: Person[]; stages: StageView[]; next: string | null; finished: boolean; inbox: Record<string, number>;
  hints: { step: string | null; text: string; at: string }[]; remarks: { at: string; text: string }[];
  scenario: Scenario | null; changed: string | null; waiting: boolean; discarded: number;
}

export interface Setting { name: string; unit: string; value: number }
export interface Target { cm: number; tolerance: number }
export interface Measured { number: number; cm: number }
export interface Summary { n: number; mean: number; sd: number; min: number; max: number; range: number; cv: number | null }
export interface Series { values: Measured[]; misses: number[]; summary: Summary; inside: number; normal: number | null }
export interface Prediction { value: number; ci_low: number; ci_high: number; pi_low: number; pi_high: number }
export type Check = "right" | "sign" | "half" | "double" | "off";
export interface EffectLine { name: string; cm: number; clear: boolean; p: number | null; kept: boolean; by_hand: number | null; check: Check | null }
export interface Cell { setting: Setting[]; high: [boolean, boolean]; values: number[]; mean: number }
export interface Residual { number: number; fitted: number; residual: number }
export interface GageRr {
  var_part: number; var_repeatability: number; var_reproducibility: number; var_total: number; percent_grr: number; distinct_categories: number | null;
}
export interface ControlChart {
  center: number; moving_ranges: number[]; mean_range: number; upper: number; lower: number; range_upper: number;
  outside: number[]; ranges_outside: number[]; runs: number[]; stable: boolean;
}
export interface Capability { mean: number; sd: number; lower: number; upper: number; cp: number; cpk: number; inside: number; n: number }
export interface Side { setting: Setting[]; series: Series; capability: Capability | null }
export type Evaluation =
  | { kind: "series"; series: Series; target: Target }
  | { kind: "type1"; reference: number; persons: { name: string; mean: number; bias: number; repeatability: number }[] }
  | { kind: "gage"; persons: string[]; rows: (number | null)[][]; grr: GageRr }
  | {
      kind: "model"; effects: EffectLine[]; cells: Cell[]; sigma: number | null; r2: number; r2_predicted: number | null;
      p_lack_of_fit: number | null; p_curvature: number | null; residuals: Residual[]; notes: string[];
    }
  | { kind: "forecast"; setting: Setting[]; prediction: Prediction; target: Target; inside: boolean }
  | { kind: "confirmation"; series: Series; prediction: Prediction; mean_range: [number, number]; target: Target }
  | { kind: "chart"; numbers: number[]; values: number[]; chart: ControlChart }
  | { kind: "capability"; series: Series; capability: Capability; target: Target }
  | { kind: "comparison"; before: Side; after: Side; target: Target };
export interface Judgement {
  id: string; question: { text: string; choices: { id: string; label: string }[] };
  revealed: boolean; asked: boolean; own: [string, string] | null; waiting: Person[]; count: number; of: number;
  opinions: { name: string; me: boolean; label: string | null; choice: string | null; reason: string; skipped: string | null }[];
  verdict: { choice: string; label: string; text: string; truth: { effects: [string, number, number][]; scenario: string } | null } | null;
}
/** Ohne `mm`: Fehlwurf. */
export interface Draft { number: number; reading: number; mm: number | null }
export interface Capture {
  simulated: boolean; grid: boolean; persons: string[]; total: number; entered: number; waiting: number[]; draft: Draft[];
  open: [number, number][]; others: number[]; next: number | null; setting: Setting[]; changed: boolean[];
}
/** `step` ist die Teilung, gezählt ab der tiefen Stufe. */
export interface Factor { key: string; name: string; unit: string; low: number; high: number; step: number; part: string | null }
export type Form = Record<string, unknown>;
export interface StepRow { number: number; reading: number; person: string | null; cm: number | null; from: string; setting: Setting[] }
export interface Step {
  id: string; title: string; stage: StageId; done: boolean; blocked: string | null; target: Target | null; factors: Factor[]; fixed: Setting[];
  notices: string[]; suggestions: { values: number[]; cm: number }[];
  capture: Capture | null;
  inbox: { id: string; from: string; at: string; values: [number, number, number | null][]; problem: string | null }[];
  returned: { id: string; numbers: number[]; note: string; at: string }[];
  rows: StepRow[];
  has_form: boolean; form: Form | null; by_combination: Cell[];
  analysis: { status: "none" | "current" | "outdated"; at: string | null; why_not: string | null; result: Evaluation | null; differs: boolean } | null;
  judgement: Judgement | null;
}
export interface Solved { exact: number | null; choices: [number, number][]; low: number; high: number }
export interface Preview { runs: number; combinations: number; center: number; minutes: number; can_center: boolean; aliases: string[] }

export const call = <T,>(cmd: string, args: Record<string, unknown> = {}) => invoke<T>(cmd, args);

/** Lädt eine Sicht und lädt sie neu, sobald sich im Kern etwas ändert (`revision`). */
export function useView<T>(cmd: string, args: Record<string, unknown>, revision: number): { data: T | null; error: string } {
  const key = JSON.stringify([cmd, args]);
  const [held, setHeld] = useState<{ key: string; data: T | null; error: string }>({ key, data: null, error: "" });
  useEffect(() => {
    let current = true;
    call<T>(cmd, args).then(
      (data) => current && setHeld({ key, data, error: "" }),
      (error) => current && setHeld({ key, data: null, error: String(error) }),
    );
    return () => { current = false; };
    // `key` steht für Befehl und Argumente.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key, revision]);
  return held.key === key ? held : { data: null, error: "" };
}

/** Fragt den Kern einmal je Sekunde, ob sich etwas getan hat. */
export function usePulse(): Pulse & { touch: () => void } {
  const [pulse, setPulse] = useState<Pulse>({ revision: 0, unsent: 0, sync: { state: "local" } });
  const last = useRef("");
  const ask = useCallback(() => {
    call<Pulse>("pulse").then((now) => {
      const text = JSON.stringify(now);
      if (text !== last.current) {
        last.current = text;
        setPulse(now);
      }
    }, () => {});
  }, []);
  useEffect(() => {
    ask();
    const timer = window.setInterval(ask, 1000);
    return () => window.clearInterval(timer);
  }, [ask]);
  return { ...pulse, touch: ask };
}

const DECIMAL = new Intl.NumberFormat("de-DE", { minimumFractionDigits: 1, maximumFractionDigits: 1 });
const PLAIN = new Intl.NumberFormat("de-DE", { maximumFractionDigits: 2 });
/** Weiten und Effekte mit einer Nachkommastelle; das Minus ist ein richtiges. */
export const num = (value: number) => DECIMAL.format(value).replace("-", "−");
export const plain = (value: number) => PLAIN.format(value).replace("-", "−");
export const signed = (value: number) => (value > 0 ? "+" : "") + num(value);
export const settingText = (s: { unit: string; value: number }) => `${plain(s.value)} ${s.unit}`.trim();
/** Angaben liegen in Tausendsteln im Protokoll: Es kennt nur ganze Zahlen. */
export const toForm = (value: number) => Math.round(value * 1000);
export const fromForm = (form: Form | null | undefined, key: string): number | null => {
  const value = form?.[key];
  return typeof value === "number" ? value / 1000 : null;
};
export const pText = (p: number) => (p < 0.001 ? "p < 0,001" : `p = ${p.toFixed(3).replace(".", ",")}`);
export const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;
/** Nummern lesbar: 1, 2 und 5 */
export const listing = (items: (string | number)[]) =>
  items.length < 2 ? items.join("") : `${items.slice(0, -1).join(", ")} und ${items[items.length - 1]}`;

/** Liest „12,5“ oder „-12.5“; alles andere ist `null`. */
export function parseNumber(text: string): number | null {
  const clean = text.trim().replace("−", "-").replace(",", ".");
  return /^[+-]?\d+(\.\d+)?$/.test(clean) ? Number(clean) : null;
}

export function when(at: string | null): string {
  if (!at) return "";
  const date = new Date(at);
  const today = new Date().toDateString() === date.toDateString();
  const time = date.toLocaleTimeString("de-DE", { hour: "2-digit", minute: "2-digit" });
  return today ? `heute, ${time}` : `${date.toLocaleDateString("de-DE", { day: "2-digit", month: "2-digit", year: "numeric" })}, ${time}`;
}

export const ROLE: Record<Viewer, string> = {
  course_lead: "Kursleitung", lead: "Projektleitung", documentation: "Dokumentation", member: "Mitglied", gone: "Ausgeschieden",
};
export const SCENARIO: Record<Scenario, string> = {
  normal: "Normalfall",
  fading_rubber: "Gummi lässt nach",
  rubber_change: "Gummiwechsel nach der Hälfte",
  biased_person: "Zweite Dokumentation misst zu weit",
};
export const OPTION: Record<keyof Options, { title: string; text: string }> = {
  release: { title: "Stufen freigeben", text: "Nach der ersten Stufe wartet die Gruppe auf dich." },
  hints: { title: "Hinweise senden", text: "Du kannst einer Gruppe zu einem Schritt schreiben." },
  transfer: { title: "Projektleitung übertragen", text: "Etwa, wenn ein Laptop ausfällt." },
  scenarios: { title: "Übungsszenarien zuteilen", text: "Zum Beispiel ein nachlassendes Gummi. Die Gruppe erfährt es erst am Ende." },
};
