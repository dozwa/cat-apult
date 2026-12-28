// Angaben der Projektleitung. Jede Seite zeigt entweder das Formular oder, was festgelegt ist; geprüft wird im Kern.

import { useEffect, useState } from "react";
import {
  call, Cell, Factor, Form, fromForm, num, parseNumber, plain, plural, Preview, Project, Setting, settingText, signed, Solved, Step, toForm,
} from "./api";
import { useAct } from "./shell";
import { Banner, Pill, Stat } from "./ui";

type Props = { project: Project; step: Step; editable: boolean };

const says = (form: Form | null, key: string) => (typeof form?.[key] === "string" ? (form[key] as string) : "");
const label = (f: Factor) => (f.unit ? `${f.name} in ${f.unit}` : f.name);
const levels = (f: Factor) => Math.round((f.high - f.low) / f.step) + 1;
const level = (f: Factor, i: number) => Math.round((f.low + i * f.step) * 1e6) / 1e6;
const middle = (f: Factor) => level(f, Math.floor((levels(f) - 1) / 2));

/** Rahmen für alle Formulare: bearbeiten, speichern, ändern, und für die anderen nur lesen. */
function Sheet({ project, step, editable, title, waiting, value, why, button, children, saved }: Props & {
  title: string;
  /** Was die anderen lesen, solange nichts festliegt. */
  waiting: string;
  /** Die Angaben für das Protokoll; `null`, solange etwas fehlt. */
  value: Form | null;
  why: string;
  button: string;
  children: React.ReactNode;
  saved: React.ReactNode;
}) {
  const [editing, setEditing] = useState(!step.form || !step.done);
  const { busy, act } = useAct();
  // Hat sich etwas geändert, auf dem diese Angaben beruhen, müssen sie neu gemacht werden.
  const stale = !!step.form && !step.done && step.analysis === null && !step.capture;
  useEffect(() => { if (stale) setEditing(true); }, [stale]);
  if (!editable || !editing) {
    if (!step.form) return <p className="muted">{waiting}</p>;
    return (
      <section className="section">
        <h2>{title}{editable && <button className="link push" onClick={() => setEditing(true)}>Ändern</button>}</h2>
        {saved}
      </section>
    );
  }
  const save = () => value && void act(() => call("form_save", { project: project.id, step: step.id, values: value }).then(() => true)).then((ok) => ok && setEditing(false));
  return (
    <form className="task" onSubmit={(e) => { e.preventDefault(); save(); }}>
      <h2>{title}</h2>
      {children}
      <div className="task-actions">
        <button className="primary" disabled={!value || busy}>{button}</button>
        {step.form && step.done && <button type="button" onClick={() => setEditing(false)}>Abbrechen</button>}
        {!value && <span className="why">{why}</span>}
      </div>
    </form>
  );
}

function Num({ text, onChange, name, hint, width }: { text: string; onChange: (text: string) => void; name: string; hint?: string; width?: number }) {
  const wrong = text.trim() !== "" && parseNumber(text) === null;
  return (
    <label className="field">
      {name}
      <input inputMode="decimal" style={width ? { width } : undefined} value={text} aria-invalid={wrong} onChange={(e) => onChange(e.target.value)} />
      {wrong ? <small className="wrong">Eine Zahl, etwa {plain(12.5)}.</small> : hint && <small>{hint}</small>}
    </label>
  );
}

/** Ein Wert, den es am Katapult gibt. */
function LevelInput({ factor, value, onChange, children }: { factor: Factor; value: number; onChange: (value: number) => void; children?: React.ReactNode }) {
  const n = levels(factor);
  const id = `level-${factor.key}`;
  const known = Array.from({ length: Math.min(n, 201) }, (_, i) => level(factor, i));
  return (
    <div className="field">
      <label htmlFor={id}>{label(factor)}</label>
      <select id={id} value={value} onChange={(e) => onChange(Number(e.target.value))}>
        {!known.includes(value) && <option value={value}>{plain(value)}</option>}
        {known.map((v) => <option key={v} value={v}>{plain(v)}</option>)}
      </select>
      {children}
    </div>
  );
}

const ThrowCount = ({ name, value, onChange }: { name: string; value: number; onChange: (n: number) => void }) => (
  <label className="field">
    {name}
    <select value={value} onChange={(e) => onChange(Number(e.target.value))}>{[10, 15, 20].map((n) => <option key={n} value={n}>{n}</option>)}</select>
    <small>Mehr Würfe machen das Bild sicherer, 10 genügen.</small>
  </label>
);

