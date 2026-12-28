// Das Fenster: Seitenleiste, Seite, Nachschlagen.

import { listen } from "@tauri-apps/api/event";
import { useEffect, useMemo, useRef, useState } from "react";
import { call, Project, Pulse, ROLE, Start, usePulse, useView } from "./api";
import { CoursePage } from "./Course";
import { Group } from "./Group";
import { Help } from "./Help";
import { Home } from "./Home";
import { explained as explains, Lookup } from "./Lookup";
import { Log } from "./Log";
import { Material } from "./Material";
import { Settings } from "./Settings";
import { read, write } from "./appearance";
import { Route, Shell, ShellContext, useShell } from "./shell";
import { StepPage } from "./StepPage";
import { Avatar, Banner, Companion, Icon } from "./ui";
import { Welcome } from "./Welcome";

const TICK = <svg viewBox="0 0 24 24"><path d="M4 12.5l5.2 5.2L20 6.5" /></svg>;

export function App() {
  const pulse = usePulse();
  const start = useView<Start>("start", {}, pulse.revision);
  const [route, setRoute] = useState<Route>({ page: "home" });
  const [toasts, setToasts] = useState<{ id: number; kind: "error" | "notice" | "warning"; text: string }[]>([]);
  const [lookup, setLookup] = useState(() => read("lookup") !== "closed");
  const project = useView<Project | null>(route.page === "project" ? "project" : "pulse", route.page === "project" ? { id: route.id } : {}, pulse.revision);
  const open = route.page === "project" ? project.data : null;

  const shell: Shell = useMemo(() => ({
    route,
    go: (next) => { setRoute(next); setToasts([]); document.querySelector(".content")?.scrollTo(0, 0); },
    revision: pulse.revision,
    pulse,
    touch: pulse.touch,
    // Es gibt immer nur die Antwort auf den letzten Schritt; der nächste räumt sie weg.
    say: (kind, text) => setToasts([{ id: Date.now(), kind, text }]),
    hush: () => setToasts((all) => (all.length ? [] : all)),
  }), [route, pulse]);

  const ready = start.data !== null || start.error !== "";
  useEffect(() => { if (ready) call("window_ready").catch(() => {}); }, [ready]);
  useEffect(() => {
    if (!("__TAURI_EVENT_PLUGIN_INTERNALS__" in window)) return;
    const stop = listen<string>("menu", ({ payload }) => {
      if (payload === "settings") setRoute({ page: "settings" });
      if (payload === "help") setRoute({ page: "help" });
      if (payload === "lookup") toggleLookup();
    });
    return () => { void stop.then((off) => off()); };
  }, []);

  // Beim Öffnen geht es dort weiter, wo die Gruppe steht. Danach bleibt die Seite stehen, auch wenn der Schritt erledigt ist.
  useEffect(() => {
    if (route.page !== "project" || route.part || !open || open.id !== route.id) return;
    const last = open.stages[open.stages.length - 1].steps;
    setRoute({ ...route, part: open.next ?? last[last.length - 1].id });
  }, [route, open]);

  function toggleLookup() {
    setLookup((now) => { write("lookup", now ? "closed" : "open"); return !now; });
  }

  if (start.error) return <div className="setup"><div className="setup-card"><h1>SetpointCatapult</h1><Banner kind="error">{start.error}</Banner></div></div>;
  if (!start.data) return null;
  if (!start.data.signed_in) return <ShellContext.Provider value={shell}><Welcome /></ShellContext.Provider>;

  const steps = open?.stages.flatMap((s) => s.steps) ?? [];
  const part = route.page === "project" ? route.part : "";
  const explained = route.page === "project" && open && explains(part, open.template) !== null;
  return (
    <ShellContext.Provider value={shell}>
      <div className="shell">
        <Sidebar start={start.data} project={open} part={part} pulse={pulse} />
        <div className="content">
          <div className="content-drag" data-tauri-drag-region />
          <div className="toast-layer">
            <div id="toasts">
              {toasts.map((t) => (
                <Banner key={t.id} kind={t.kind} onClose={() => setToasts((all) => all.filter((x) => x.id !== t.id))}>{t.text}</Banner>
              ))}
            </div>
          </div>
          <main>
            {route.page === "home" && <Home start={start.data} />}
            {route.page === "course" && <CoursePage key={route.id} id={route.id} />}
            {route.page === "settings" && <Settings start={start.data} />}
            {route.page === "help" && <Help />}
            {route.page === "project" && project.error && <Banner kind="error">{project.error}</Banner>}
            {route.page === "project" && open && part && (
              part === "group" ? <Group project={open} />
                : part === "log" ? <Log project={open} />
                : part === "material" ? <Material project={open} />
                  : <StepPage key={`${open.id}/${part}`} project={open} step={part} />
            )}
          </main>
        </div>
        {explained && (
          <Companion
            label="Nachschlagen"
            title={steps.find((s) => s.id === part)?.title ?? ""}
            done={steps.filter((s) => s.done).length}
            total={steps.length}
            open={lookup}
            onToggle={toggleLookup}
          >
            <Lookup step={part} template={open.template} />
          </Companion>
        )}
      </div>
    </ShellContext.Provider>
  );
}

