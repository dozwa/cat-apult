// Ein Kurs: für die Kursleitung alle Gruppen, für Studierende die Oberprojekte und das eigene Projekt.

import { useState } from "react";
import { Assignment, call, CoursePage as Page, OPTION, Options, plural, ProjectLine, useView, when } from "./api";
import { ProjectList } from "./Home";
import { AssignmentFields, Draft, endOf, flowOf, inMonths, NEW } from "./NewCourse";
import { useAct, useShell } from "./shell";
import { Banner, Confirmed, Empty, Group, Modal, PageHeader, Pill } from "./ui";

export function CoursePage({ id }: { id: string }) {
  const { revision } = useShell();
  const { data, error } = useView<Page>("course", { id }, revision);
  if (error) return <Banner kind="error">{error}</Banner>;
  if (!data) return null;
  return data.course.mine ? <Leading page={data} /> : <Taking page={data} />;
}

export function CodeBox({ code, note }: { code: string; note: React.ReactNode }) {
  const [copied, setCopied] = useState(false);
  return (
    <div className="code-box">
      <span><span className="code">{code}</span><small>{note}</small></span>
      {copied ? <Confirmed onGone={() => setCopied(false)}>Kopiert</Confirmed>
        : <button onClick={() => void navigator.clipboard.writeText(code).then(() => setCopied(true), () => {})}>Kopieren</button>}
    </div>
  );
}

function Leading({ page }: { page: Page }) {
  const { course, code, server, published, projects } = page;
  const [open, setOpen] = useState<"publish" | "add" | "delete" | null>(null);
  // Dieselbe Gruppe hat je Oberprojekt ein eigenes Projekt und zählt trotzdem einmal.
  const groups = Math.max(0, ...course.assignments.map((a) => projects.filter((p) => p.assignment === a.id).length));
  return (
    <>
      <PageHeader title={course.title} subtitle={<span>Du leitest diesen Kurs. {plural(groups, "Gruppe", "Gruppen")}</span>}>
        <button onClick={() => setOpen("add")}>Oberprojekt hinzufügen</button>
      </PageHeader>
      {!published && (
        <Banner kind="warning">
          Der Server kennt den Kurs nicht. Niemand kann beitreten, und die Gruppen tauschen nichts aus.{" "}
          <button className="link" onClick={() => setOpen("publish")}>Jetzt anmelden</button>
        </Banner>
      )}
      {code && published && (
        <Group title="Kurscode" footer="Den Code braucht je Gruppe nur eine Person: die Projektleitung. Sie holt die anderen mit einem Gruppencode dazu.">
          <CodeBox code={code} note={<>Server: {server?.replace("https://", "") ?? "noch keiner"}</>} />
        </Group>
      )}
      {course.assignments.map((a) => <Overview key={a.id} assignment={a} projects={projects.filter((p) => p.assignment === a.id)} />)}
      <div className="page-foot"><button className="danger" onClick={() => setOpen("delete")} disabled={!published}>Kurs vom Server löschen …</button></div>
      {open === "publish" && <Publish id={course.id} onClose={() => setOpen(null)} />}
      {open === "add" && <Add id={course.id} onClose={() => setOpen(null)} />}
      {open === "delete" && <Remove page={page} onClose={() => setOpen(null)} />}
    </>
  );
}

