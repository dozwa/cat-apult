// Werfen und messen: am simulierten Katapult per Knopf, am echten per Eingabe, beim Messsystem als Tabelle.

import { useEffect, useRef, useState } from "react";
import { call, Capture, Draft, listing, num, parseNumber, plural, Project, settingText, Step } from "./api";
import { useAct, useShell } from "./shell";
import { Icon, Pill } from "./ui";

const mm = (cm: number) => Math.round(cm * 10);
export const weite = (cm: number | null) => (cm === null ? "Fehlwurf" : `${num(cm)} cm`);

export function CapturePart({ project, step, capture, all, setAll }: { project: Project; step: Step; capture: Capture; all: boolean; setAll: (all: boolean) => void }) {
  const { busy, act } = useAct();
  const { say, touch } = useShell();
  const [last, setLast] = useState<number | null>(null);
  // Eingaben in die Tabelle werden der Reihe nach gespeichert. Keine geht verloren, auch wenn jemand schneller tippt,
  // als gespeichert wird; die Abgabe wartet auf die letzte.
  const queue = useRef<Promise<boolean>>(Promise.resolve(true));
  const save = (work: () => Promise<unknown>) => {
    queue.current = queue.current.then((ok) => work().then(() => ok, (e) => { say("error", String(e)); return false; })).finally(touch);
  };
  if (capture.total === 0 || capture.entered === capture.total) return null;
  const can = project.viewer === "lead" || project.viewer === "documentation";
  const mine = capture.open.length + capture.draft.length;
  const docs = project.people.filter((p) => p.role === "documentation");
  const unit = capture.grid ? "Werten" : "Würfen";
  if (!can || (mine === 0 && capture.waiting.length === 0)) {
    const who = docs.length ? listing(docs.map((d) => d.name)) : project.people.find((p) => p.role === "lead")?.name;
    return (
      <div className="state-line">
        <Icon name="target" />
        <span>
          {capture.entered} von {capture.total} {unit} sind im Projekt. {who ? `Zuständig: ${who}.` : ""}
          {can && capture.others.length > 0 && !all && <> <button className="link" onClick={() => setAll(true)}>{capture.simulated ? "Selbst werfen" : "Selbst eintragen"}</button></>}
        </span>
      </div>
    );
  }
  const send = () => void act(
    async () => {
      const ok = await queue.current;
      queue.current = Promise.resolve(true);
      if (!ok) throw "Ein Wert ließ sich nicht speichern. Prüft die Tabelle und gebt dann ab.";
      return call<number>("packet_submit", { project: project.id, step: step.id });
    },
    (n) => project.viewer === "lead" ? `${plural(n, "Wert ist", "Werte sind")} eingetragen.` : `Paket mit ${plural(n, "Wert", "Werten")} abgegeben.`,
  ).then(() => setLast(null));
  const throwing = () => void act(() => call<Draft[]>("throw", { project: project.id, step: step.id, all })).then((d) => d && setLast(d[d.length - 1].number));
  const complete = capture.open.length === 0;
  const submit = capture.draft.length > 0 && (
    <button className={complete ? "primary" : ""} disabled={busy} onClick={send}>{project.viewer === "lead" ? "Werte übernehmen" : "Paket abgeben"}</button>
  );
  const title = capture.grid ? (step.id === "type1" ? "Zehnmal denselben Punkt messen" : "Zehn Würfe, von allen gemessen")
    : capture.next !== null ? `Wurf ${capture.next} von ${capture.total}` : capture.draft.length > 0 ? "Alle deine Würfe sind gemessen" : "Abgegeben";
  return (
    <section className="task">
      <h2>{title}</h2>
      {capture.setting.length > 0 && capture.next !== null && (
        <>
        <div className="settings-line">{capture.setting.map((s, i) => (
          <div key={s.name}><small>{s.name}</small><strong>{settingText(s)}</strong>{capture.changed[i] && !capture.simulated && <Pill tone="yellow">verstellen</Pill>}</div>
        ))}</div>
        {step.fixed.length > 0 && <p className="muted">Bleibt gleich: {step.fixed.map((f) => `${f.name} ${settingText(f)}`).join(", ")}.</p>}
        </>
      )}
      {capture.grid ? (
        capture.simulated ? (
          <>
            {!complete && <p className="muted">Alle {capture.persons.length} Personen messen unabhängig voneinander.</p>}
            {capture.draft.length > 0 && <GridTable capture={capture} />}
            <div className="task-actions">{!complete && <button className="primary" disabled={busy} onClick={throwing}>Alle messen lassen</button>}{submit}</div>
          </>
        ) : <GridInput project={project} step={step} capture={capture} submit={submit} save={save} />
      ) : (
        <>
          {!capture.simulated && capture.next !== null && <Entry project={project} step={step} number={capture.next} />}
          <Drafts project={project} step={step} capture={capture} last={last} />
          <div className="task-actions">
            {capture.simulated && capture.next !== null && <button className="primary" disabled={busy} onClick={throwing}>Werfen und messen</button>}
            {submit}
            {capture.next !== null && capture.draft.length > 0 && <span className="why">Noch {plural(capture.open.length, "Wurf", "Würfe")} für dich.</span>}
          </div>
        </>
      )}
      {capture.waiting.length > 0 && <p className="muted">{capture.waiting.length === 1 ? `Wurf ${capture.waiting[0]} ist abgegeben und wartet` : `Die Würfe ${listing(capture.waiting)} sind abgegeben und warten`} auf die Projektleitung.</p>}
      {!!project.course && capture.others.length > 0 && !all && (
        <p className="muted">
          {capture.others.length === 1 ? `Wurf ${capture.others[0]} übernimmt` : `Die Würfe ${listing(capture.others)} übernimmt`} die andere Dokumentation.{" "}
          <button className="link" onClick={() => setAll(true)}>Auch diese {capture.simulated ? "werfen" : "eintragen"}</button>
        </p>
      )}
    </section>
  );
}

