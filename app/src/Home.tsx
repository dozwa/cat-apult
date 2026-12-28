// Übersicht: die eigenen Projekte und die Wege hinein.

import { useState } from "react";
import { call, ProjectLine, ROLE, Start, when } from "./api";
import { FLOW, NewCourse } from "./NewCourse";
import { useAct, useShell } from "./shell";
import { Banner, Icon, Modal, Pill } from "./ui";

export function Home({ start }: { start: Start }) {
  const { go } = useShell();
  const [open, setOpen] = useState<"join" | "solo" | "course" | null>(null);
  const own = start.projects.filter((p) => p.viewer !== "course_lead");
  const empty = own.length === 0 && start.courses.length === 0;
  return (
    <>
      <div className="home-head"><h1>Übersicht</h1></div>
      {own.length > 0 && (
        <section className="home-part">
          <h2>Deine Projekte</h2>
          <ProjectList projects={own} />
        </section>
      )}
      {start.courses.length > 0 && (
        <section className="home-part">
          <h2>Kurse</h2>
          <ul className="review-list">
            {start.courses.map((c) => (
              <li key={c.id}>
                <button onClick={() => go({ page: "course", id: c.id })}>
                  <span className="review-title">{c.title}</span>
                  <span className="muted">{c.mine ? "Du leitest den Kurs" : `Leitung: ${c.leader}`}</span>
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}
      <section className="home-part">
        <h2>{empty ? "Womit möchtest du anfangen?" : "Weitere Wege"}</h2>
        <dl className="ways">
          <div>
            <dt>Mit einem Code beitreten</dt>
            <dd>
              Den Kurscode gibt dir die Kursleitung, den Gruppencode deine Projektleitung.
              <span><button className={empty ? "primary" : ""} onClick={() => setOpen("join")}>Code eingeben</button></span>
            </dd>
          </div>
          <div>
            <dt>Allein üben</dt>
            <dd>
              Am simulierten oder am eigenen Katapult. Alles bleibt auf diesem Rechner.
              <span><button onClick={() => setOpen("solo")}>Übung beginnen</button></span>
            </dd>
          </div>
          <div>
            <dt>Einen Kurs leiten</dt>
            <dd>
              Für Lehrende. Du brauchst einen Server und sein Zugangswort.
              <span><button onClick={() => setOpen("course")}>Kurs anlegen</button></span>
            </dd>
          </div>
        </dl>
      </section>
      {open === "join" && <Join server={start.server} onClose={() => setOpen(null)} />}
      {open === "solo" && <Solo count={own.filter((p) => !p.course).length} onClose={() => setOpen(null)} />}
      {open === "course" && <NewCourse start={start} onClose={() => setOpen(null)} />}
    </>
  );
}

/** `within`: Die Liste steht schon unter ihrem Oberprojekt. */
export function ProjectList({ projects, within }: { projects: ProjectLine[]; within?: true }) {
  const { go } = useShell();
  return (
    <ul className="review-list">
      {projects.map((p) => (
        <li key={p.id}>
          <button disabled={p.arriving} onClick={() => go({ page: "project", id: p.id, part: "" })}>
            <span className="review-title">{p.title}{within === undefined && p.course && <small className="muted"> {p.assignment_title}</small>}</span>
            {p.inbox > 0 && <Pill tone="red">{p.inbox} im Eingang</Pill>}
            <span className="muted">
              {p.arriving ? "Wartet auf den Laptop der Projektleitung …"
                : p.next ? `${p.done} von ${p.of} Schritten, weiter: ${p.next}` : "Abgeschlossen"}
            </span>
            {!p.arriving && <Pill>{p.viewer === "course_lead" ? when(p.changed) : p.course ? ROLE[p.viewer] : "Allein"}</Pill>}
          </button>
        </li>
      ))}
    </ul>
  );
}

function Join({ server, onClose }: { server: string | null; onClose: () => void }) {
  const { go } = useShell();
  const [code, setCode] = useState("");
  const [address, setAddress] = useState(server ?? "");
  const [changing, setChanging] = useState(!server);
  const [error, setError] = useState("");
  const { busy, act } = useAct();
  const ready = code.replace(/[^0-9a-z]/gi, "").length >= 12 && !!address.trim();
  type Joined = { type: "course"; course: { id: string } } | { type: "group"; project: string; group_name: string };
  function enter() {
    if (!ready || busy) return;
    setError("");
    void act(
      () => call<Joined>("join", { code, server: changing ? address : null }).catch((e) => { setError(String(e)); return null; }),
      undefined,
    ).then((joined) => {
      if (!joined) return;
      onClose();
      if (joined.type === "course") go({ page: "course", id: joined.course.id });
      else go({ page: "home" });
    });
  }
  return (
    <Modal
      title="Mit einem Code beitreten"
      onClose={onClose}
      onEnter={enter}
      footer={<><button onClick={onClose}>Abbrechen</button><button className="primary" disabled={!ready || busy} onClick={enter}>{busy ? "Tritt bei …" : "Beitreten"}</button></>}
    >
      <label className="field">
        Code
        <input className="code-input" value={code} spellCheck={false} autoComplete="off" onChange={(e) => setCode(e.target.value)} placeholder="ABCD-EFGH-JKLM" />
        <small>12 Zeichen. Groß- und Kleinschreibung und Striche sind egal.</small>
      </label>
      {changing ? (
        <label className="field">
          Adresse des Servers
          <input value={address} spellCheck={false} onChange={(e) => setAddress(e.target.value)} placeholder="statapult.example.org" />
          <small>Sie steht neben dem Code. Die App merkt sie sich.</small>
        </label>
      ) : (
        <p className="muted">Server: {address.replace("https://", "")} <button className="link" onClick={() => setChanging(true)}>Ändern</button></p>
      )}
      {error && <Banner kind="error">{error}</Banner>}
    </Modal>
  );
}

function Solo({ count, onClose }: { count: number; onClose: () => void }) {
  const { go } = useShell();
  const [title, setTitle] = useState(count === 0 ? "Meine Übung" : `Meine Übung ${count + 1}`);
  const [flow, setFlow] = useState<string>("short");
  const { busy, act } = useAct();
  function begin() {
    if (!title.trim()) return;
    const { template, simulated } = FLOW.find((f) => f.id === flow)!;
    void act(() => call<string>("project_solo", { title, template, simulated })).then((id) => id && go({ page: "project", id, part: "" }));
  }
  return (
    <Modal
      title="Allein üben"
      onClose={onClose}
      onEnter={begin}
      footer={<><button onClick={onClose}>Abbrechen</button><button className="primary" disabled={!title.trim() || busy} onClick={begin}>Beginnen</button></>}
    >
      <fieldset className="choices">
        {FLOW.map((f) => <label key={f.id} className="check"><input type="radio" name="flow" checked={flow === f.id} onChange={() => setFlow(f.id)} /><span>{f.name}<small>{f.text}</small></span></label>)}
      </fieldset>
      <label className="field">Name der Übung<input value={title} maxLength={80} onChange={(e) => setTitle(e.target.value)} /></label>
      <p className="hint"><Icon name="lock" size={14} />Du übernimmst alle Rollen. Später lässt sich die Übung nicht mit einem Kurs verbinden.</p>
    </Modal>
  );
}
