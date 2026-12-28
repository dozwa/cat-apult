// Ein Arbeitsschritt. Die Seite zeigt je nach Rolle genau eine Aufgabe; was gerade nicht geht, sagt der Kern.

import { useState } from "react";
import { call, Capture, Draft, listing, num, plain, plural, Project, ROLE, settingText, Step, useView, when } from "./api";
import { ByCombination, HandForm, SettingForm } from "./Forms";
import { HintDialog } from "./HintDialog";
import { JudgementPart } from "./JudgementPart";
import { Result } from "./Result";
import { useAct, useShell } from "./shell";
import { Banner, Group, Icon, Modal, PageHeader, Pill } from "./ui";

/** Ein Satz je Schritt: was hier geschieht. Alles Weitere steht unter „Nachschlagen“. */
const INTRO: Record<string, string> = {
  baseline: "Fünf Würfe mit der Anfangseinstellung zeigen, wie gut das Katapult jetzt trifft.",
  trials: "Zwölf Würfe nach Plan, in ausgeloster Reihenfolge. Zu sehen ist immer nur der nächste.",
  hand_effects: "Rechnet die drei Effekte selbst aus. Danach vergleicht ihr mit dem Modell.",
  model: "Die App rechnet die Effekte aus den zwölf Würfen und vergleicht sie mit euren.",
  setting: "Legt die Einstellung fest, mit der ihr das Ziel treffen wollt.",
  forecast: "Was erwartet ihr von dieser Einstellung? Die Prognose steht fest, bevor ihr werft.",
  confirmation: "Fünf neue Würfe zeigen, ob die Prognose stimmt.",
};

export function StepPage({ project, step: id }: { project: Project; step: string }) {
  const { revision } = useShell();
  const [all, setAll] = useState(false);
  const { data: step, error } = useView<Step>("step", { project: project.id, step: id, all }, revision);
  const [hinting, setHinting] = useState(false);
  if (error) return <Banner kind="error">{error}</Banner>;
  if (!step) return null;
  const stage = project.stages.find((s) => s.stage === step.stage)!;
  const leads = project.viewer === "lead";
  const open = !step.blocked;
  const hints = project.hints.filter((h) => h.step === step.id || (!h.step && !project.finished));
  const values = step.capture ? { entered: step.capture.entered.length, total: step.capture.total } : null;
  return (
    <>
      <PageHeader
        title={step.title}
        subtitle={<>
          <span>{stage.title}</span>
          <Pill tone={leads ? "blue" : "gray"}>{ROLE[project.viewer]}</Pill>
          {project.simulated && <Pill tone="yellow">Simulierte Daten</Pill>}
          {stage.status === "closed" && <Pill tone="green">abgeschlossen</Pill>}
          {stage.status === "recheck" && <Pill tone="yellow">neu prüfen</Pill>}
        </>}
      >
        {project.viewer === "course_lead" && project.options.hints && <button onClick={() => setHinting(true)}>Hinweis senden …</button>}
      </PageHeader>
      <p className="intro">{INTRO[step.id]}</p>
      {hints.map((h) => <Banner key={h.at + h.text} kind="warning"><strong>Hinweis der Kursleitung:</strong> {h.text}</Banner>)}
      {project.viewer === "gone" && <Banner kind="warning">Du gehörst nicht mehr zu dieser Gruppe. Du siehst den Stand von deinem Ausscheiden.</Banner>}
      {step.blocked && stage.status !== "closed" && <p className="state-line"><Icon name="lock" />{step.blocked}</p>}
      {step.returned.map((r) => (
        <Banner key={r.id} kind="warning">
          {r.numbers.length === 1 ? `Wurf ${r.numbers[0]} kam` : `Die Würfe ${listing(r.numbers)} kamen`} von der Projektleitung zurück: „{r.note}“ Bitte noch einmal abgeben.
        </Banner>
      ))}
      {open && step.capture && !project.finished && <CapturePart project={project} step={step} capture={step.capture} all={all} setAll={setAll} />}
      {step.inbox.length > 0 && <Inbox project={project} step={step} />}
      {step.id === "hand_effects" && step.by_combination.length > 0 && <ByCombination cells={step.by_combination} />}
      {step.id === "hand_effects" && (open || step.form) && <HandForm project={project} step={step} editable={leads && open} />}
      {step.id === "setting" && (open || step.form) && <SettingForm project={project} step={step} editable={leads && open} />}
      {step.analysis && <Analysis project={project} step={step} ready={!values || values.entered === values.total} />}
      {step.judgement && <JudgementPart project={project} judgement={step.judgement} />}
      {step.rows.length > 0 && <Rows project={project} step={step} />}
      <Foot project={project} step={step} />
      {hinting && <HintDialog project={project} step={step.id} onClose={() => setHinting(false)} />}
    </>
  );
}

