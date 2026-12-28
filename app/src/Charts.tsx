// Diagramme als SVG. Jede Zahl darin steht auch in einer Tabelle oder Kennzahl daneben.

import { useLayoutEffect, useRef, useState } from "react";
import { Cell, ControlChart, EffectLine, Measured, num, plain, Prediction, Residual, signed, Target } from "./api";

function useWidth(): [React.RefObject<HTMLDivElement>, number] {
  const box = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(640);
  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    // `offsetWidth` rechnet die Schriftgröße (`zoom`) heraus, `getBoundingClientRect` nicht.
    const measure = () => setWidth(Math.max(280, el.offsetWidth));
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(el);
    return () => watch.disconnect();
  }, []);
  return [box, width];
}

type Tip = { x: number; y: number; text: string } | null;
const Tooltip = ({ tip }: { tip: Tip }) => (tip ? <div className="tip" style={{ left: tip.x, top: tip.y }}>{tip.text}</div> : null);

/** Runde Teilstriche, höchstens `most`. */
function ticks(low: number, high: number, most: number): number[] {
  const step = [1, 2, 5, 10, 20, 25, 50, 100, 200].find((s) => (high - low) / s <= most) ?? 500;
  const out = [];
  for (let v = Math.ceil(low / step) * step; v <= high; v += step) out.push(v);
  return out;
}

const ANCHOR = { [-1]: "start", 0: "middle", 1: "end" } as const;

/** Würfe auf der Weitenachse, mit Zielbereich und auf Wunsch den Bereichen der Prognose. */
export function Strip({ values, mean, target, prediction, meanRange, also = [] }: {
  values: Measured[]; mean?: number; target: Target; prediction?: Prediction; meanRange?: [number, number];
  /** Werte, die mit auf die Achse passen müssen, damit sich zwei Bilder vergleichen lassen. */
  also?: Measured[];
}) {
  const [box, width] = useWidth();
  const [tip, setTip] = useState<Tip>(null);
  const lo = target.cm - target.tolerance, hi = target.cm + target.tolerance;
  const all = [...values, ...also].map((v) => v.cm).concat([lo, hi, ...(prediction ? [prediction.pi_low, prediction.pi_high] : [])]);
  const min = Math.min(...all) - 6, max = Math.max(...all) + 6;
  const x = (v: number) => 12 + ((v - min) / (max - min)) * (width - 24);
  // Fast gleiche Würfe weichen nach oben und unten aus, sonst sähe man weniger Punkte als Würfe.
  const placed: { x: number; lane: number }[] = [];
  const lane = (v: number) => {
    const at = [0, -12, 12, -6, 6].find((l) => placed.every((p) => p.lane !== l || Math.abs(p.x - x(v)) >= 11)) ?? 0;
    placed.push({ x: x(v), lane: at });
    return at;
  };
  const marks = values.map((v) => ({ ...v, y: 26 + 14 + lane(v.cm) }));
  // Liegen Ziel und Mittel nah beieinander, weichen die Beschriftungen nach außen aus.
  const side = mean === undefined || Math.abs(x(mean) - x(target.cm)) > 86 ? 0 : mean >= target.cm ? 1 : -1;
  const top = 26;
  const dots = values.length > 0 ? 34 : 0;
  const ranges = [
    ...(prediction ? [{ low: prediction.pi_low, high: prediction.pi_high, text: "Einzelne Würfe" }] : []),
    ...(meanRange ? [{ low: meanRange[0], high: meanRange[1], text: `Mittelwert aus ${values.length} Würfen` }] : []),
    ...(prediction && !meanRange ? [{ low: prediction.ci_low, high: prediction.ci_high, text: "Wahrer Mittelwert" }] : []),
  ];
  const axis = top + dots + ranges.length * 30 + 8;
  const label = `Würfe: ${values.map((v) => num(v.cm)).join(", ") || "keine"} cm. Zielbereich ${plain(lo)} bis ${plain(hi)} cm.`;
  return (
    <div className="chart" ref={box}>
      <div className="legend">
        {values.length > 0 && <span><i className="key k1" />Wurf</span>}
        {ranges.length > 0 && <span><i className="key bar k2" />95-%-Bereich laut Modell</span>}
        <span><i className="key zone" />Zielbereich {plain(target.cm)} ± {plain(target.tolerance)} cm</span>
      </div>
      <svg height={axis + 24} viewBox={`0 0 ${width} ${axis + 24}`} role="img" aria-label={label}>
        <rect className="tolerance" x={x(lo)} width={x(hi) - x(lo)} y={top - 4} height={axis - top + 4} />
        <line className="ref" x1={x(target.cm)} x2={x(target.cm)} y1={top - 4} y2={axis} />
        <text className="strong" x={x(target.cm) - side * 4} y={14} textAnchor={ANCHOR[side]}>Ziel {plain(target.cm)}</text>
        {mean !== undefined && (
          <>
            <line x1={x(mean)} x2={x(mean)} y1={top} y2={top + 28} stroke="var(--ink)" strokeWidth={2} />
            <text className="strong" x={side === 0 ? x(mean) : side > 0 ? Math.max(x(mean), x(target.cm) + 6) : Math.min(x(mean), x(target.cm) - 6)} y={14} textAnchor={ANCHOR[-side as -1 | 0 | 1]}>Mittel {num(mean)}</text>
          </>
        )}
        {marks.map((v) => (
          <g key={v.number} onMouseEnter={() => setTip({ x: x(v.cm), y: top + 34, text: `Wurf ${v.number}: ${num(v.cm)} cm` })} onMouseLeave={() => setTip(null)}>
            <circle className="s1 ring" cx={x(v.cm)} cy={v.y} r={6} />
            <circle className="hit" cx={x(v.cm)} cy={v.y} r={13} />
          </g>
        ))}
        {ranges.map((r, i) => {
          const y = top + dots + i * 30 + 20;
          return (
            <g key={r.text} onMouseEnter={() => setTip({ x: (x(r.low) + x(r.high)) / 2, y: y + 16, text: `${r.text}: ${num(r.low)} bis ${num(r.high)} cm` })} onMouseLeave={() => setTip(null)}>
              <line className="range" x1={x(r.low)} x2={x(r.high)} y1={y} y2={y} />
              {prediction && <circle className="s2 ring" cx={x(prediction.value)} cy={y} r={5} />}
              <text x={Math.min(Math.max(x(r.low), 4), width - 170)} y={y - 9}>{r.text}</text>
              <rect className="hit" x={x(r.low) - 6} width={x(r.high) - x(r.low) + 12} y={y - 12} height={24} />
            </g>
          );
        })}
        <line className="axis" x1={0} x2={width} y1={axis} y2={axis} />
        {ticks(min, max, Math.floor(width / 70)).map((t) => <text key={t} x={x(t)} y={axis + 17} textAnchor="middle">{t}</text>)}
        <text x={width} y={axis - 6} textAnchor="end">cm</text>
      </svg>
      <Tooltip tip={tip} />
    </div>
  );
}