const settingForm = (factors: Factor[], values: number[]): Form => Object.fromEntries(factors.map((f, i) => [f.key, toForm(values[i])]));
const readSetting = (factors: Factor[], form: Form | null, fallback: (f: Factor) => number) => factors.map((f) => fromForm(form, f.key) ?? fallback(f));
const SettingStats = ({ factors, form }: { factors: Factor[]; form: Form | null }) => (
  <div className="stats">{factors.map((f) => <Stat key={f.key} label={f.name} value={settingText({ unit: f.unit, value: fromForm(form, f.key) ?? 0 })} />)}</div>
);

// ---------------------------------------------------------------- Define

export function RuleForm(props: Props) {
  const { form } = props.step;
  const [tool, setTool] = useState(says(form, "tool") || "Maßband");
  const [note, setNote] = useState(says(form, "note"));
  const [agreed, setAgreed] = useState(form?.agreed === true);
  const rule = (
    <div className="rule">
      <p><strong>Wurfweite</strong> ist die waagerechte Strecke von der vordersten Kante des Katapults bis zur <strong>ersten Stelle, an der der Ball den Boden berührt</strong>.</p>
      <ol>
        <li>Die Stelle sofort markieren, nicht dort, wo der Ball liegen bleibt.</li>
        <li>Mit dem Messmittel von der vordersten Kante bis zur Markierung messen und den Wert notieren.</li>
        <li>Erst dann die Markierung entfernen.</li>
      </ol>
    </div>
  );
  return (
    <Sheet {...props} title="Messvorschrift" waiting="Lest die Messvorschrift gemeinsam. Bestätigen kann sie die Projektleitung." button="Messvorschrift bestätigen"
      value={agreed && tool.trim() ? { agreed, tool, note } : null} why="Erst, wenn alle zugestimmt haben."
      saved={<>{rule}<dl className="facts"><dt>Messmittel</dt><dd>{says(form, "tool")}</dd>{says(form, "note") && <><dt>Eure Absprachen</dt><dd>{says(form, "note")}</dd></>}</dl></>}>
      {rule}
      <label className="field">Messmittel<input value={tool} maxLength={200} onChange={(e) => setTool(e.target.value)} /></label>
      <label className="field">Eure Absprachen<textarea rows={2} maxLength={2000} value={note} onChange={(e) => setNote(e.target.value)} /><small>Zum Beispiel, wer markiert und auf welche Stelle genau gemessen wird.</small></label>
      <label className="check"><input type="checkbox" checked={agreed} onChange={(e) => setAgreed(e.target.checked)} /><span>Wir haben sie gemeinsam gelesen und messen alle so.</span></label>
    </Sheet>
  );
}

/** Die fünf Einstellungen des Katapults, wie im Kern (`sta-sim`), mit einer guten ersten Wahl. */
const PARTS: { part: string; name: string; unit: string; min: number; max: number; vary: boolean; low: number; high: number; value: number }[] = [
  { part: "pull_angle", name: "Abzugswinkel", unit: "Grad", min: 150, max: 180, vary: true, low: 160, high: 180, value: 170 },
  { part: "stop_position", name: "Stoppposition", unit: "", min: 1, max: 6, vary: false, low: 2, high: 3, value: 3 },
  { part: "tower_position", name: "Turmposition", unit: "", min: 1, max: 4, vary: true, low: 2, high: 4, value: 3 },
  { part: "hook_position", name: "Hakenposition", unit: "", min: 1, max: 5, vary: true, low: 2, high: 4, value: 3 },
  { part: "cup_position", name: "Becherposition", unit: "", min: 2, max: 6, vary: false, low: 5, high: 6, value: 6 },
];
interface Line { name: string; unit: string; low: string; high: string; step: string; two: boolean }
const EMPTY: Line = { name: "", unit: "", low: "", high: "", step: "", two: false };

function Position({ name, part, value, onChange }: { name: string; part: { min: number; max: number }; value: number; onChange: (value: number) => void }) {
  return (
    <select aria-label={name} value={value} onChange={(e) => onChange(Number(e.target.value))}>
      {Array.from({ length: part.max - part.min + 1 }, (_, i) => part.min + i).map((v) => <option key={v} value={v}>{v}</option>)}
    </select>
  );
}