function CapturePart({ project, step, capture, all, setAll }: { project: Project; step: Step; capture: Capture; all: boolean; setAll: (all: boolean) => void }) {
  const { busy, act } = useAct();
  const [last, setLast] = useState<number | null>(null);
  const missing = capture.total - capture.entered.length;
  if (missing === 0) return null;
  const can = project.viewer === "lead" || project.viewer === "documentation";
  const mine = capture.open.length + capture.draft.length;
  const solo = !project.course;
  const docs = project.people.filter((p) => p.role === "documentation");
  if (!can || (mine === 0 && capture.waiting.length === 0)) {
    const who = docs.length ? listing(docs.map((d) => d.name)) : project.people.find((p) => p.role === "lead")?.name;
    return (
      <div className="state-line">
        <Icon name="target" />
        <span>
          {capture.entered.length} von {capture.total} Würfen sind im Projekt. {who ? `Gerade ${docs.length > 1 ? "werfen und messen" : "wirft und misst"}: ${who}.` : ""}
          {can && capture.others.length > 0 && !all && <> <button className="link" onClick={() => setAll(true)}>Selbst werfen</button></>}
        </span>
      </div>
    );
  }
  const send = () => void act(
    () => call<number>("packet_submit", { project: project.id, step: step.id }),
    (n) => project.viewer === "lead" ? `${plural(n, "Wurf ist", "Würfe sind")} eingetragen.` : `Paket mit ${plural(n, "Wurf", "Würfen")} abgegeben.`,
  ).then(() => setLast(null));
  const submit = project.viewer === "lead" ? "Würfe eintragen" : "Paket abgeben";
  const throwing = () => void act(() => call<Draft>("throw", { project: project.id, step: step.id, all })).then((d) => d && setLast(d.number));
  return (
    <section className="task">
      {capture.next !== null ? (
        <>
          <h2>Wurf {capture.next} von {capture.total}</h2>
          <div className="settings-line">{capture.setting.map((s) => <div key={s.name}><small>{s.name}</small><strong>{settingText(s)}</strong></div>)}</div>
        </>
      ) : capture.draft.length > 0 ? <h2>Alle deine Würfe sind gemessen</h2> : <h2>Abgegeben</h2>}
      {capture.draft.length > 0 && (
        <ul className="draft" aria-label="Gemessen, noch nicht abgegeben">
          {capture.draft.map((d) => <li key={d.number} className={d.number === last ? "fresh" : ""}><small>Wurf {d.number}</small>{num(d.mm / 10)} cm</li>)}
        </ul>
      )}
      {capture.waiting.length > 0 && <p className="muted">{capture.waiting.length === 1 ? `Wurf ${capture.waiting[0]} ist abgegeben und wartet` : `Die Würfe ${listing(capture.waiting)} sind abgegeben und warten`} auf die Projektleitung.</p>}
      {(capture.next !== null || capture.draft.length > 0) && (
        <div className="task-actions">
          {capture.next !== null && <button className="primary" disabled={busy} onClick={throwing}>Werfen und messen</button>}
          {capture.draft.length > 0 && <button className={capture.next === null ? "primary" : ""} disabled={busy} onClick={send}>{submit}</button>}
          {capture.next !== null && capture.draft.length > 0 && <span className="why">Noch {plural(capture.open.length, "Wurf", "Würfe")} für dich.</span>}
        </div>
      )}
      {!solo && capture.others.length > 0 && !all && (
        <p className="muted">
          {capture.others.length === 1 ? `Wurf ${capture.others[0]} übernimmt` : `Die Würfe ${listing(capture.others)} übernimmt`} die andere Dokumentation.{" "}
          <button className="link" onClick={() => setAll(true)}>Auch diese werfen</button>
        </p>
      )}
    </section>
  );
}

function Inbox({ project, step }: { project: Project; step: Step }) {
  const { busy, act } = useAct();
  const [returning, setReturning] = useState<string | null>(null);
  const leads = project.viewer === "lead";
  return (
    <Group title="Eingang" footer={leads ? "Übernommene Werte sehen alle in der Gruppe." : "Über diese Pakete entscheidet die Projektleitung."}>
      {step.inbox.map((p) => (
        <div key={p.id} className="packet">
          <div className="packet-head">
            <span><strong>{p.from}</strong> <span className="muted">{when(p.at)}</span></span>
            {leads && (
              <span className="task-actions">
                <button onClick={() => setReturning(p.id)}>Zurückgeben …</button>
                <button className="primary" disabled={busy || !!p.problem} onClick={() => void act(() => call("packet_accept", { project: project.id, packet: p.id }))}>Übernehmen</button>
              </span>
            )}
          </div>
          <ul className="draft">{p.values.map(([n, cm]) => <li key={n}><small>Wurf {n}</small>{num(cm)} cm</li>)}</ul>
          {p.problem && <span className="error-text">So geht es nicht: {p.problem}</span>}
        </div>
      ))}
      {returning && <Reason
        title="Paket zurückgeben" button="Zurückgeben" label="Was stimmt nicht?" hint="Die abgebende Person liest das und wirft noch einmal."
        onClose={() => setReturning(null)} work={(note) => call("packet_return", { project: project.id, packet: returning, note })}
      />}
    </Group>
  );
}