function Entry({ project, step, number }: { project: Project; step: Step; number: number }) {
  const [text, setText] = useState("");
  // Für welchen Wurf schon ein Wert unterwegs ist: Bis der nächste angezeigt wird, geht kein zweiter ab.
  const [sent, setSent] = useState<number | null>(null);
  const { act } = useAct();
  const busy = sent === number;
  const value = parseNumber(text);
  const wrong = text.trim() !== "" && (value === null || value <= 0 || value > 2000);
  function put(to: number | null) {
    if (busy) return;
    const typed = text;
    setSent(number);
    setText("");
    void act(() => call("enter", { project: project.id, step: step.id, value: { number, reading: 0, mm: to } }).then(() => true))
      .then((ok) => { if (!ok) { setSent(null); setText(typed); } });
  }
  // Nach dem Zurücknehmen kommt derselbe Wurf noch einmal dran.
  useEffect(() => { setSent((was) => (was === number ? was : null)); }, [number]);
  return (
    <form className="entry" onSubmit={(e) => { e.preventDefault(); if (value !== null && !wrong) put(mm(value)); }}>
      <label className="field">Weite in cm<input autoFocus inputMode="decimal" value={text} aria-invalid={wrong} onChange={(e) => setText(e.target.value)} />{wrong && <small className="wrong">Eine Zahl bis 2000, etwa 312,5.</small>}</label>
      <button className="primary" disabled={busy || value === null || wrong}>Eintragen</button>
      <button type="button" disabled={busy} title="Der Ball kam nicht regulär auf. Der Wurf zählt als geworfen, geht aber in keine Rechnung ein." onClick={() => put(null)}>Fehlwurf</button>
    </form>
  );
}

function Drafts({ project, step, capture, last }: { project: Project; step: Step; capture: Capture; last: number | null }) {
  const { busy, act } = useAct();
  if (capture.draft.length === 0) return null;
  return (
    <ul className="draft" aria-label="Gemessen, noch nicht abgegeben">
      {capture.draft.map((d) => (
        <li key={d.number} className={d.number === last ? "fresh" : ""}>
          <small>Wurf {d.number}</small>{weite(d.mm === null ? null : d.mm / 10)}
          {!capture.simulated && <button className="plain" disabled={busy} aria-label={`Wurf ${d.number} zurücknehmen`} onClick={() => void act(() => call("withdraw", { project: project.id, step: step.id, number: d.number, reading: 0 }))}><Icon name="x" size={11} /></button>}
        </li>
      ))}
    </ul>
  );
}