export function FactorsForm(props: Props) {
  const { project, step } = props;
  const [parts, setParts] = useState(() => PARTS.map((p) => {
    if (!step.form) return p;
    const factor = step.factors.find((f) => f.part === p.part);
    return factor ? { ...p, vary: true, low: factor.low, high: factor.high } : { ...p, vary: false, value: step.fixed.find((f) => f.name === p.name)?.value ?? p.value };
  }));
  const [own, setOwn] = useState<Line[]>(() => step.factors.filter((f) => !f.part).map((f) => ({ name: f.name, unit: f.unit, low: plain(f.low), high: plain(f.high), step: plain(f.step), two: levels(f) === 2 })));
  const change = (i: number, to: Partial<(typeof PARTS)[number]>) => setParts(parts.map((p, k) => (k === i ? { ...p, ...to } : p)));
  const set = (i: number, to: Partial<Line>) => setOwn(own.map((l, k) => (k === i ? { ...l, ...to } : l)));
  const read = own.map((l) => {
    const low = parseNumber(l.low), high = parseNumber(l.high);
    if (low === null || high === null) return null;
    const by = l.two ? high - low : parseNumber(l.step);
    return l.name.trim() && by !== null && by > 0 ? { name: l.name.trim(), unit: l.unit.trim(), low: toForm(low), high: toForm(high), step: toForm(by) } : null;
  });
  const varied = parts.filter((p) => p.vary);
  const [hook, cup] = ["hook_position", "cup_position"].map((id) => parts.find((p) => p.part === id)!);
  const count = varied.length + own.length;
  const why = varied.some((p) => p.low >= p.high) ? "Tief muss kleiner sein als hoch."
    : (cup.vary ? cup.low : cup.value) <= (hook.vary ? hook.high : hook.value) ? "Der Becher muss immer weiter außen sitzen als der Haken."
    : count < 2 ? "Verstellt mindestens zwei Einstellungen."
    : count > 6 ? "Höchstens sechs Faktoren gehen."
    : read.every(Boolean) ? "" : "Der eigene Faktor braucht Name, beide Stufen und Teilung.";
  const value = {
    factors: [...varied.map((p) => ({ part: p.part, low: toForm(p.low), high: toForm(p.high) })), ...read],
    fixed: parts.filter((p) => !p.vary).map((p) => ({ part: p.part, value: toForm(p.value) })),
  };
  return (
    <Sheet {...props} title="Faktoren" waiting="Überlegt gemeinsam, welche Einstellungen ihr im Versuch verstellt. Eintragen kann es die Projektleitung." button="Faktoren festlegen"
      value={why ? null : value} why={why}
      saved={<FactorTable factors={step.factors} fixed={step.fixed} />}>
      <div className="group-body table-scroll">
        <table className="table parts">
          <thead><tr><th>Einstellung</th><th>Im Versuch</th><th>Tief</th><th>Hoch</th></tr></thead>
          <tbody>{parts.map((p, i) => (
            <tr key={p.part}>
              <td>{p.name}<small>{p.min} bis {p.max} {p.unit}</small></td>
              <td><select aria-label={`${p.name} im Versuch`} value={p.vary ? "vary" : "fixed"} onChange={(e) => change(i, { vary: e.target.value === "vary" })}><option value="vary">verstellen</option><option value="fixed">bleibt fest auf</option></select></td>
              {p.vary ? (
                <>
                  <td><Position name={`${p.name} tief`} part={p} value={p.low} onChange={(low) => change(i, { low })} /></td>
                  <td><Position name={`${p.name} hoch`} part={p} value={p.high} onChange={(high) => change(i, { high })} /></td>
                </>
              ) : <td colSpan={2}><Position name={`${p.name} fest`} part={p} value={p.value} onChange={(v) => change(i, { value: v })} /></td>}
            </tr>
          ))}</tbody>
        </table>
      </div>
      {own.map((l, i) => (
        <fieldset key={i} className="factor">
          <legend>Eigener Faktor<button type="button" className="link" onClick={() => setOwn(own.filter((_, k) => k !== i))}>Entfernen</button></legend>
          <label className="field">Name<input value={l.name} maxLength={40} placeholder="Zahl der Gummis" onChange={(e) => set(i, { name: e.target.value })} /></label>
          <label className="field">Einheit<input value={l.unit} maxLength={20} onChange={(e) => set(i, { unit: e.target.value })} /></label>
          <Num name="Tiefe Stufe" text={l.low} onChange={(low) => set(i, { low })} />
          <Num name="Hohe Stufe" text={l.high} onChange={(high) => set(i, { high })} />
          {!l.two && <Num name="Teilung" text={l.step} onChange={(by) => set(i, { step: by })} hint="Kleinster Schritt, den ihr einstellen könnt." />}
          <label className="check wide"><input type="checkbox" checked={l.two} onChange={(e) => set(i, { two: e.target.checked })} /><span>Es gibt nur diese beiden Stufen</span></label>
        </fieldset>
      ))}
      {!project.simulated && count < 6 && <div><button type="button" onClick={() => setOwn([...own, EMPTY])}>Eigener Faktor</button></div>}
    </Sheet>
  );
}

