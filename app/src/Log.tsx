// Verlauf: was auffallen soll, Hinweise der Kursleitung und was nicht gilt.

import { Project, when } from "./api";
import { Banner, Empty, Group, PageHeader } from "./ui";

export function Log({ project }: { project: Project }) {
  const steps = project.stages.flatMap((s) => s.steps);
  const lines = [
    ...project.remarks,
    ...project.hints.map((h) => ({ at: h.at, text: `Hinweis der Kursleitung${h.step ? ` zu „${steps.find((s) => s.id === h.step)?.title ?? h.step}“` : ""}: ${h.text}` })),
  ].sort((a, b) => b.at.localeCompare(a.at));
  return (
    <>
      <PageHeader title="Verlauf" subtitle={<span>{project.title}</span>} />
      {project.waiting && <Banner kind="warning">Es fehlen noch Einträge von einem anderen Laptop. Die App hat danach gefragt und ergänzt sie von selbst.</Banner>}
      {project.discarded > 0 && <Banner kind="warning">{project.discarded === 1 ? "Ein Eintrag gilt" : `${project.discarded} Einträge gelten`} nicht, etwa weil die Projektleitung vorher übertragen wurde.</Banner>}
      <Group>
        {lines.length === 0 ? <Empty icon="inbox" title="Noch nichts Besonderes">Hier stehen Korrekturen, wieder geöffnete Stufen und Hinweise.</Empty> : (
          <ul className="log">{lines.map((l, i) => <li key={i}><time dateTime={l.at}>{when(l.at)}</time><span>{l.text}</span></li>)}</ul>
        )}
      </Group>
    </>
  );
}