/** Effekte als Balken von null aus. */
export function Effects({ effects }: { effects: EffectLine[] }) {
  const [box, width] = useWidth();
  const [tip, setTip] = useState<Tip>(null);
  const names = Math.min(210, Math.max(118, ...effects.map((e) => e.name.length * 6.6 + 14))), values = 62;
  const low = Math.min(0, ...effects.map((e) => e.cm)), high = Math.max(0, ...effects.map((e) => e.cm));
  const inner = width - names - values - (low < 0 ? values : 0);
  const x = (v: number) => names + (low < 0 ? values : 0) + ((v - low) / (high - low || 1)) * inner;
  const row = 36;
  return (
    <div className="chart" ref={box}>
      <svg height={effects.length * row + 4} viewBox={`0 0 ${width} ${effects.length * row + 4}`} role="img" aria-label={effects.map((e) => `${e.name} ${signed(e.cm)} cm`).join(", ")}>
        {effects.map((e, i) => {
          const y = i * row + 8, w = Math.max(1, Math.abs(x(e.cm) - x(0))), r = Math.min(4, w);
          const path = e.cm >= 0
            ? `M${x(0)} ${y}h${w - r}a${r} ${r} 0 0 1 ${r} ${r}v${20 - 2 * r}a${r} ${r} 0 0 1 -${r} ${r}h-${w - r}z`
            : `M${x(0)} ${y}h-${w - r}a${r} ${r} 0 0 0 -${r} ${r}v${20 - 2 * r}a${r} ${r} 0 0 0 ${r} ${r}h${w - r}z`;
          return (
            <g key={e.name} onMouseEnter={() => setTip({ x: x(e.cm / 2), y, text: `${e.name}: ${signed(e.cm)} cm${e.kept ? "" : ", nicht im Modell"}${e.clear ? "" : ", hebt sich nicht ab"}` })} onMouseLeave={() => setTip(null)}>
              <text className="strong" x={0} y={y + 14}>{e.name}</text>
              <path className="s1" d={path} opacity={e.clear ? 1 : 0.4} />
              <text className="strong" x={e.cm >= 0 ? x(e.cm) + 7 : x(e.cm) - 7} y={y + 14} textAnchor={e.cm >= 0 ? "start" : "end"}>{signed(e.cm)}</text>
              <rect className="hit" x={0} y={y - 6} width={width} height={row} />
            </g>
          );
        })}
        <line className="axis" x1={x(0)} x2={x(0)} y1={0} y2={effects.length * row} />
      </svg>
      <Tooltip tip={tip} />
    </div>
  );
}