function FactorTable({ factors, fixed }: { factors: Factor[]; fixed: Setting[] }) {
  return (
    <div className="group-body table-scroll">
      <table className="table">
        <thead><tr><th>Faktor</th><th className="num">Tief</th><th className="num">Hoch</th><th>Einstellbar</th></tr></thead>
        <tbody>
          {factors.map((f) => (
            <tr key={f.key}><td>{f.name}</td><td className="num">{settingText({ unit: f.unit, value: f.low })}</td><td className="num">{settingText({ unit: f.unit, value: f.high })}</td>
              <td>{levels(f) === 2 ? "nur diese beiden Stufen" : `in Schritten von ${settingText({ unit: f.unit, value: f.step })}`}</td></tr>
          ))}
          {fixed.map((s) => <tr key={s.name} className="muted"><td>{s.name}</td><td className="num" colSpan={2}>{settingText(s)}</td><td>bleibt fest</td></tr>)}
        </tbody>
      </table>
    </div>
  );
}

export function GeometryForm(props: Props) {
  const { project, step } = props;
  const { factors, form } = step;
  const sides = [{ key: "short", name: "Kürzeste Weite", at: (f: Factor) => f.low }, { key: "long", name: "Längste Weite", at: (f: Factor) => f.high }] as const;
  const [at, setAt] = useState(() => sides.map((s) => readSetting(factors, (form?.[s.key] as Form) ?? null, s.at)));
  const [throws, setThrows] = useState(() => sides.map((s) => { const v = form?.[`${s.key}_cm`]; return Array.isArray(v) ? (v as number[]).map((x) => num(x / 1000)) : ["", "", ""]; }));
  const { busy, act } = useAct();
  const read = throws.map((t) => t.map(parseNumber));
  const ready = read.every((t) => t.every((v) => v !== null && v > 0));
  const put = <T,>(list: T[], i: number, v: T) => list.map((x, k) => (k === i ? v : x));
  const go = (i: number) => void act(() => Promise.all([1, 2, 3].map((n) => call<number>("try_out", { project: project.id, values: settingForm(factors, at[i]), series: sides[i].key, number: n }))))
    .then((v) => v && setThrows(put(throws, i, v.map(num))));
  return (
    <Sheet {...props} title="Reichweite vermessen" waiting="Sucht die kürzeste und die längste Weite. Eintragen kann sie die Projektleitung." button="Vermessung eintragen"
      value={ready ? Object.fromEntries(sides.flatMap((s, i) => [[s.key, settingForm(factors, at[i])], [`${s.key}_cm`, read[i].map((v) => toForm(v!))]])) : null}
      why="Je drei Würfe für beide Einstellungen."
      saved={<div className="group-body table-scroll"><table className="table"><thead><tr><th /><th>Einstellung</th><th className="num">Weiten in cm</th></tr></thead><tbody>
        {sides.map((s) => <tr key={s.key}><td>{s.name}</td><td>{factors.map((f) => `${f.name} ${settingText({ unit: f.unit, value: fromForm(form?.[s.key] as Form, f.key) ?? 0 })}`).join(", ")}</td><td className="num">{((form?.[`${s.key}_cm`] as number[]) ?? []).map((v) => num(v / 1000)).join(" / ")}</td></tr>)}
      </tbody></table></div>}>
      {sides.map((s, i) => (
        <fieldset key={s.key} className="factor">
          <legend>{s.name}</legend>
          {factors.map((f, k) => <LevelInput key={f.key} factor={f} value={at[i][k]} onChange={(v) => { setAt(put(at, i, put(at[i], k, v))); if (project.simulated) setThrows(put(throws, i, ["", "", ""])); }} />)}
          {project.simulated ? (
            <div className="field wide"><span>Drei Würfe</span><span className="task-actions"><button type="button" disabled={busy} onClick={() => go(i)}>Dreimal werfen</button><span>{throws[i].every(Boolean) ? `${throws[i].join(" / ")} cm` : <span className="why">Noch nicht geworfen</span>}</span></span></div>
          ) : throws[i].map((t, k) => <Num key={k} name={`Wurf ${k + 1} in cm`} text={t} onChange={(v) => setThrows(put(throws, i, put(throws[i], k, v)))} />)}
        </fieldset>
      ))}
    </Sheet>
  );
}