function Sidebar({ start, project, part, pulse }: { start: Start; project: Project | null; part: string; pulse: Pulse }) {
  const { route, go } = useShell();
  return (
    <nav className="sidebar" aria-label="Bereiche">
      <div className="sidebar-top" data-tauri-drag-region />
      <div className="sidebar-nav">
        {project ? <ProjectNav project={project} part={part} /> : (
          <>
            <Item active={route.page === "home"} icon="list" onClick={() => go({ page: "home" })}>Übersicht</Item>
            {start.courses.length > 0 && <div className="nav-section">Kurse</div>}
            {start.courses.map((c) => (
              <Item key={c.id} active={route.page === "course" && route.id === c.id} icon="people" onClick={() => go({ page: "course", id: c.id })}>{c.title}</Item>
            ))}
            {start.projects.some((p) => p.viewer !== "course_lead") && <div className="nav-section">Deine Projekte</div>}
            {start.projects.filter((p) => p.viewer !== "course_lead" && !p.arriving).map((p) => (
              <Item key={p.id} active={false} icon="target" badge={p.inbox} onClick={() => go({ page: "project", id: p.id, part: "" })}>{same(start, p.title) ? `${p.title}, ${p.assignment_title}` : p.title}</Item>
            ))}
          </>
        )}
      </div>
      <div className="sidebar-bottom">
        <SyncLine pulse={pulse} />
        <button className={`me${route.page === "settings" ? " active" : ""}`} onClick={() => go({ page: "settings" })} title="Einstellungen">
          <Avatar name={start.name} />
          <span>
            <strong>{start.name}</strong>
            <small>{project ? ROLE[project.viewer] : "Einstellungen"}</small>
          </span>
          <Icon name="gear" />
        </button>
      </div>
    </nav>
  );
}

/** Dieselbe Gruppe kann mehrere Projekte haben; dann steht das Oberprojekt dabei. */
const same = (start: Start, title: string) => start.projects.filter((p) => p.title === title).length > 1;

function Item({ active, icon, badge = 0, onClick, children }: { active: boolean; icon: string; badge?: number; onClick: () => void; children: React.ReactNode }) {
  return (
    <button className={`nav-item${active ? " active" : ""}`} aria-current={active ? "page" : undefined} onClick={onClick} title={typeof children === "string" ? children : undefined}>
      <Icon name={icon} />
      <span className="nav-label">{children}</span>
      {badge > 0 && <span className="nav-badge" aria-label={`${badge} im Eingang`}>{badge}</span>}
    </button>
  );
}