/** Dialog für alles, was einen Grund braucht. */
export function Reason({ title, button, label, hint, intro, onClose, work }: {
  title: string; button: string; label: string; hint: string; intro?: string; onClose: () => void; work: (reason: string) => Promise<unknown>;
}) {
  const [text, setText] = useState("");
  const { busy, act } = useAct();
  const go = () => text.trim() && void act(() => work(text).then(() => true)).then((ok) => ok && onClose());
  return (
    <Modal title={title} onClose={onClose} onEnter={go}
      footer={<><button onClick={onClose}>Abbrechen</button><button className="primary" disabled={!text.trim() || busy} onClick={go}>{button}</button></>}>
      {intro && <p>{intro}</p>}
      <label className="field">{label}<input value={text} maxLength={500} onChange={(e) => setText(e.target.value)} /><small>{hint}</small></label>
    </Modal>
  );
}

function Analysis({ project, step, ready }: { project: Project; step: Step; ready: boolean }) {
  const { busy, act } = useAct();
  const a = step.analysis!;
  const leads = project.viewer === "lead";
  const run = () => void act(() => call("analyse", { project: project.id, step: step.id }));
  const can = leads && !step.blocked && ready;
  const verb = step.id === "forecast" ? "Prognose berechnen" : step.id === "model" ? "Modell berechnen" : "Auswerten";
  if (a.status === "current" && a.result) {
    return (
      <section className="section">
        <h2>{step.id === "forecast" ? "Prognose" : "Auswertung"}<small className="push muted">{when(a.at)}</small></h2>
        {a.differs && <Banner kind="warning">Dein Laptop kommt auf andere Zahlen als die Projektleitung. Vermutlich habt ihr verschiedene Fassungen der App.</Banner>}
        <Result result={a.result} />
      </section>
    );
  }
  return (
    <>
      {a.status === "outdated" && <Banner kind="warning">Seit der letzten Auswertung haben sich Werte geändert. {leads ? "Werte neu aus." : "Die Projektleitung muss neu auswerten."}</Banner>}
      {can && (
        <section className="task">
          <h2>{verb}</h2>
          <p className="muted">{project.course ? "Danach sehen alle in der Gruppe das Ergebnis." : "Alle Werte sind da."}</p>
          <div className="task-actions">
            <button className="primary" disabled={busy || !!a.why_not} onClick={run}>{verb}</button>
            {a.why_not && <span className="why">{a.why_not}</span>}
          </div>
        </section>
      )}
      {!leads && !step.blocked && ready && a.status === "none" && <p className="state-line"><Icon name="target" />Alle Werte sind da. Die Auswertung startet die Projektleitung.</p>}
    </>
  );
}

