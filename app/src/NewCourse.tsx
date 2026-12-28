// Kurs anlegen und Oberprojekte hinzufügen.

import { useState } from "react";
import { Assignment, call, OPTION, Options, Start } from "./api";
import { Backup } from "./Backup";
import { useAct, useShell } from "./shell";
import { Banner, More, Modal } from "./ui";

export const NO_OPTIONS: Options = { hints: false, transfer: false, release: false, scenarios: false };
export type Draft = Pick<Assignment, "title" | "options">;

/** Mittags am letzten Tag: So ist es in jeder Zeitzone der richtige Tag. */
export const endOf = (day: string) => Math.floor(new Date(`${day}T12:00:00`).getTime() / 1000);
export function inMonths(n: number): string {
  const d = new Date();
  d.setMonth(d.getMonth() + n);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

export function AssignmentFields({ value, onChange }: { value: Draft; onChange: (value: Draft) => void }) {
  return (
    <>
      <label className="field">
        Name des Oberprojekts
        <input value={value.title} maxLength={80} onChange={(e) => onChange({ ...value, title: e.target.value })} />
        <small>Jede Gruppe legt darin ihr eigenes Projekt an.</small>
      </label>
      <label className="field">
        Ablauf
        <select value="short" onChange={() => {}}>
          <option value="short">Kurzübung am simulierten Katapult</option>
          <option value="full" disabled>Katapult-Versuch mit allen fünf Stufen (noch in Arbeit)</option>
        </select>
      </label>
      <fieldset className="choices">
        <legend>Was du dabei können möchtest</legend>
        {(Object.keys(OPTION) as (keyof Options)[]).map((key) => (
          <label key={key} className="check">
            <input type="checkbox" checked={value.options[key]} onChange={(e) => onChange({ ...value, options: { ...value.options, [key]: e.target.checked } })} />
            <span>{OPTION[key].title}<small>{OPTION[key].text}</small></span>
          </label>
        ))}
        <small className="muted">Nach dem Anlegen lässt sich das nicht mehr ändern.</small>
      </fieldset>
    </>
  );
}

export function NewCourse({ start, onClose }: { start: Start; onClose: () => void }) {
  const { go, say } = useShell();
  const [saved, setSaved] = useState(start.backed_up);
  const [title, setTitle] = useState("");
  const [assignment, setAssignment] = useState<Draft>({ title: "Übung", options: { ...NO_OPTIONS, hints: true, transfer: true } });
  const [server, setServer] = useState(start.server ?? "");
  const [token, setToken] = useState("");
  const [ends, setEnds] = useState(inMonths(4));
  const [error, setError] = useState("");
  const { busy, act } = useAct();
  if (!saved) {
    return (
      <Backup
        title="Zuerst den Schlüssel sichern"
        intro="Nur dein Schlüssel öffnet die Projekte deines Kurses. Geht er mit dem Laptop verloren, kommt niemand mehr daran, auch nicht über den Server."
        onClose={onClose}
        onSaved={() => setSaved(true)}
      />
    );
  }
  const ready = !!title.trim() && !!assignment.title.trim() && !!server.trim() && !!token.trim() && !!ends;
  function create() {
    if (!ready || busy) return;
    setError("");
    void act(() => call<{ course: string; problem: string | null }>("course_create", { title, assignment, server, token, ends: endOf(ends) })
      .catch((e) => { setError(String(e)); return null; })).then((made) => {
      if (!made) return;
      onClose();
      go({ page: "course", id: made.course });
      if (made.problem) say("warning", `Der Kurs ist angelegt, aber noch nicht auf dem Server: ${made.problem}`);
    });
  }
  return (
    <Modal
      title="Kurs anlegen"
      onClose={onClose}
      onEnter={create}
      footer={<><button onClick={onClose}>Abbrechen</button><button className="primary" disabled={!ready || busy} onClick={create}>{busy ? "Legt an …" : "Anlegen"}</button></>}
    >
      <label className="field">Kursname<input value={title} maxLength={80} onChange={(e) => setTitle(e.target.value)} placeholder="Qualitätsmanagement, Frühjahr" /></label>
      <AssignmentFields value={assignment} onChange={setAssignment} />
      <div className="fields">
        <label className="field">Server<input value={server} spellCheck={false} onChange={(e) => setServer(e.target.value)} placeholder="statapult.example.org" /></label>
        <label className="field">Zugangswort des Servers<input type="password" value={token} autoComplete="off" onChange={(e) => setToken(e.target.value)} /></label>
        <label className="field">Letzter Kurstag<input type="date" value={ends} min={inMonths(0)} onChange={(e) => setEnds(e.target.value)} /></label>
      </div>
      <More more="Der Server ist nur eine Poststelle: Er sieht keine Namen, Messwerte oder Urteile, sondern verschlüsselte Umschläge, ihre Größe und den Zeitpunkt.">
        Sechs Monate nach dem letzten Kurstag löscht der Server den Kurs von selbst.
      </More>
      {error && <Banner kind="error">{error}</Banner>}
    </Modal>
  );
}
