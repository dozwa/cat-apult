// Material für den Bericht: Grafiken, Tabellen und Zusammenfassung als ZIP. Den Text schreibt die Gruppe selbst.

import { flushSync } from "react-dom";
import { createRoot } from "react-dom/client";
import { call, plural, Project, Step } from "./api";
import { Result } from "./Result";
import { pickSave, useAct } from "./shell";
import { Banner, PageHeader } from "./ui";

interface Image { name: string; svg: string; png: string }

const NS = "http://www.w3.org/2000/svg";
const PROPS = ["fill", "stroke", "stroke-width", "stroke-dasharray", "stroke-linecap", "opacity", "font-size", "font-weight", "text-anchor"];
const FONT = "Arial, Helvetica, sans-serif";
/** Rand, Zeilenhöhe von Titel und Legende, Auflösung des PNG. */
const EDGE = 16, TITLE = 26, LEGEND = 24, SCALE = 2;

function make(tag: string, attributes: Record<string, string | number>, text?: string): SVGElement {
  const el = document.createElementNS(NS, tag);
  for (const [k, v] of Object.entries(attributes)) el.setAttribute(k, String(v));
  if (text !== undefined) el.textContent = text;
  return el;
}

/** Ein Diagramm als eigenständiges Bild: Farben und Schrift stehen darin, Titel und Legende kommen mit hinein. */
function standalone(chart: HTMLElement, title: string): { svg: string; width: number; height: number } {
  const source = chart.querySelector("svg")!;
  const [, , w, h] = source.getAttribute("viewBox")!.split(" ").map(Number);
  const legend = [...chart.querySelectorAll<HTMLElement>(".legend > span")];
  const head = EDGE + TITLE + (legend.length ? LEGEND : 0);
  const width = w + 2 * EDGE, height = head + h + EDGE;
  const copy = source.cloneNode(true) as SVGSVGElement;
  const from = [...source.querySelectorAll("*")], to = [...copy.querySelectorAll("*")];
  from.forEach((el, i) => {
    const style = getComputedStyle(el);
    for (const p of PROPS) (to[i] as SVGElement).setAttribute(p, style.getPropertyValue(p));
    to[i].removeAttribute("style");
    if (el.tagName === "text") to[i].setAttribute("font-family", FONT);
  });
  copy.querySelectorAll(".hit").forEach((el) => el.remove());
  const out = make("svg", { xmlns: NS, width, height, viewBox: `0 0 ${width} ${height}` });
  out.append(make("rect", { width, height, fill: "#ffffff" }), make("text", { x: EDGE, y: EDGE + 12, "font-family": FONT, "font-size": 15, "font-weight": 700, fill: "#1b2a32" }, title));
  let x = EDGE;
  for (const entry of legend) {
    const key = entry.querySelector("i")!, style = getComputedStyle(key), y = EDGE + TITLE + 6;
    const kw = key.offsetWidth, kh = key.offsetHeight;
    out.append(make("rect", { x, y: y - kh / 2, width: kw, height: kh, rx: style.borderTopLeftRadius === "50%" ? kh / 2 : 3, fill: style.backgroundColor, opacity: style.opacity }));
    out.append(make("text", { x: x + kw + 6, y: y + 4, "font-family": FONT, "font-size": 12, fill: "#51616a" }, entry.textContent ?? ""));
    x += entry.offsetWidth + 24;
  }
  const body = make("g", { transform: `translate(${EDGE} ${head})` });
  body.append(...copy.childNodes);
  out.append(body);
  return { svg: new XMLSerializer().serializeToString(out), width, height };
}

/** Base64 des PNG. */
async function rasterize({ svg, width, height }: { svg: string; width: number; height: number }): Promise<string> {
  const picture = new window.Image();
  picture.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
  await picture.decode();
  const canvas = document.createElement("canvas");
  canvas.width = width * SCALE;
  canvas.height = height * SCALE;
  canvas.getContext("2d")!.drawImage(picture, 0, 0, canvas.width, canvas.height);
  return canvas.toDataURL("image/png").split(",")[1];
}

/** Zeichnet alle Diagramme eines Projekts neben dem Fenster, immer hell, und macht Bilder daraus. */
async function draw(project: Project): Promise<Image[]> {
  const sheet = document.createElement("div");
  sheet.className = "paper";
  sheet.setAttribute("aria-hidden", "true");
  document.body.append(sheet);
  const root = createRoot(sheet);
  const images: Image[] = [];
  try {
    for (const [i, { id }] of project.stages.flatMap((s) => s.steps).entries()) {
      const step = await call<Step>("step", { project: project.id, step: id, all: false });
      if (step.analysis?.status !== "current" || !step.analysis.result) continue;
      flushSync(() => root.render(<div key={id}><Result result={step.analysis!.result!} /></div>));
      // Die Diagramme messen erst ihre Breite und zeichnen dann noch einmal.
      await new Promise((done) => setTimeout(done, 60));
      const charts = [...sheet.querySelectorAll<HTMLElement>(".chart")];
      for (const [k, chart] of charts.entries()) {
        const before = chart.previousElementSibling;
        const heading = before?.classList.contains("chart-title") ? `: ${before.textContent}` : "";
        const picture = standalone(chart, `${step.title}${heading}${project.simulated ? " (simulierte Daten)" : ""}`);
        const name = `${String(i + 1).padStart(2, "0")}_${id}${charts.length > 1 ? `_${k + 1}` : ""}`;
        images.push({ name, svg: picture.svg, png: await rasterize(picture) });
      }
    }
    return images;
  } finally {
    root.unmount();
    sheet.remove();
  }
}

export function Material({ project }: { project: Project }) {
  const { busy, act } = useAct();
  const open = project.stages.flatMap((s) => s.steps).filter((s) => !s.done);
  const file = `SetpointCatapult ${project.title}`.replace(/[^\p{L}\p{N} _-]/gu, "").trim().replace(/\s+/g, "-");
  async function save() {
    const path = await pickSave(`${file}.zip`);
    if (path) await act(async () => call("material_export", { project: project.id, path, images: await draw(project) }), "Material gespeichert.");
  }
  return (
    <>
      <PageHeader title="Für den Bericht" subtitle={<span>{project.title}</span>} />
      {open.length > 0 && <Banner kind="warning">{plural(open.length, "Schritt ist", "Schritte sind")} noch offen, zuerst „{open[0].title}“. Das Material enthält, was bisher da ist.</Banner>}
      <dl className="facts">
          <dt>grafiken</dt><dd>Alle Diagramme, jeweils als PNG für Word und als SVG</dd>
          <dt>daten</dt><dd>Messwerte, Versuchsplan, Effekte, Koeffizienten, Urteile und Verlauf als CSV für Excel</dd>
          <dt>zusammenfassung.txt</dt><dd>Angaben und Ergebnisse aller Schritte</dd>
      </dl>
      <p className="muted" style={{ margin: "18px 0" }}>Den Text schreibt ihr selbst: was ein Bild zeigt und was daraus folgt. In den Dateien stehen eure Namen.</p>
      <div className="task-actions"><button className="primary" disabled={busy} onClick={() => void save()}>{busy ? "Wird gespeichert …" : "Als ZIP speichern …"}</button></div>
    </>
  );
}