function Rows({ project, step }: { project: Project; step: Step }) {
  const [editing, setEditing] = useState<{ number: number; cm: number } | null>(null);
  const edits = project.viewer === "lead" && !step.blocked;
  // Steht das Katapult bei allen Würfen gleich, genügt es, das einmal zu sagen.
  const text = (r: Step["rows"][number]) => r.setting.map((s) => `${s.name} ${settingText(s)}`).join(", ");
  const constant = step.rows.every((r) => text(r) === text(step.rows[0]));
  return (
    <section className="section">
      <h2>Messwerte <span className="count">{step.rows.length}</span>{constant && <small className="push muted">{text(step.rows[0])}</small>}</h2>
      <div className="group-body table-scroll">
        <table className="table">
          <thead><tr><th>Wurf</th>{!constant && step.rows[0].setting.map((s) => <th key={s.name}>{s.name}</th>)}<th className="num">Weite in cm</th>{project.course && <th>Gemessen von</th>}{edits && <th />}</tr></thead>
          <tbody>
            {step.rows.map((r) => (
              <tr key={r.number}>
                <td>{r.number}</td>
                {!constant && r.setting.map((s) => <td key={s.name}>{settingText(s)}</td>)}
                <td className="num">{num(r.cm)}</td>
                {project.course && <td>{r.from}</td>}
                {edits && <td className="actions"><button className="link" onClick={() => setEditing(r)}>Ändern</button></td>}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {editing && <Correct project={project} step={step} row={editing} onClose={() => setEditing(null)} />}
    </section>
  );
}

function Correct({ project, step, row, onClose }: { project: Project; step: Step; row: { number: number; cm: number }; onClose: () => void }) {
  const [text, setText] = useState(num(row.cm));
  const [strike, setStrike] = useState(false);
  const [reason, setReason] = useState("");
  const { busy, act } = useAct();
  const clean = text.trim().replace(",", ".");
  const value = /^\d+(\.\d)?$/.test(clean) ? Number(clean) : null;
  const wrong = !strike && (value === null || value <= 0 || value > 2000);
  const same = !strike && value === row.cm;
  const ready = !wrong && !same && !!reason.trim();
  const go = () => ready && void act(() => call("row_correct", { project: project.id, step: step.id, number: row.number, mm: strike ? null : Math.round(value! * 10), reason }).then(() => true)).then((ok) => ok && onClose());
  return (
    <Modal title={`Wurf ${row.number} ändern`} onClose={onClose} onEnter={go}
      footer={<><button onClick={onClose}>Abbrechen</button><button className="primary" disabled={!ready || busy} onClick={go}>{strike ? "Streichen" : "Ändern"}</button></>}>
      <label className="field">Weite in cm<input value={text} disabled={strike} inputMode="decimal" aria-invalid={wrong} onChange={(e) => setText(e.target.value)} />{wrong ? <small className="wrong">Eine Zahl bis 2000 mit höchstens einer Nachkommastelle, etwa {plain(312.5)}.</small> : <small>Bisher {num(row.cm)} cm.</small>}</label>
      <label className="check"><input type="checkbox" checked={strike} onChange={(e) => setStrike(e.target.checked)} /><span>Wurf streichen<small>Er wird danach noch einmal geworfen.</small></span></label>
      <label className="field">Grund<input value={reason} maxLength={500} onChange={(e) => setReason(e.target.value)} /><small>Änderung und Grund stehen für alle im Verlauf.</small></label>
    </Modal>
  );
}

function Foot({ project, step }: { project: Project; step: Step }) {
  const { go } = useShell();
  const { busy, act } = useAct();
  const [reopening, setReopening] = useState(false);
  const stage = project.stages.find((s) => s.stage === step.stage)!;
  const all = project.stages.flatMap((s) => s.steps);
  const next = all[all.findIndex((s) => s.id === step.id) + 1];
  const last = stage.steps[stage.steps.length - 1].id === step.id;
  const leads = project.viewer === "lead";
  const closable = last && step.done && (stage.status === "open" || stage.status === "recheck");
  const to = (part: string) => go({ page: "project", id: project.id, part });
  if (project.finished && last && !next) {
    return (
      <div className="page-foot">
        <span className="muted" style={{ marginRight: "auto" }}>Das Projekt ist abgeschlossen.</span>
        {leads && <button onClick={() => setReopening(true)}>{stage.title} wieder öffnen …</button>}
        <button onClick={() => go(project.course && project.viewer === "course_lead" ? { page: "course", id: project.course } : { page: "home" })}>Zur Übersicht</button>
        {reopening && <Reopen project={project} stage={stage} onClose={() => setReopening(false)} />}
      </div>
    );
  }
  return (
    <div className="page-foot">
      {leads && last && stage.status === "closed" && <button className="ghost" onClick={() => setReopening(true)}>{stage.title} wieder öffnen …</button>}
      {closable && leads && (
        <button className="primary" disabled={busy || stage.missing.length > 0} onClick={() => void act(() => call("stage_close", { project: project.id, stage: stage.stage }).then(() => true)).then((ok) => { if (ok && next) to(next.id); })}>
          {stage.title} abschließen
        </button>
      )}
      {closable && !leads && <span className="why">{stage.title} schließt die Projektleitung ab.</span>}
      {step.done && !closable && next && <button className={last || !leads ? "" : "primary"} onClick={() => to(next.id)}>Weiter: {next.title}</button>}
      {reopening && <Reopen project={project} stage={stage} onClose={() => setReopening(false)} />}
    </div>
  );
}

function Reopen({ project, stage, onClose }: { project: Project; stage: Project["stages"][number]; onClose: () => void }) {
  return (
    <Reason
      title={`${stage.title} wieder öffnen`} button="Wieder öffnen" label="Grund" hint="Er steht für alle im Verlauf."
      intro="Spätere Stufen werden dadurch „neu prüfen“: Sie müssen noch einmal abgeschlossen werden."
      onClose={onClose} work={(reason) => call("stage_reopen", { project: project.id, stage: stage.stage, reason })}
    />
  );
}
