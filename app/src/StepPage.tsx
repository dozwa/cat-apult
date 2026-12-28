// Ein Arbeitsschritt. Die Seite zeigt je nach Rolle genau eine Aufgabe; was gerade nicht geht, sagt der Kern.

import { useEffect, useRef, useState } from "react";
import { call, listing, num, parseNumber, plain, Project, ROLE, settingText, Step, StepRow, useView, when } from "./api";
import { CapturePart, weite } from "./Capture";
import { ByCombination, StepForm } from "./Forms";
import { HintDialog } from "./HintDialog";
import { JudgementPart } from "./JudgementPart";
import { Result } from "./Result";
import badge from "./assets/badge.png";
import { useAct, useShell } from "./shell";
import { Banner, Group, Icon, Modal, PageHeader, Pill } from "./ui";

/** Ein Satz je Schritt: was hier geschieht. Alles Weitere steht unter „Nachschlagen“. */
const INTRO: Record<string, string> = {
  measuring_rule: "Bevor der erste Ball fliegt, steht fest, wie gemessen wird.",
  factors: "Welche Einstellungen verstellt ihr, und zwischen welchen Stufen?",
  geometry: "Wie kurz und wie weit kann euer Katapult werfen?",
  target: "Wo soll der Ball landen, und wie genau?",
  start_setting: "Sucht von Hand eine Einstellung, die dem Ziel schon nahe kommt.",
  test_throws: "Fünf Würfe mit der Anfangseinstellung zeigen, ob das Katapult gleichmäßig wirft.",
  charter: "Haltet fest, was ihr verbessern wollt und was nicht dazugehört.",
  type1: "Wie genau lässt sich mit eurem Messmittel überhaupt messen?",
  gage_rr: "Kommen verschiedene Personen beim selben Wurf auf denselben Wert?",
  baseline: "So trifft das Katapult jetzt. Daran messt ihr am Ende die Verbesserung.",
  design: "Wie viele Würfe macht ihr, und mit welchen Kombinationen?",
  trials: "Alle Würfe nach Plan, in ausgeloster Reihenfolge. Zu sehen ist immer nur der nächste.",
  hand_effects: "Rechnet die drei Effekte selbst aus. Danach vergleicht ihr mit dem Modell.",
  model: "Die App rechnet aus, welcher Faktor wie stark wirkt.",
  setting: "Legt die Einstellung fest, mit der ihr das Ziel treffen wollt.",
  forecast: "Was erwartet ihr von dieser Einstellung? Die Prognose steht fest, bevor ihr werft.",
  confirmation: "Neue Würfe zeigen, ob die Prognose stimmt.",
  control_chart: "Lief das Katapult bei den Bestätigungswürfen gleichmäßig?",
  capability: "Passt die Streuung in den Zielbereich?",
  comparison: "Was hat sich gegenüber der Ausgangslage verbessert?",
  reflection: "Was nehmt ihr aus dem Versuch mit?",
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
  const ready = !step.capture || (step.capture.total > 0 && step.capture.entered === step.capture.total);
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
      {step.notices.map((n) => <p key={n} className="state-line"><Icon name="flag" />{n}</p>)}
      {step.id === "hand_effects" && step.by_combination.length > 0 && <ByCombination cells={step.by_combination} />}
      {step.has_form && (open || step.form) && <StepForm project={project} step={step} editable={leads && open} />}
      {open && step.capture && <CapturePart project={project} step={step} capture={step.capture} all={all} setAll={setAll} />}
      {step.inbox.length > 0 && <Inbox project={project} step={step} />}
      {step.analysis && <Analysis project={project} step={step} ready={ready} />}
      {step.judgement && <JudgementPart project={project} judgement={step.judgement} />}
      {step.rows.length > 0 && <Rows project={project} step={step} />}
      <Foot project={project} step={step} />
      {hinting && <HintDialog project={project} step={step.id} onClose={() => setHinting(false)} />}
    </>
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
          <ul className="draft">{p.values.map(([n, reading, cm]) => <li key={`${n}.${reading}`}><small>{step.capture?.grid ? `Nr. ${n}, ${step.capture.persons[reading] ?? ""}` : `Wurf ${n}`}</small>{weite(cm)}</li>)}</ul>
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
  const verb = step.id === "comparison" ? "Vergleichen" : step.id === "forecast" ? "Prognose berechnen" : step.id === "model" ? "Modell berechnen" : "Auswerten";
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
          <p className="muted">{a.why_not ?? (project.course ? "Danach sehen alle in der Gruppe das Ergebnis." : "Alle Werte sind da.")}</p>
          <div className="task-actions">
            <button className="primary" disabled={busy || !!a.why_not} onClick={run}>{verb}</button>
          </div>
        </section>
      )}
      {!leads && !step.blocked && ready && a.status === "none" && <p className="state-line"><Icon name="target" />Alle Werte sind da. Die Auswertung startet die Projektleitung.</p>}
    </>
  );
}