export function TargetForm(props: Props) {
  const { form } = props.step;
  const [cm, setCm] = useState(plain(fromForm(form, "cm") ?? 300));
  const [tolerance, setTolerance] = useState(plain(fromForm(form, "tolerance") ?? 15));
  const a = parseNumber(cm), b = parseNumber(tolerance);
  return (
    <Sheet {...props} title="Zielweite" waiting="Wählt ein Ziel, das euer Katapult erreicht. Festlegen kann es die Projektleitung." button="Ziel festlegen"
      value={a !== null && b !== null ? { cm: toForm(a), tolerance: toForm(b) } : null} why="Zwei Zahlen in cm."
      saved={<div className="stats"><Stat label="Zielweite" value={`${plain(fromForm(form, "cm") ?? 0)} cm`} /><Stat label="Toleranz" value={`± ${plain(fromForm(form, "tolerance") ?? 0)} cm`} /></div>}>
      <div className="fields">
        <Num name="Zielweite in cm" text={cm} onChange={setCm} />
        <Num name="Toleranz in cm" text={tolerance} onChange={setTolerance} hint="So weit darf ein Wurf nach oben und unten abweichen." />
      </div>
    </Sheet>
  );
}

export function StartForm(props: Props) {
  const { project, step } = props;
  const { factors, form, target } = step;
  const [values, setValues] = useState(() => readSetting(factors, form, middle));
  const [count, setCount] = useState(typeof form?.throws === "number" ? form.throws : 10);
  const [tries, setTries] = useState<{ at: string; cm: number }[]>([]);
  const { busy, act } = useAct();
  const describe = factors.map((f, i) => settingText({ unit: f.unit, value: values[i] })).join(", ");
  return (
    <Sheet {...props} title="Anfangseinstellung" waiting="Sucht gemeinsam eine Einstellung nahe am Ziel. Festlegen kann sie die Projektleitung." button="Anfangseinstellung festlegen"
      value={{ ...settingForm(factors, values), throws: count }} why=""
      saved={<><SettingStats factors={factors} form={form} /><p className="muted">Ausgangslage mit {String(form?.throws ?? "")} Würfen.</p></>}>
      <div className="fields">{factors.map((f, i) => <LevelInput key={f.key} factor={f} value={values[i]} onChange={(v) => setValues(values.map((x, k) => (k === i ? v : x)))} />)}</div>
      {project.simulated ? (
        <>
          <div className="task-actions">
            <button type="button" disabled={busy} onClick={() => void act(() => call<number>("try_out", { project: project.id, values: settingForm(factors, values), series: "start", number: tries.length + 1 })).then((cm) => cm !== undefined && setTries([{ at: describe, cm }, ...tries]))}>Probewurf</button>
            {target && <span className="why">Ziel: {plain(target.cm)} cm. Verstellt je Wurf nur einen Faktor.</span>}
          </div>
          {tries.length > 0 && <ul className="draft">{tries.slice(0, 8).map((t, i) => <li key={tries.length - i} className={i === 0 ? "fresh" : ""}><small>{t.at}</small>{num(t.cm)} cm</li>)}</ul>}
        </>
      ) : <p className="muted">Probiert am Katapult und verstellt je Wurf nur einen Faktor. Die Probewürfe tragt ihr nicht ein.</p>}
      <div className="fields"><ThrowCount name="Würfe für die Ausgangslage" value={count} onChange={setCount} /></div>
      <p className="muted">Mit dieser Einstellung werft ihr die Testwürfe und die Ausgangslage.</p>
    </Sheet>
  );
}

function TextForm({ fields, title, waiting, button, intro, ...props }: Props & {
  title: string; waiting: string; button: string; intro?: React.ReactNode; fields: { key: string; name: string; hint: string }[];
}) {
  const { form } = props.step;
  const [text, setText] = useState<Record<string, string>>(() => Object.fromEntries(fields.map((f) => [f.key, says(form, f.key)])));
  return (
    <Sheet {...props} title={title} waiting={waiting} button={button} value={fields.every((f) => text[f.key].trim()) ? text : null} why="Alle Felder ausfüllen, ein Satz genügt."
      saved={<>{intro}<dl className="facts">{fields.map((f) => <div key={f.key}><dt>{f.name}</dt><dd>{says(form, f.key)}</dd></div>)}</dl></>}>
      {intro}
      {fields.map((f) => <label key={f.key} className="field">{f.name}<textarea rows={2} maxLength={2000} value={text[f.key]} onChange={(e) => setText({ ...text, [f.key]: e.target.value })} /><small>{f.hint}</small></label>)}
    </Sheet>
  );
}