const ROWS = Array.from({ length: 10 }, (_, i) => i + 1);
const Head = ({ capture }: { capture: Capture }) => <thead><tr><th>Nr.</th>{capture.persons.map((p) => <th key={p} className="num">{p}</th>)}</tr></thead>;

function GridTable({ capture }: { capture: Capture }) {
  const at = (n: number, r: number) => capture.draft.find((d) => d.number === n && d.reading === r);
  return (
    <div className="group-body table-scroll"><table className="table"><Head capture={capture} />
      <tbody>{ROWS.map((n) => <tr key={n}><td>{n}</td>{capture.persons.map((p, r) => { const d = at(n, r); return <td key={p} className="num">{d && d.mm !== null ? num(d.mm / 10) : ""}</td>; })}</tr>)}</tbody>
    </table></div>
  );
}

function GridInput({ project, step, capture, submit, save }: {
  project: Project; step: Step; capture: Capture; submit: React.ReactNode; save: (work: () => Promise<unknown>) => void;
}) {
  const table = useRef<HTMLTableElement>(null);
  const known = (n: number, r: number) => { const d = capture.draft.find((x) => x.number === n && x.reading === r); return d && d.mm !== null ? num(d.mm / 10) : ""; };
  // Was getippt wurde, bleibt stehen, bis das Paket abgegeben ist.
  const [text, setText] = useState<Record<string, string>>({});
  const stored = useRef<Record<string, string>>({});
  const had = useRef(false);
  useEffect(() => {
    if (had.current && capture.draft.length === 0) { setText({}); stored.current = {}; }
    had.current = capture.draft.length > 0;
  }, [capture.draft.length]);
  const open = (n: number, r: number) => capture.open.some(([a, b]) => a === n && b === r) || known(n, r) !== "";
  function leave(n: number, r: number) {
    const key = `${n}.${r}`, typed = text[key];
    if (typed === undefined || typed === (stored.current[key] ?? known(n, r))) return;
    const value = parseNumber(typed);
    const args = { project: project.id, step: step.id };
    if (typed.trim() === "") save(() => call("withdraw", { ...args, number: n, reading: r }));
    else if (value !== null && value > 0 && value <= 2000) save(() => call("enter", { ...args, value: { number: n, reading: r, mm: mm(value) } }));
    else return;
    stored.current[key] = typed;
  }
  return (
    <>
      <p className="muted">{step.id === "type1" ? "Jede Person misst den markierten Punkt zehnmal." : "Werft zehnmal mit der Anfangseinstellung und markiert jeden Auftreffpunkt. Jede Person misst jeden Punkt."} Notiert verdeckt und tragt danach ein.</p>
      <div className="group-body table-scroll">
        <table className="table grid-input" ref={table}><Head capture={capture} />
          <tbody>{ROWS.map((n) => (
            <tr key={n}><td>{n}</td>{capture.persons.map((p, r) => {
              const shown = text[`${n}.${r}`] ?? known(n, r);
              const wrong = shown.trim() !== "" && (parseNumber(shown) === null || parseNumber(shown)! <= 0 || parseNumber(shown)! > 2000);
              return (
                <td key={p} className="num">
                  <input inputMode="decimal" data-cell={`${n}.${r}`} aria-label={`Nummer ${n}, ${p}, in cm`} aria-invalid={wrong} disabled={!open(n, r)} value={shown}
                    onChange={(e) => setText({ ...text, [`${n}.${r}`]: e.target.value })} onBlur={() => leave(n, r)}
                    onKeyDown={(e) => { if (e.key === "Enter") { e.preventDefault(); const next = table.current?.querySelector<HTMLInputElement>(`[data-cell="${n < 10 ? n + 1 : 1}.${n < 10 ? r : r + 1}"]`); next ? next.focus() : e.currentTarget.blur(); } }} />
                </td>
              );
            })}</tr>
          ))}</tbody>
        </table>
      </div>
      <div className="task-actions">{submit}<span className="why">{capture.open.length > 0 ? `Noch ${plural(capture.open.length, "Wert", "Werte")} offen. Mit der Eingabetaste geht es nach unten.` : ""}</span></div>
    </>
  );
}