/** Zwei Linien über dem ersten Faktor, eine je Stufe des zweiten. Laufen sie nicht parallel, wirken beide zusammen. */
export function Interaction({ cells }: { cells: Cell[] }) {
  const [box, full] = useWidth();
  const width = Math.min(full, 560);
  const [tip, setTip] = useState<Tip>(null);
  const at = (a: boolean, b: boolean) => cells.find((c) => c.high[0] === a && c.high[1] === b)!;
  const all = cells.map((c) => c.mean);
  const min = Math.min(...all) - 10, max = Math.max(...all) + 10;
  const left = 40, right = width - 128, height = 210, bottom = height - 34;
  const y = (v: number) => bottom - ((v - min) / (max - min)) * (bottom - 12);
  const [a, b] = at(false, false).setting;
  const highA = at(true, false).setting[0], highB = at(false, true).setting[1];
  const lines = [{ high: false, k: "1", text: `${b.name} ${plain(b.value)} ${b.unit}` }, { high: true, k: "2", text: `${b.name} ${plain(highB.value)} ${b.unit}` }];
  return (
    <div className="chart" ref={box}>
      <div className="legend">{lines.map((l) => <span key={l.k}><i className={`key k${l.k}`} />{l.text}</span>)}</div>
      <svg height={height} viewBox={`0 0 ${width} ${height}`} style={{ maxWidth: width }} role="img" aria-label={`Mittlere Weiten: ${cells.map((c) => `${c.setting.map((s) => `${s.name} ${plain(s.value)}`).join(", ")}: ${num(c.mean)} cm`).join("; ")}`}>
        {ticks(min, max, 5).map((t) => <g key={t}><line className="axis" x1={left} x2={right + 20} y1={y(t)} y2={y(t)} /><text x={left - 8} y={y(t) + 4} textAnchor="end">{t}</text></g>)}
        {lines.map((l) => {
          const from = at(false, l.high), to = at(true, l.high);
          return (
            <g key={l.k}>
              <line className={`l${l.k}`} x1={left + 24} x2={right} y1={y(from.mean)} y2={y(to.mean)} />
              {[[left + 24, from] as const, [right, to] as const].map(([px, c]) => (
                <g key={px} onMouseEnter={() => setTip({ x: px, y: y(c.mean), text: `${num(c.mean)} cm im Mittel` })} onMouseLeave={() => setTip(null)}>
                  <circle className={`s${l.k} ring`} cx={px} cy={y(c.mean)} r={6} />
                  <circle className="hit" cx={px} cy={y(c.mean)} r={14} />
                </g>
              ))}
              <text className="strong" x={right + 14} y={y(to.mean) + 4}>{plain(l.high ? highB.value : b.value)} {b.unit}</text>
            </g>
          );
        })}
        <text x={left + 24} y={height - 14} textAnchor="middle">{plain(a.value)} {a.unit}</text>
        <text x={right} y={height - 14} textAnchor="middle">{plain(highA.value)} {a.unit}</text>
        <text x={(left + 24 + right) / 2} y={height - 14} textAnchor="middle">{a.name}</text>
      </svg>
      <Tooltip tip={tip} />
    </div>
  );
}