export function CharterForm(props: Props) {
  const { target } = props.step;
  return (
    <TextForm {...props} title="Projektauftrag" waiting="Formuliert den Auftrag gemeinsam. Eintragen kann ihn die Projektleitung." button="Auftrag festlegen"
      intro={target && <p className="muted">Ziel: {plain(target.cm)} ± {plain(target.tolerance)} cm. Wer welche Rolle hat, steht unter „Gruppe“.</p>}
      fields={[
        { key: "problem", name: "Problem", hint: "Was klappt jetzt nicht? Nehmt eine Zahl aus den Testwürfen." },
        { key: "goal", name: "Ziel", hint: "Woran erkennt ihr am Ende, dass ihr es geschafft habt?" },
        { key: "scope", name: "Umfang", hint: "Was gehört dazu, was ausdrücklich nicht?" },
      ]} />
  );
}

export function ReflectionForm(props: Props) {
  return (
    <TextForm {...props} title="Reflexion" waiting="Beantwortet die Fragen gemeinsam. Eintragen kann sie die Projektleitung." button="Antworten eintragen"
      fields={[
        { key: "worked", name: "Was hat gut funktioniert?", hint: "Zum Beispiel ein Schritt, der euch viel gebracht hat." },
        { key: "errors", name: "Welche Fehlerquellen habt ihr gefunden?", hint: "Am Katapult, beim Messen, im Ablauf." },
        { key: "change", name: "Was würdet ihr beim nächsten Mal anders machen?", hint: "Möglichst konkret." },
        { key: "learned", name: "Welche Methode war am lehrreichsten, und warum?", hint: "Das hilft euch später im Bericht." },
      ]} />
  );
}

// ---------------------------------------------------------------- Measure, Analyze

export function MeasuringForm(props: Props) {
  const { project, step } = props;
  const { form } = step;
  const known = Array.isArray(form?.persons) ? (form.persons as string[]) : null;
  const [reference, setReference] = useState(plain(fromForm(form, "reference") ?? step.target?.cm ?? 300));
  const [persons, setPersons] = useState<string[]>(() => known ?? (project.people.length > 1 ? project.people.map((p) => p.name).slice(0, 3) : ["Person 1", "Person 2", "Person 3"]));
  const cm = parseNumber(reference);
  const names = persons.map((p) => p.trim());
  const ready = cm !== null && names.every(Boolean) && new Set(names).size === names.length;
  return (
    <Sheet {...props} title="Wer misst was?" waiting="Die Projektleitung trägt ein, wer misst." button="Festlegen"
      value={ready ? { reference: toForm(cm), persons: names } : null} why="Ein Bezugswert und zwei bis vier verschiedene Namen."
      saved={<div className="stats"><Stat label="Bezugswert" value={`${num(fromForm(form, "reference") ?? 0)} cm`} /><Stat label="Es messen" value={known?.length ?? 0} detail={known?.join(", ")} /></div>}>
      <p>Markiert einen festen Punkt auf dem Boden. Jede Person misst ihn zehnmal, verdeckt vor den anderen.</p>
      <div className="fields">
        <Num name="Bezugswert in cm" text={reference} onChange={setReference} hint={project.simulated ? "So weit liegt der markierte Punkt entfernt." : "Einmal besonders sorgfältig gemessen, am besten zu zweit."} />
        {persons.map((p, i) => (
          <label key={i} className="field">Person {i + 1}<input value={p} maxLength={80} onChange={(e) => setPersons(persons.map((x, k) => (k === i ? e.target.value : x)))} />
            {persons.length > 2 && <button type="button" className="link" onClick={() => setPersons(persons.filter((_, k) => k !== i))}>Entfernen</button>}</label>
        ))}
      </div>
      {persons.length < 4 && <div><button type="button" onClick={() => setPersons([...persons, ""])}>Weitere Person</button></div>}
    </Sheet>
  );
}

const FRACTION: Record<string, string> = { full: "Alle Kombinationen", half: "Die Hälfte der Kombinationen", quarter: "Ein Viertel der Kombinationen" };

