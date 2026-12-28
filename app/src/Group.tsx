// Die Gruppe: Rollen, Gruppencode und was die Kursleitung hier tun kann.

import { useState } from "react";
import { call, Person, Project, Role, ROLE, Scenario, SCENARIO } from "./api";
import { CodeBox } from "./Course";
import { useAct } from "./shell";
import { Avatar, Group as Box, Modal, PageHeader, Pill, Row } from "./ui";
import { HintDialog } from "./HintDialog";

/** Der zuletzt erzeugte Code je Projekt, solange die App läuft. */
const CODES = new Map<string, string>();
const TASK: Record<Role, string> = {
  lead: "sammelt die Daten, wertet aus, schließt Stufen ab",
  documentation: "wirft, misst und gibt Datenpakete ab",
  member: "liest mit und urteilt",
};

export function Group({ project }: { project: Project }) {
  const leads = project.viewer === "lead";
  const [code, setCode] = useState(CODES.get(project.id) ?? "");
  const [removing, setRemoving] = useState<Person | null>(null);
  const { busy, act } = useAct();
  const docs = project.people.filter((p) => p.role === "documentation").length;
  function invite() {
    void act(() => call<string>("invite", { project: project.id })).then((made) => {
      if (made) { CODES.set(project.id, made); setCode(made); }
    });
  }
  return (
    <>
      <PageHeader title="Gruppe" subtitle={<span>{project.title}</span>} />
      <Box title="Personen und Rollen" footer={leads ? "Dokumentation übernehmen höchstens zwei. Ohne sie wirfst und misst du selbst." : "Die Rollen verteilt die Projektleitung."}>
        {project.people.map((p) => (
          <Row key={p.id}>
            <span className="person">
              <Avatar name={p.name} />
              <span><span>{p.name}{p.me && " (du)"}</span><small>{TASK[p.role]}</small></span>
            </span>
            {leads && p.role !== "lead" ? (
              <span className="task-actions">
                <select
                  value={p.role}
                  disabled={busy}
                  aria-label={`Rolle von ${p.name}`}
                  style={{ width: "auto" }}
                  onChange={(e) => void act(() => call("role_set", { project: project.id, person: p.id, role: e.target.value }))}
                >
                  <option value="documentation" disabled={docs >= 2 && p.role !== "documentation"}>Dokumentation</option>
                  <option value="member">Mitglied</option>
                </select>
                <button className="ghost small" onClick={() => setRemoving(p)}>Entfernen</button>
              </span>
            ) : <Pill tone={p.role === "lead" ? "blue" : "gray"}>{ROLE[p.role]}</Pill>}
          </Row>
        ))}
      </Box>
      {leads && (
        <Box title="Die anderen dazuholen" footer="Ein Gruppencode gilt 24 Stunden. Zeig ihn nur deiner Gruppe: Wer ihn hat, gehört dazu und sieht alles.">
          {code ? <CodeBox code={code} note="Die anderen geben ihn unter „Code eingeben“ ein." /> : (
            <Row>
              <span className="muted">Mit dem Code treten die anderen auf ihrem Laptop bei.</span>
              <button className="primary" disabled={busy} onClick={invite}>{busy ? "Erzeugt …" : "Gruppencode erzeugen"}</button>
            </Row>
          )}
        </Box>
      )}
      {project.viewer === "course_lead" && <Course project={project} />}
      {removing && <Remove project={project} person={removing} onClose={() => setRemoving(null)} />}
    </>
  );
}

function Remove({ project, person, onClose }: { project: Project; person: Person; onClose: () => void }) {
  const { busy, act } = useAct();
  const go = () => void act(() => call("member_remove", { project: project.id, person: person.id }).then(() => true)).then((ok) => ok && onClose());
  return (
    <Modal title="Aus der Gruppe entfernen" onClose={onClose}
      footer={<><button onClick={onClose}>Abbrechen</button><button className="primary" disabled={busy} onClick={go}>Entfernen</button></>}>
      <p>{person.name} bekommt ab jetzt nichts Neues mehr. Abgegebene Messwerte bleiben im Projekt.</p>
    </Modal>
  );
}

function Course({ project }: { project: Project }) {
  const { options } = project;
  const [open, setOpen] = useState<"hint" | "transfer" | null>(null);
  const { busy, act } = useAct();
  const release = project.stages.find((s) => s.needs_release);
  if (!Object.values(options).some(Boolean)) return <p className="muted">In diesem Oberprojekt greifst du nicht ein.</p>;
  return (
    <Box title="Kursleitung">
      {options.release && (
        <Row>
          <span>{release ? `Stufe ${release.title} ist noch nicht freigegeben.` : "Alle Stufen sind freigegeben."}</span>
          {release && <button className="primary" disabled={busy} onClick={() => void act(() => call("stage_release", { project: project.id, stage: release.stage }), `${release.title} ist freigegeben.`)}>{release.title} freigeben</button>}
        </Row>
      )}
      {options.scenarios && (
        <Row>
          <label htmlFor="scenario">Übungsszenario<small>Gilt für alle Würfe ab jetzt. Die Gruppe erfährt es beim Aufdecken.</small></label>
          <select id="scenario" value={project.scenario ?? "normal"} disabled={busy} onChange={(e) => void act(() => call("scenario_assign", { project: project.id, scenario: e.target.value }), "Szenario zugeteilt.")}>
            {(Object.keys(SCENARIO) as Scenario[]).map((s) => <option key={s} value={s}>{SCENARIO[s]}</option>)}
          </select>
        </Row>
      )}
      {options.hints && <Row><span>Der Gruppe schreiben</span><button onClick={() => setOpen("hint")}>Hinweis senden …</button></Row>}
      {options.transfer && (
        <Row>
          <span>Die Projektleitung an eine andere Person geben</span>
          <button disabled={project.people.length < 2} onClick={() => setOpen("transfer")}>Übertragen …</button>
        </Row>
      )}
      {open === "hint" && <HintDialog project={project} step={null} onClose={() => setOpen(null)} />}
      {open === "transfer" && <Transfer project={project} onClose={() => setOpen(null)} />}
    </Box>
  );
}

function Transfer({ project, onClose }: { project: Project; onClose: () => void }) {
  const others = project.people.filter((p) => p.role !== "lead");
  const [to, setTo] = useState(others[0]?.id ?? "");
  const [reason, setReason] = useState("");
  const { busy, act } = useAct();
  const lead = project.people.find((p) => p.role === "lead");
  const ready = !!to && !!reason.trim();
  const go = () => ready && void act(() => call("lead_transfer", { project: project.id, to, reason }).then(() => true), "Die Projektleitung ist übertragen.").then((ok) => ok && onClose());
  return (
    <Modal title="Projektleitung übertragen" onClose={onClose} onEnter={go}
      footer={<><button onClick={onClose}>Abbrechen</button><button className="primary" disabled={!ready || busy} onClick={go}>Übertragen</button></>}>
      <p>Die neue Projektleitung beginnt mit dem Stand, den du gerade siehst. Was {lead?.name ?? "die bisherige Leitung"} danach noch einträgt, gilt nicht mehr.</p>
      <label className="field">
        Neue Projektleitung
        <select value={to} onChange={(e) => setTo(e.target.value)}>{others.map((p) => <option key={p.id} value={p.id}>{p.name}, bisher {ROLE[p.role]}</option>)}</select>
      </label>
      <label className="field">Grund<input value={reason} onChange={(e) => setReason(e.target.value)} placeholder="Laptop ausgefallen" /><small>Er steht im Verlauf, alle in der Gruppe sehen ihn.</small></label>
    </Modal>
  );
}