function ProjectNav({ project, part }: { project: Project; part: string }) {
  const { go } = useShell();
  const to = (next: string) => go({ page: "project", id: project.id, part: next });
  const back = project.viewer === "course_lead" && project.course
    ? { label: "Zum Kurs", route: { page: "course", id: project.course } as Route }
    : { label: "Übersicht", route: { page: "home" } as Route };
  let number = 0;
  // Abgeschlossene Stufen klappen zusammen, damit auch im Versuch mit 20 Schritten der jetzige zu sehen ist.
  const [unfolded, setUnfolded] = useState<string[]>([]);
  const list = useRef<HTMLDivElement>(null);
  useEffect(() => { list.current?.querySelector('[aria-current="page"]')?.scrollIntoView({ block: "nearest" }); }, [part]);
  return (
    <>
      <button className="nav-item nav-back" onClick={() => go(back.route)}><Icon name="back" />{back.label}</button>
      <div className="nav-title">
        <strong>{project.title}</strong>
        <small>{project.assignment}</small>
      </div>
      <div ref={list}>
      {project.stages.map((stage) => {
        const folds = stage.status === "closed" && !project.finished && !stage.steps.some((s) => s.id === part);
        const open = !folds || unfolded.includes(stage.stage);
        return (
        <div key={stage.stage}>
          {folds ? (
            <button className="nav-section nav-fold" aria-expanded={open} onClick={() => setUnfolded(open ? unfolded.filter((s) => s !== stage.stage) : [...unfolded, stage.stage])}>
              <span>{stage.title}</span><span className="fold-state">{TICK}<Icon name="right" size={12} /></span>
            </button>
          ) : (
            <div className="nav-section">
              <span>{stage.title}</span>
              {stage.status === "closed" && <span>abgeschlossen</span>}
              {stage.status === "recheck" && <span>neu prüfen</span>}
              {stage.status === "locked" && <Icon name="lock" size={12} />}
            </div>
          )}
          {stage.steps.map((step) => {
            number += 1;
            if (!open) return null;
            const waiting = project.inbox[step.id] ?? 0;
            const state = step.done ? "done" : step.id === project.next ? "next" : step.blocked ? "blocked" : "";
            return (
              <button key={step.id} className={`nav-item nav-step ${state}${part === step.id ? " active" : ""}`} aria-current={part === step.id ? "page" : undefined} onClick={() => to(step.id)}>
                <span className="step-mark" aria-hidden="true">{step.done ? TICK : number}</span>
                <span className="nav-label">{step.title}</span>
                {step.done && <span className="sr-only">erledigt</span>}
                {waiting > 0 && project.viewer === "lead" && <span className="nav-badge" aria-label={`${waiting} im Eingang`}>{waiting}</span>}
              </button>
            );
          })}
        </div>
        );
      })}
      </div>
      <div className="nav-section">Projekt</div>
      {project.course && <Item active={part === "group"} icon="people" onClick={() => to("group")}>Gruppe</Item>}
      <Item active={part === "log"} icon="inbox" onClick={() => to("log")}>Verlauf</Item>
      <Item active={part === "material"} icon="file" onClick={() => to("material")}>Für den Bericht</Item>
    </>
  );
}

function SyncLine({ pulse }: { pulse: Pulse }) {
  const { sync, unsent } = pulse;
  const open = unsent > 0 ? `, ${unsent} noch nicht verschickt` : "";
  const [tone, text, more] =
    sync.state === "online" ? ["dot-ok", unsent > 0 ? "Wird abgeglichen" : "Abgeglichen", "Alles, was du siehst, ist auf dem Stand des Servers."]
      : sync.state === "offline" ? ["dot-wait", `Ohne Verbindung${open}`, "Du kannst weiterarbeiten. Sobald der Server erreichbar ist, geht alles von selbst hinaus."]
        : sync.state === "unknown" ? ["dot-wait", "Kurs nicht auf dem Server", "Die Kursleitung hat ihn gelöscht oder noch nicht angemeldet. Neues bleibt auf diesem Laptop."]
        : sync.state === "refused" ? ["dot-wait", `Abgleich abgelehnt${open}`, sync.text]
          : sync.state === "connecting" ? ["", "Verbindet …", ""]
            : ["", "Nur auf diesem Rechner", "Ohne Kurs verlässt nichts diesen Rechner."];
  return <div className="sync-line" role="status" title={more}><span className={`dot ${tone}`} />{text}</div>;
}