export function DesignForm(props: Props) {
  const { project, step } = props;
  const { factors, form } = step;
  const read = (key: string, fallback: number) => (typeof form?.[key] === "number" ? (form[key] as number) : fallback);
  const [replicates, setReplicates] = useState(read("replicates", factors.length > 3 ? 2 : 3));
  const [center, setCenter] = useState(read("center_points", factors.some((f) => levels(f) % 2 === 1) ? 4 : 0));
  const [fraction, setFraction] = useState(says(form, "fraction") || "full");
  const [blocks, setBlocks] = useState(form?.blocks === true);
  const value = { replicates, center_points: center, fraction, blocks };
  const key = JSON.stringify(value);
  const [shown, setShown] = useState<{ data: Preview | null; error: string }>({ data: null, error: "" });
  useEffect(() => {
    let current = true;
    call<Preview>("preview", { project: project.id, form: JSON.parse(key) }).then((data) => current && setShown({ data, error: "" }), (e) => current && setShown({ data: null, error: String(e) }));
    return () => { current = false; };
  }, [key, project.id]);
  const p = shown.data;
  const facts = p && (
    <>
      <div className="stats">
        <Stat label="Würfe" value={p.runs} detail={`${plural(p.combinations, "Kombination", "Kombinationen")}${p.center ? `, dazu ${p.center} in der Mitte` : ""}`} />
        <Stat label="Dauer" value={p.minutes < 90 ? `${p.minutes} min` : `${num(p.minutes / 60)} h`} detail="bei 2 Minuten je Wurf" />
      </div>
      {p.aliases.length > 0 && <Banner kind="warning">Dieser Plan kann nicht trennen: {p.aliases.join("; ")}.</Banner>}
    </>
  );
  return (
    <Sheet {...props} title="Versuchsplan" waiting="Besprecht, wie viele Würfe ihr schafft. Festlegen kann den Plan die Projektleitung." button="Plan festlegen" value={p ? value : null} why={shown.error}
      saved={<>{facts}<p className="muted">{FRACTION[fraction]}, je {replicates}-mal geworfen{blocks ? ", in zwei Blöcken" : ""}. Die Reihenfolge ist ausgelost.</p></>}>
      <div className="fields">
        <label className="field">Wiederholungen je Kombination<select value={replicates} onChange={(e) => setReplicates(Number(e.target.value))}>{[1, 2, 3, 4, 5].map((n) => <option key={n} value={n}>{n}</option>)}</select><small>Mindestens zwei, sonst ist die Streuung nicht zu erkennen.</small></label>
        <label className="field">Würfe in der Mitte<select value={center} disabled={p !== null && !p.can_center} onChange={(e) => setCenter(Number(e.target.value))}>{[0, 2, 4, 6, 8].map((n) => <option key={n} value={n}>{n}</option>)}</select><small>Sie zeigen, ob die Weite in der Mitte abknickt.</small></label>
        {factors.length > 2 && <label className="field">Umfang<select value={fraction} onChange={(e) => setFraction(e.target.value)}>{Object.entries(FRACTION).filter(([k]) => k !== "quarter" || factors.length > 4).map(([k, v]) => <option key={k} value={k}>{v}</option>)}</select></label>}
      </div>
      <label className="check"><input type="checkbox" checked={blocks} onChange={(e) => setBlocks(e.target.checked)} /><span>In zwei Blöcken werfen<small>Sinnvoll, wenn zwischendurch eine lange Pause liegt oder das Gummi gewechselt wird.</small></span></label>
      {facts}
    </Sheet>
  );
}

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

export function HandForm(props: Props) {
  const { step } = props;
  const lines = [...step.factors.map((f) => ({ key: f.key, name: f.name })), { key: "ab", name: "Wechselwirkung" }];
  const [text, setText] = useState<Record<string, string>>(() => Object.fromEntries(lines.map((l) => { const v = fromForm(step.form, l.key); return [l.key, v === null ? "" : num(v)]; })));
  const read = lines.map((l) => [l.key, parseNumber(text[l.key])] as const);
  return (
    <Sheet {...props} title="Effekte in cm" waiting="Rechnet mit. Die Werte trägt die Projektleitung ein." button="Werte eintragen"
      value={read.every(([, v]) => v !== null) ? Object.fromEntries(read.map(([k, v]) => [k, toForm(v!)])) : null} why="Alle drei Werte mit Vorzeichen."
      saved={<div className="stats">{lines.map((l) => <Stat key={l.key} label={l.name} value={`${signed(fromForm(step.form, l.key) ?? 0)} cm`} />)}</div>}>
      <div className="fields">{lines.map((l) => <Num key={l.key} name={l.name} text={text[l.key]} onChange={(v) => setText({ ...text, [l.key]: v })} />)}</div>
    </Sheet>
  );
}

