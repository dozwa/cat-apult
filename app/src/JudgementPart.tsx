// Verdecktes Urteil: erst jede Person für sich, dann alle nebeneinander und die Einordnung der App.

import { useState } from "react";
import { call, Judgement, listing, num, Person, Project, signed } from "./api";
import { useAct } from "./shell";
import { Icon, Modal, Pill } from "./ui";

export function JudgementPart({ project, judgement: j }: { project: Project; judgement: Judgement }) {
  const { busy, act } = useAct();
  const [skipping, setSkipping] = useState(false);
  const leads = project.viewer === "lead";
  const reveal = () => void act(() => call("reveal", { project: project.id, judgement: j.id, skipped: [] }));
  if (j.revealed) return <Revealed judgement={j} />;
  if (j.asked) return <Ask project={project} judgement={j} />;
  return (
    <section className="task">
      <h2>{j.own ? "Dein Urteil liegt verdeckt bereit" : "Die Gruppe urteilt"}</h2>
      {j.own && <p>„{j.question.choices.find((c) => c.id === j.own![0])?.label ?? j.own[0]}“{j.own[1] && <span className="muted">: {j.own[1]}</span>}</p>}
      <p className="muted">
        {j.waiting.length === 0 ? "Alle haben geurteilt." : `${j.count} von ${j.of} haben geurteilt. Es ${j.waiting.length === 1 ? "fehlt" : "fehlen"} noch ${listing(j.waiting.map((p) => p.name))}.`}
        {!leads && j.waiting.length === 0 && " Aufdecken kann die Projektleitung."}
      </p>
      {leads && (
        <div className="task-actions">
          <button className="primary" disabled={busy || j.waiting.length > 0} onClick={reveal}>Aufdecken</button>
          {j.waiting.length > 0 && j.count > 0 && <button onClick={() => setSkipping(true)}>Trotzdem aufdecken …</button>}
          {j.waiting.length > 0 && <span className="why">Erst, wenn alle geurteilt haben.</span>}
        </div>
      )}
      {skipping && <SkipDialog project={project} judgement={j} onClose={() => setSkipping(false)} />}
    </section>
  );
}

function Ask({ project, judgement }: { project: Project; judgement: Judgement }) {
  const [choice, setChoice] = useState("");
  const [reason, setReason] = useState("");
  const { busy, act } = useAct();
  const solo = !project.course;
  return (
    <section className="task">
      <h2>Dein Urteil</h2>
      <fieldset className="choices">
        <legend>{judgement.question.text}</legend>
        {judgement.question.choices.map((c) => (
          <label key={c.id} className="choice"><input type="radio" name="choice" checked={choice === c.id} onChange={() => setChoice(c.id)} />{c.label}</label>
        ))}
      </fieldset>
      <label className="field">Begründung<textarea rows={3} maxLength={2000} value={reason} onChange={(e) => setReason(e.target.value)} /><small>Freiwillig, aber für den Bericht nützlich: Welche Zahl hat dich überzeugt?</small></label>
      <div className="task-actions">
        <button className="primary" disabled={!choice || busy} onClick={() => void act(() => call("judge", { project: project.id, judgement: judgement.id, choice, reason }))}>{solo ? "Urteil festhalten" : "Verdeckt abgeben"}</button>
        <span className="why">{choice ? "Ändern lässt es sich danach nicht mehr." : "Wähle zuerst eine Antwort."}</span>
      </div>
    </section>
  );
}

function SkipDialog({ project, judgement, onClose }: { project: Project; judgement: Judgement; onClose: () => void }) {
  const [reasons, setReasons] = useState<Record<string, string>>({});
  const { busy, act } = useAct();
  const ready = judgement.waiting.every((p) => reasons[p.id]?.trim());
  const go = () => ready && void act(() => call("reveal", {
    project: project.id, judgement: judgement.id, skipped: judgement.waiting.map((p) => ({ person: p.id, reason: reasons[p.id].trim() })),
  }).then(() => true)).then((ok) => ok && onClose());
  return (
    <Modal title="Ohne fehlende Urteile aufdecken" onClose={onClose} onEnter={go}
      footer={<><button onClick={onClose}>Abbrechen</button><button className="primary" disabled={!ready || busy} onClick={go}>Aufdecken</button></>}>
      <p>Wer jetzt übersprungen wird, kann nicht mehr urteilen.</p>
      {judgement.waiting.map((p: Person) => (
        <label key={p.id} className="field">Warum fehlt {p.name}?<input value={reasons[p.id] ?? ""} maxLength={200} onChange={(e) => setReasons({ ...reasons, [p.id]: e.target.value })} placeholder="nicht da" /></label>
      ))}
    </Modal>
  );
}

function Revealed({ judgement: j }: { judgement: Judgement }) {
  const v = j.verdict;
  return (
    <section className="section">
      <h2>Urteile<small className="push muted">{j.question.text}</small></h2>
      {v && <div className="verdict"><strong>{v.label}</strong><p>{v.text}</p></div>}
      <ul className="opinions">
        {j.opinions.map((o) => (
          <li key={o.name + String(o.me)}>
            <strong>{o.name}{o.me && " (du)"}</strong>
            {o.skipped !== null ? <span className="muted">Übersprungen: {o.skipped}</span>
              : o.choice === null ? <span className="muted">Wird noch übermittelt …</span>
                : <span>{o.label ?? o.choice} {v && o.choice === v.choice && <Pill tone="green">wie die App</Pill>}</span>}
            {o.reason && <p>{o.reason}</p>}
          </li>
        ))}
      </ul>
      {v?.truth && (
        <>
          <h2 style={{ marginTop: 22 }}>Was wirklich im Katapult steckt</h2>
          <p className="state-line"><Icon name="eye" /><span>{v.truth.scenario}</span></p>
          <div className="group-body table-scroll">
            <table className="table">
              <thead><tr><th>Effekt</th><th className="num">Wahr in cm</th><th className="num">Euer Modell in cm</th><th className="num">Unterschied</th></tr></thead>
              <tbody>{v.truth.effects.map(([name, real, found]) => <tr key={name}><td>{name}</td><td className="num">{signed(real)}</td><td className="num">{signed(found)}</td><td className="num">{num(Math.abs(found - real))}</td></tr>)}</tbody>
            </table>
          </div>
        </>
      )}
    </section>
  );
}
