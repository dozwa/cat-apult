// Angaben der Projektleitung: Effekte von Hand und die gewählte Einstellung.

import { useState } from "react";
import { call, Cell, num, parseNumber, plain, Project, settingText, signed, Solved, Step } from "./api";
import { useAct } from "./shell";
import { Banner, Stat } from "./ui";

export function ByCombination({ cells }: { cells: Cell[] }) {
  return (
    <section className="section">
      <h2>Eure Würfe nach Kombination</h2>
      <div className="group-body table-scroll">
        <table className="table">
          <thead><tr>{cells[0].setting.map((s) => <th key={s.name}>{s.name}</th>)}<th className="num" colSpan={3}>Weiten in cm</th></tr></thead>
          <tbody>
            {cells.map((c) => (
              <tr key={c.high.join()}>
                {c.setting.map((s, i) => <td key={s.name}>{settingText(s)} <span className="muted">({c.high[i] ? "hoch" : "tief"})</span></td>)}
                {c.values.map((v, i) => <td key={i} className="num">{num(v)}</td>)}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}

export function HandForm({ project, step, editable }: { project: Project; step: Step; editable: boolean }) {
  const lines = [...step.factors.map((f) => ({ key: f.key, name: f.name })), { key: "ab", name: "Wechselwirkung" }];
  const saved = step.form;
  const [text, setText] = useState<Record<string, string>>(() => Object.fromEntries(lines.map((l) => [l.key, saved ? num(saved[l.key] / 1000) : ""])));
  const [editing, setEditing] = useState(!saved);
  const { busy, act } = useAct();
  if (!editable || !editing) {
    if (!saved) return <p className="muted">Rechnet mit. Die Werte trägt die Projektleitung ein.</p>;
    return (
      <section className="section">
        <h2>Von Hand gerechnet{editable && <button className="link push" onClick={() => setEditing(true)}>Ändern</button>}</h2>
        <div className="stats">{lines.map((l) => <Stat key={l.key} label={l.name} value={`${signed(saved[l.key] / 1000)} cm`} />)}</div>
      </section>
    );
  }
  const values = Object.fromEntries(lines.map((l) => [l.key, parseNumber(text[l.key])]));
  const ready = lines.every((l) => values[l.key] !== null);
  const save = () => ready && void act(() => call("form_save", {
    project: project.id, step: step.id, values: Object.fromEntries(lines.map((l) => [l.key, Math.round(values[l.key]! * 1000)])),
  }).then(() => true)).then((ok) => ok && setEditing(false));
  return (
    <form className="task" onSubmit={(e) => { e.preventDefault(); save(); }}>
      <h2>Effekte in cm</h2>
      <div className="fields">
        {lines.map((l) => {
          const wrong = text[l.key].trim() !== "" && values[l.key] === null;
          return (
            <label key={l.key} className="field">
              {l.name}
              <input inputMode="decimal" value={text[l.key]} aria-invalid={wrong} onChange={(e) => setText({ ...text, [l.key]: e.target.value })} />
              {wrong && <small className="wrong">Eine Zahl, etwa {plain(12.5)}.</small>}
            </label>
          );
        })}
      </div>
      <div className="task-actions"><button className="primary" disabled={!ready || busy}>Werte eintragen</button>{!ready && <span className="why">Alle drei Werte mit Vorzeichen.</span>}</div>
    </form>
  );
}

export function SettingForm({ project, step, editable }: { project: Project; step: Step; editable: boolean }) {
  const saved = step.form;
  const [values, setValues] = useState<number[]>(() => step.factors.map((f) => (saved ? saved[f.key] / 1000 : (f.low + f.high) / 2)));
  const [editing, setEditing] = useState(!saved);
  const [solved, setSolved] = useState<{ free: number; at: Solved } | null>(null);
  const { busy, act } = useAct();
  if (!editable || !editing) {
    if (!saved) return <p className="muted">Beratet gemeinsam. Festlegen kann die Einstellung die Projektleitung.</p>;
    return (
      <section className="section">
        <h2>Festgelegt{editable && <button className="link push" onClick={() => setEditing(true)}>Ändern</button>}</h2>
        <div className="stats">{step.factors.map((f) => <Stat key={f.key} label={f.name} value={`${plain(saved[f.key] / 1000)} ${f.unit}`} />)}</div>
      </section>
    );
  }
  const choose = (i: number, value: number) => { setValues(values.map((v, k) => (k === i ? value : v))); setSolved(null); };
  // Der Kern bekommt den festen Faktor und sucht den anderen.
  const solve = (free: number) => void act(() => call<Solved>("solve", { project: project.id, fixed: 1 - free, value: values[1 - free] })).then((at) => {
    if (!at) return;
    setSolved({ free, at });
    if (at.value !== null) setValues(values.map((v, k) => (k === free ? at.value! : v)));
  });
  const save = () => void act(() => call("form_save", {
    project: project.id, step: step.id, values: Object.fromEntries(step.factors.map((f, i) => [f.key, Math.round(values[i] * 1000)])),
  }).then(() => true)).then((ok) => ok && setEditing(false));
  return (
    <section className="task">
      <h2>Einstellung für {plain(step.target.cm)} cm</h2>
      <div className="fields">
        {step.factors.map((f, i) => {
          const options = Array.from({ length: Math.round((f.high - f.low) / f.step) + 1 }, (_, k) => f.low + k * f.step);
          return (
            <div key={f.key} className="field">
              <label htmlFor={`f-${f.key}`}>{f.name} in {f.unit}</label>
              <select id={`f-${f.key}`} value={values[i]} onChange={(e) => choose(i, Number(e.target.value))}>{options.map((o) => <option key={o} value={o}>{plain(o)}</option>)}</select>
              <button className="link" disabled={busy} onClick={() => solve(i)}>Passend zu {step.factors[1 - i].name} {plain(values[1 - i])} berechnen</button>
            </div>
          );
        })}
      </div>
      {solved && (solved.at.exact !== null
        ? <p>Rechnerisch {num(solved.at.exact)} {step.factors[solved.free].unit}, einstellbar {plain(solved.at.value!)} {step.factors[solved.free].unit}.</p>
        : <Banner kind="warning">So ist das Ziel nicht zu erreichen: Mit {step.factors[solved.free].name} allein kommt ihr nur auf {num(solved.at.low)} bis {num(solved.at.high)} cm. Ändert zuerst {step.factors[1 - solved.free].name}.</Banner>)}
      <div className="task-actions"><button className="primary" disabled={busy} onClick={save}>Einstellung festlegen</button><span className="why">Nach dem ersten Bestätigungswurf steht sie fest.</span></div>
    </section>
  );
}