// ---------------------------------------------------------------- Improve

export function SettingForm(props: Props) {
  const { project, step } = props;
  const { factors, form, target } = step;
  const full = project.template === "full";
  const [values, setValues] = useState(() => readSetting(factors, form, middle));
  const [count, setCount] = useState(typeof form?.throws === "number" ? form.throws : 10);
  const [solved, setSolved] = useState<{ free: number; at: Solved } | null>(null);
  const { busy, act } = useAct();
  const put = (i: number, value: number) => values.map((v, k) => (k === i ? value : v));
  const solve = (free: number) => void act(() => call<Solved>("solve", { project: project.id, values, free })).then((at) => {
    if (!at) return;
    setSolved({ free, at });
    if (at.choices.length) setValues(put(free, at.choices[0][0]));
  });
  const f = solved && factors[solved.free];
  return (
    <Sheet {...props} title={target ? `Einstellung für ${plain(target.cm)} cm` : "Einstellung"} waiting="Beratet gemeinsam. Festlegen kann die Einstellung die Projektleitung." button="Einstellung festlegen"
      value={{ ...settingForm(factors, values), ...(full ? { throws: count } : {}) }} why=""
      saved={<><SettingStats factors={factors} form={form} />{full && <p className="muted">Bestätigung mit {String(form?.throws ?? "")} Würfen.</p>}</>}>
      {step.suggestions.length > 0 && (
        <div className="group-body table-scroll">
          <table className="table">
            <thead><tr>{factors.map((x) => <th key={x.key}>{x.name}</th>)}<th className="num">Laut Modell</th><th /></tr></thead>
            <tbody>{step.suggestions.map((s) => {
              const chosen = s.values.every((v, i) => v === values[i]);
              return (
                <tr key={s.values.join()}>
                  {s.values.map((v, i) => <td key={factors[i].key}>{settingText({ unit: factors[i].unit, value: v })}</td>)}
                  <td className="num">{num(s.cm)} cm</td>
                  <td className="actions">{chosen ? <Pill tone="green">gewählt</Pill> : <button type="button" className="link" onClick={() => { setValues(s.values); setSolved(null); }}>Nehmen</button>}</td>
                </tr>
              );
            })}</tbody>
          </table>
        </div>
      )}
      {full && step.suggestions.length === 0 && <Banner kind="warning">Das Modell findet keine einstellbare Kombination für dieses Ziel. Wählt eine, die möglichst nah herankommt, oder öffnet Define wieder und ändert das Ziel.</Banner>}
      <div className="fields">
        {factors.map((x, i) => {
          const others = factors.filter((_, k) => k !== i);
          return (
            <LevelInput key={x.key} factor={x} value={values[i]} onChange={(v) => { setValues(put(i, v)); setSolved(null); }}>
              <button type="button" className="link" disabled={busy} onClick={() => solve(i)}>
                {others.length === 1 ? `Passend zu ${others[0].name} ${plain(values[1 - i])} berechnen` : "Passend zu den anderen berechnen"}
              </button>
            </LevelInput>
          );
        })}
      </div>
      {solved && f && (solved.at.exact !== null
        ? <p>{f.name}: rechnerisch {settingText({ unit: f.unit, value: Math.round(solved.at.exact * 10) / 10 })}. Einstellbar {solved.at.choices.length > 1 ? "sind" : "ist"} {solved.at.choices.map(([v, cm]) => `${settingText({ unit: f.unit, value: v })} (${num(cm)} cm)`).join(" oder ")}.</p>
        : <Banner kind="warning">So ist das Ziel nicht zu erreichen: Mit {f.name} allein kommt ihr nur auf {num(solved.at.low)} bis {num(solved.at.high)} cm. Ändert zuerst einen anderen Faktor.</Banner>)}
      {full && <div className="fields"><ThrowCount name="Würfe zur Bestätigung" value={count} onChange={setCount} /></div>}
      <p className="muted">Nach dem ersten Bestätigungswurf steht die Einstellung fest.</p>
    </Sheet>
  );
}

const FORMS: Record<string, (props: Props) => React.ReactNode> = {
  measuring_rule: RuleForm, factors: FactorsForm, geometry: GeometryForm, target: TargetForm, start_setting: StartForm, charter: CharterForm,
  type1: MeasuringForm, design: DesignForm, hand_effects: HandForm, setting: SettingForm, reflection: ReflectionForm,
};

export function StepForm(props: Props) {
  const Found = FORMS[props.step.id];
  return Found ? <Found {...props} /> : null;
}