function Overview({ assignment, projects }: { assignment: Assignment; projects: ProjectLine[] }) {
  const { go } = useShell();
  const on = (Object.keys(OPTION) as (keyof Options)[]).filter((k) => assignment.options[k]).map((k) => OPTION[k].title);
  return (
    <Group title={assignment.title} footer={`${flowOf(assignment).name}. ${on.length ? `Eingeschaltet: ${on.join(", ")}.` : "Du siehst alle Gruppen, greifst hier aber nicht ein."}`}>
      {projects.length === 0 ? <Empty icon="people" title="Noch keine Gruppe">Sobald eine Projektleitung ihre Gruppe anlegt, steht sie hier.</Empty> : (
        <div className="table-scroll">
          <table className="table">
            <thead><tr><th>Gruppe</th><th>Personen</th><th>Fortschritt</th><th>Gerade dran</th><th>Zuletzt</th><th /></tr></thead>
            <tbody>
              {projects.map((p) => (
                <tr key={p.id}>
                  <td><strong>{p.title}</strong></td>
                  <td className="num" style={{ textAlign: "left" }} title={p.people.map((x) => x.name).join(", ")}>{p.people.length}</td>
                  <td className="num" style={{ textAlign: "left" }}>{p.done} von {p.of}</td>
                  <td>{p.next ?? <Pill tone="green">abgeschlossen</Pill>}</td>
                  <td className="muted">{when(p.changed)}</td>
                  <td className="actions"><button className="small" onClick={() => go({ page: "project", id: p.id, part: "" })}>Ansehen</button></td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </Group>
  );
}

function Publish({ id, onClose }: { id: string; onClose: () => void }) {
  const { say } = useShell();
  const [token, setToken] = useState("");
  const [ends, setEnds] = useState(inMonths(4));
  const [error, setError] = useState("");
  const { busy, act } = useAct();
  function go() {
    if (!token.trim() || busy) return;
    setError("");
    void act(() => call("course_publish", { id, token, ends: endOf(ends) }).then(() => true, (e) => { setError(String(e)); return false; })).then((ok) => { if (ok) { onClose(); say("notice", "Der Kurs ist auf dem Server."); } });
  }
  return (
    <Modal title="Kurs beim Server anmelden" onClose={onClose} onEnter={go}
      footer={<><button onClick={onClose}>Abbrechen</button><button className="primary" disabled={!token.trim() || busy} onClick={go}>Anmelden</button></>}>
      <label className="field">Zugangswort des Servers<input type="password" autoComplete="off" value={token} onChange={(e) => setToken(e.target.value)} /></label>
      <label className="field">Letzter Kurstag<input type="date" value={ends} min={inMonths(0)} onChange={(e) => setEnds(e.target.value)} /></label>
      {error && <Banner kind="error">{error}</Banner>}
    </Modal>
  );
}

function Add({ id, onClose }: { id: string; onClose: () => void }) {
  const [draft, setDraft] = useState<Draft>(NEW);
  const { busy, act } = useAct();
  const go = () => draft.title.trim() && void act(() => call("assignment_add", { course: id, assignment: draft }).then(() => true), "Oberprojekt hinzugefügt.").then((ok) => ok && onClose());
  return (
    <Modal title="Oberprojekt hinzufügen" onClose={onClose} onEnter={go}
      footer={<><button onClick={onClose}>Abbrechen</button><button className="primary" disabled={!draft.title.trim() || busy} onClick={go}>Hinzufügen</button></>}>
      <AssignmentFields value={draft} onChange={setDraft} />
    </Modal>
  );
}

function Remove({ page, onClose }: { page: Page; onClose: () => void }) {
  const [typed, setTyped] = useState("");
  const { busy, act } = useAct();
  const sure = typed.trim() === page.course.title;
  const go = () => sure && void act(() => call("course_delete", { id: page.course.id }).then(() => true), "Der Kurs ist vom Server gelöscht.").then((ok) => ok && onClose());
  return (
    <Modal title="Kurs vom Server löschen" onClose={onClose}
      footer={<><button onClick={onClose}>Abbrechen</button><button className="primary" disabled={!sure || busy} onClick={go}>Endgültig löschen</button></>}>
      <p>Danach tauschen die Gruppen nichts mehr aus, und niemand kann mehr beitreten. Das lässt sich nicht zurücknehmen. Was schon auf den Laptops liegt, bleibt dort.</p>
      <label className="field">Zur Sicherheit: Name des Kurses<input value={typed} onChange={(e) => setTyped(e.target.value)} placeholder={page.course.title} /></label>
    </Modal>
  );
}

function Taking({ page }: { page: Page }) {
  const { course, projects } = page;
  const [founding, setFounding] = useState<Assignment | null>(null);
  const { act, busy } = useAct();
  const { go } = useShell();
  return (
    <>
      <PageHeader title={course.title} subtitle={<span>Leitung: {course.leader}</span>} />
      {!page.published && <Banner kind="warning">Der Server kennt den Kurs nicht mehr. Was auf deinem Laptop liegt, bleibt hier, aber ihr tauscht nichts mehr aus.</Banner>}
      {course.assignments.map((a) => {
        const own = projects.filter((p) => p.assignment === a.id);
        // Eine Gruppe, die schon zusammenarbeitet, macht gemeinsam weiter.
        const before = projects.find((p) => p.assignment !== a.id);
        return (
          <section key={a.id} className="section">
            <h2>{a.title}</h2>
            {own.length > 0 ? <ProjectList projects={own} within /> : (
              <div className="task">
                {before ? (
                  <>
                    <p>Eure Gruppe „{before.title}“ kann hier zusammen weitermachen. Das Projekt beginnt die Person, die die Gruppe gegründet hat.</p>
                    <div className="task-actions">
                      <button className="primary" disabled={busy} onClick={() => void act(() => call<string>("project_continue", { project: before.id, assignment: a.id })).then((id) => id && go({ page: "project", id, part: "" }))}>Als Gruppe weitermachen</button>
                      {course.can_found && <button onClick={() => setFounding(a)}>Neue Gruppe gründen</button>}
                    </div>
                  </>
                ) : course.can_found ? (
                  <>
                    <p>Du gründest die Gruppe und leitest das Projekt. Die anderen holst du danach mit einem Gruppencode dazu.</p>
                    <div className="task-actions"><button className="primary" onClick={() => setFounding(a)}>Gruppe gründen</button></div>
                  </>
                ) : <p>Euer Projekt beginnt die Person, die die Gruppe gegründet hat. Es erscheint dann hier.</p>}
              </div>
            )}
          </section>
        );
      })}
      {founding && <Found course={course.id} assignment={founding} onClose={() => setFounding(null)} />}
    </>
  );
}

function Found({ course, assignment, onClose }: { course: string; assignment: Assignment; onClose: () => void }) {
  const { go } = useShell();
  const [name, setName] = useState("");
  const { busy, act } = useAct();
  const found = () => name.trim() && void act(() => call<string>("project_found", { course, assignment: assignment.id, name })).then((id) => id && go({ page: "project", id, part: "group" }));
  return (
    <Modal title="Gruppe gründen" onClose={onClose} onEnter={found}
      footer={<><button onClick={onClose}>Abbrechen</button><button className="primary" disabled={!name.trim() || busy} onClick={found}>Gründen</button></>}>
      <label className="field">Name der Gruppe<input value={name} maxLength={80} onChange={(e) => setName(e.target.value)} placeholder="Gruppe Blau" /></label>
      <p className="muted">Als Projektleitung sammelst du die Daten, wertest aus und schließt die Stufen ab. Übertragen kann das nur die Kursleitung.</p>
    </Modal>
  );
}