/** Regelkarte: oben die Einzelwerte, darunter der Sprung zum Wurf davor. */
export function Control({ numbers, values, chart }: { numbers: number[]; values: number[]; chart: ControlChart }) {
  const [box, width] = useWidth();
  const [tip, setTip] = useState<Tip>(null);
  const left = 44, right = width - 104;
  const x = (i: number) => left + 14 + (values.length < 2 ? 0 : (i / (values.length - 1)) * (right - left - 28));
  const top = { y: 8, h: 150 }, low = { y: 196, h: 84 };
  const lo = Math.min(chart.lower, ...values), hi = Math.max(chart.upper, ...values), pad = (hi - lo || 1) * 0.08;
  const y1 = (v: number) => top.y + top.h - ((v - lo + pad) / (hi - lo + 2 * pad)) * top.h;
  const top2 = Math.max(chart.range_upper, ...chart.moving_ranges) * 1.08 || 1;
  const y2 = (v: number) => low.y + low.h - (v / top2) * low.h;
  const path = (points: [number, number][]) => points.map(([a, b], i) => `${i ? "L" : "M"}${a} ${b}`).join("");
  const line = (y: number, name: string, dashed: boolean) => (
    <g key={name}>
      <line className={dashed ? "ref" : "axis strong-axis"} x1={left} x2={right} y1={y} y2={y} />
      <text x={right + 8} y={y + 4}>{name}</text>
    </g>
  );
  const odd = new Set([...chart.outside, ...chart.runs]);
  return (
    <div className="chart" ref={box}>
      <svg height={302} viewBox={`0 0 ${width} 302`} role="img" aria-label={`Regelkarte: Mitte ${num(chart.center)}, Eingriffsgrenzen ${num(chart.lower)} und ${num(chart.upper)} cm. ${chart.stable ? "Keine Auffälligkeit." : "Es gibt Auffälligkeiten."}`}>
        {line(y1(chart.upper), `oben ${num(chart.upper)}`, true)}{line(y1(chart.center), `Mitte ${num(chart.center)}`, false)}{line(y1(chart.lower), `unten ${num(chart.lower)}`, true)}
        <path className="l1" d={path(values.map((v, i) => [x(i), y1(v)]))} />
        {values.map((v, i) => (
          <g key={i} onMouseEnter={() => setTip({ x: x(i), y: y1(v), text: `Wurf ${numbers[i]}: ${num(v)} cm` })} onMouseLeave={() => setTip(null)}>
            <circle className={`${odd.has(i) ? "odd" : "s1"} ring`} cx={x(i)} cy={y1(v)} r={odd.has(i) ? 7 : 5} /><circle className="hit" cx={x(i)} cy={y1(v)} r={12} />
          </g>
        ))}
        <text className="strong" x={0} y={top.y + 4}>cm</text>
        <text className="strong" x={0} y={low.y - 12}>Sprung zum Wurf davor</text>
        {line(y2(chart.range_upper), `oben ${num(chart.range_upper)}`, true)}{line(y2(chart.mean_range), `Mittel ${num(chart.mean_range)}`, false)}
        <path className="l1" d={path(chart.moving_ranges.map((v, i) => [x(i + 1), y2(v)]))} />
        {chart.moving_ranges.map((v, i) => (
          <g key={i} onMouseEnter={() => setTip({ x: x(i + 1), y: y2(v), text: `Wurf ${numbers[i]} zu ${numbers[i + 1]}: ${num(v)} cm` })} onMouseLeave={() => setTip(null)}>
            <circle className={`${chart.ranges_outside.includes(i) ? "odd" : "s1"} ring`} cx={x(i + 1)} cy={y2(v)} r={chart.ranges_outside.includes(i) ? 7 : 4} /><circle className="hit" cx={x(i + 1)} cy={y2(v)} r={12} />
          </g>
        ))}
        {values.map((_, i) => (values.length <= 20 || i % 2 === 0) && <text key={i} x={x(i)} y={298} textAnchor="middle">{numbers[i]}</text>)}
      </svg>
      <Tooltip tip={tip} />
    </div>
  );
}