function Rows({ project, step }: { project: Project; step: Step }) {
  const [editing, setEditing] = useState<StepRow | null>(null);
  const edits = project.viewer === "lead" && !step.blocked;
  const grid = step.capture?.grid ?? false;
  // Steht das Katapult bei allen Würfen gleich, genügt es, das einmal zu sagen.
  const text = (r: StepRow) => r.setting.map((s) => `${s.name} ${settingText(s)}`).join(", ");
  const constant = step.rows.every((r) => text(r) === text(step.rows[0]));
  return (
    <section className="section">
      <h2>Messwerte <span className="count">{step.rows.length}</span>{constant && <small className="push muted">{text(step.rows[0])}</small>}</h2>
      <div className="group-body table-scroll">
        <table className="table">
          <thead><tr><th>{grid ? "Nr." : "Wurf"}</th>{grid && <th>Person</th>}{!constant && step.rows[0].setting.map((s) => <th key={s.name}>{s.name}</th>)}<th className="num">Weite in cm</th>{project.course && <th>Eingetragen von</th>}{edits && <th />}</tr></thead>
          <tbody>
            {step.rows.map((r) => (
              <tr key={`${r.number}.${r.reading}`}>
                <td>{r.number}</td>
                {grid && <td>{r.person}</td>}
                {!constant && r.setting.map((s) => <td key={s.name}>{settingText(s)}</td>)}
                <td className="num">{r.cm === null ? <Pill>Fehlwurf</Pill> : num(r.cm)}</td>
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

type To = "value" | "miss" | "strike";

function Correct({ project, step, row, onClose }: { project: Project; step: Step; row: StepRow; onClose: () => void }) {
  const [to, setTo] = useState<To>("value");
  const [text, setText] = useState(row.cm === null ? "" : num(row.cm));
  const [reason, setReason] = useState("");
  const { busy, act } = useAct();
  const value = parseNumber(text);
  const wrong = to === "value" && (value === null || value <= 0 || value > 2000);
  const same = (to === "value" && value === row.cm) || (to === "miss" && row.cm === null);
  const ready = !wrong && !same && !!reason.trim();
  const go = () => ready && void act(() => call("row_correct", {
    project: project.id, step: step.id, number: row.number, reading: row.reading, to: to === "value" ? { value: Math.round(value! * 10) } : to, reason,
  }).then(() => true)).then((ok) => ok && onClose());
  const grid = step.capture?.grid ?? false;
  const choices: [To, string, string][] = [
    ["value", "Anderer Wert", ""],
    ...(grid ? [] : [["miss", "War ein Fehlwurf", "Er zählt als geworfen, geht aber in keine Rechnung ein."] as [To, string, string]]),
    ["strike", "Streichen und wiederholen", "Der Wert verschwindet und wird neu erhoben."],
  ];
  return (
    <Modal title={`${grid ? "Nummer" : "Wurf"} ${row.number} ändern`} onClose={onClose} onEnter={go}
      footer={<><button onClick={onClose}>Abbrechen</button><button className="primary" disabled={!ready || busy} onClick={go}>{to === "strike" ? "Streichen" : "Ändern"}</button></>}>
      <fieldset className="choices">
        {choices.map(([key, name, hint]) => <label key={key} className="check"><input type="radio" name="to" checked={to === key} onChange={() => setTo(key)} /><span>{name}{hint && <small>{hint}</small>}</span></label>)}
      </fieldset>
      {to === "value" && <label className="field">Weite in cm<input value={text} inputMode="decimal" aria-invalid={wrong && text.trim() !== ""} onChange={(e) => setText(e.target.value)} />{wrong && text.trim() !== "" ? <small className="wrong">Eine Zahl bis 2000, etwa {plain(312.5)}.</small> : <small>Bisher: {weite(row.cm)}.</small>}</label>}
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
  // Beim Abschließen der letzten Stufe rückt das Abzeichen ins Bild; wer später zurückkommt, liest von oben.
  const award = useRef<HTMLElement>(null);
  const finished = useRef(project.finished);
  useEffect(() => {
    if (project.finished && !finished.current) award.current?.scrollIntoView({ block: "center" });
    finished.current = project.finished;
  }, [project.finished]);
  if (project.finished && last && !next) {
    return (
      <>
      {project.template === "full" && (
        <section className="award" ref={award}>
          <img src={badge} width={264} height={310} alt="Abzeichen Cat:apult, DMAIC" />
          <h2>Alle fünf Stufen geschafft</h2>
          <p className="muted">{project.title} hat den Versuch von der Messvorschrift bis zur Regelkarte durchgezogen.</p>
          <button className="primary" onClick={() => to("material")}>Material für den Bericht</button>
        </section>
      )}
      <div className="page-foot">
        <span className="muted" style={{ marginRight: "auto" }}>Das Projekt ist abgeschlossen.</span>
        {leads && <button onClick={() => setReopening(true)}>{stage.title} wieder öffnen …</button>}
        <button onClick={() => go(project.course && project.viewer === "course_lead" ? { page: "course", id: project.course } : { page: "home" })}>Zur Übersicht</button>
        {reopening && <Reopen project={project} stage={stage} onClose={() => setReopening(false)} />}
      </div>
      </>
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