/** Abweichung jeder Messung vom Mittel aller Personen bei diesem Wurf. So wird sichtbar, wer systematisch anders misst. */
export function Differences({ persons, rows }: { persons: string[]; rows: (number | null)[][] }) {
  const [box, width] = useWidth();
  const [tip, setTip] = useState<Tip>(null);
  const names = Math.min(180, Math.max(90, ...persons.map((p) => p.length * 6.6 + 14)));
  const points = rows.flatMap((row, i) => {
    const known = row.filter((v): v is number => v !== null);
    const mean = known.reduce((a, b) => a + b, 0) / known.length;
    return row.flatMap((v, p) => (v === null ? [] : [{ n: i + 1, p, d: v - mean, v }]));
  });
  const reach = Math.max(0.5, ...points.map((p) => Math.abs(p.d))) * 1.1;
  const x = (d: number) => names + 10 + ((d + reach) / (2 * reach)) * (width - names - 24);
  const row = 40, h = persons.length * row;
  return (
    <div className="chart" ref={box}>
      <svg height={h + 26} viewBox={`0 0 ${width} ${h + 26}`} role="img" aria-label={`Abweichung vom Mittel aller Personen: ${persons.map((name, p) => { const own = points.filter((q) => q.p === p); return `${name} im Schnitt ${signed(own.reduce((a, b) => a + b.d, 0) / own.length)} cm`; }).join(", ")}`}>
        <line className="ref" x1={x(0)} x2={x(0)} y1={0} y2={h} />
        {persons.map((name, p) => {
          const own = points.filter((q) => q.p === p);
          const mean = own.reduce((a, b) => a + b.d, 0) / own.length;
          return (
            <g key={name}>
              <line className="axis" x1={0} x2={width} y1={(p + 1) * row} y2={(p + 1) * row} />
              <text className="strong" x={0} y={p * row + 24}>{name}</text>
              <line x1={x(mean)} x2={x(mean)} y1={p * row + 7} y2={p * row + 33} stroke="var(--ink)" strokeWidth={2} />
              {own.map((q) => <g key={q.n} onMouseEnter={() => setTip({ x: x(q.d), y: p * row + 14, text: `Wurf ${q.n}: ${num(q.v)} cm, ${signed(q.d)}` })} onMouseLeave={() => setTip(null)}>
                <circle className="s1 ring" cx={x(q.d)} cy={p * row + 20} r={5} /><circle className="hit" cx={x(q.d)} cy={p * row + 20} r={11} /></g>)}
            </g>
          );
        })}
        {ticks(-reach, reach, Math.floor((width - names) / 70)).map((t) => <text key={t} x={x(t)} y={h + 18} textAnchor="middle">{t === 0 ? "Mittel aller" : signed(t)}</text>)}
      </svg>
      <Tooltip tip={tip} />
    </div>
  );
}

/** Was das Modell nicht erklärt, in der Reihenfolge der Würfe. */
export function Residuals({ residuals }: { residuals: Residual[] }) {
  const [box, width] = useWidth();
  const [tip, setTip] = useState<Tip>(null);
  const last = Math.max(...residuals.map((r) => r.number));
  const reach = Math.max(1, ...residuals.map((r) => Math.abs(r.residual))) * 1.1;
  const left = 44, h = 150;
  const x = (n: number) => left + 10 + ((n - 1) / Math.max(1, last - 1)) * (width - left - 24);
  const y = (v: number) => h / 2 - (v / reach) * (h / 2 - 6);
  return (
    <div className="chart" ref={box}>
      <svg height={h + 24} viewBox={`0 0 ${width} ${h + 24}`} role="img" aria-label={`Abweichung jedes Wurfs vom Modell, höchstens ${num(reach / 1.1)} cm`}>
        <line className="ref" x1={left} x2={width} y1={y(0)} y2={y(0)} />
        {ticks(-reach, reach, 4).map((t) => <text key={t} x={left - 8} y={y(t) + 4} textAnchor="end">{t === 0 ? "0" : signed(t).replace(",0", "")}</text>)}
        {residuals.map((r) => <g key={r.number} onMouseEnter={() => setTip({ x: x(r.number), y: y(r.residual), text: `Wurf ${r.number}: ${signed(r.residual)} cm, erwartet ${num(r.fitted)}` })} onMouseLeave={() => setTip(null)}>
          <circle className="s1 ring" cx={x(r.number)} cy={y(r.residual)} r={5} /><circle className="hit" cx={x(r.number)} cy={y(r.residual)} r={11} /></g>)}
        {ticks(1, last, Math.floor(width / 60)).map((t) => <text key={t} x={x(t)} y={h + 18} textAnchor="middle">{t}</text>)}
      </svg>
      <Tooltip tip={tip} />
    </div>
  );
}
