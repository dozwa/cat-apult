// Ergebnis einer Auswertung: Zahlen, Diagramm und die Tabelle dazu.

import { Check, Evaluation, listing, num, plain, pText, Series, settingText, Side, signed, Target } from "./api";
import { Control, Differences, Effects, Interaction, Residuals, Strip } from "./Charts";
import { Pill, Stat } from "./ui";

const CHECK: Record<Check, { tone: string; text: string }> = {
  right: { tone: "green", text: "stimmt" },
  sign: { tone: "red", text: "Vorzeichen verdreht" },
  half: { tone: "red", text: "nur die Hälfte" },
  double: { tone: "red", text: "das Doppelte" },
  off: { tone: "red", text: "weicht ab" },
};
const two = (v: number) => v.toFixed(2).replace(".", ",").replace("-", "−");
const zone = (t: Target) => `${plain(t.cm)} ± ${plain(t.tolerance)} cm`;

function Notes({ series }: { series: Series }) {
  const { misses, normal } = series;
  if (misses.length === 0 && normal === null) return null;
  return (
    <p className="muted notes">
      {misses.length > 0 && `${misses.length === 1 ? `Wurf ${misses[0]} war ein Fehlwurf und zählt` : `Die Würfe ${listing(misses)} waren Fehlwürfe und zählen`} nicht mit. `}
      {normal !== null && (normal < 0.05
        ? `Die Würfe sehen nicht normalverteilt aus (Shapiro-Wilk, ${pText(normal)}). Bewertet Streuung und Fähigkeit vorsichtig.`
        : `Nichts spricht gegen eine Normalverteilung (Shapiro-Wilk, ${pText(normal)}).`)}
    </p>
  );
}

export function Result({ result }: { result: Evaluation }) {
  switch (result.kind) {
    case "series": {
      const { summary, values, inside } = result.series;
      return (
        <>
          <div className="stats">
            <Stat label="Mittelwert" value={`${num(summary.mean)} cm`} detail={`${signed(summary.mean - result.target.cm)} cm zum Ziel`} />
            <Stat label="Standardabweichung" value={`${num(summary.sd)} cm`} detail={`aus ${summary.n} Würfen${summary.cv !== null ? `, ${num(summary.cv)} % vom Mittel` : ""}`} />
            <Stat label="Im Zielbereich" value={`${inside} von ${summary.n}`} detail={zone(result.target)} />
          </div>
          <Strip values={values} mean={summary.mean} target={result.target} />
          <Notes series={result.series} />
        </>
      );
    }
    case "type1":
      return (
        <div className="group-body table-scroll">
          <table className="table">
            <thead><tr><th>Person</th><th className="num">Mittelwert in cm</th><th className="num">Abweichung vom Bezugswert</th><th className="num">Streuung beim Wiederholen</th></tr></thead>
            <tbody>{result.persons.map((p) => <tr key={p.name}><td>{p.name}</td><td className="num">{num(p.mean)}</td><td className="num">{signed(p.bias)} cm</td><td className="num">{two(p.repeatability)} cm</td></tr>)}</tbody>
          </table>
        </div>
      );
    case "gage": {
      const g = result.grr;
      const share = (v: number) => `${num((100 * v) / g.var_total)} %`;
      return (
        <>
          <div className="stats">
            <Stat label="Anteil des Messens (%GRR)" value={`${num(g.percent_grr)} %`} detail="an der ganzen Streuung" />
            {g.distinct_categories !== null && <Stat label="Unterscheidbare Klassen" value={g.distinct_categories > 99 ? "über 99" : g.distinct_categories} detail="ab 5 brauchbar" />}
          </div>
          <h3 className="chart-title">Abweichung vom Mittel aller Personen, Wurf für Wurf in cm</h3>
          <Differences persons={result.persons} rows={result.rows} />
          <div className="group-body table-scroll">
            <table className="table">
              <thead><tr><th>Woher die Streuung kommt</th><th className="num">Varianz in cm²</th><th className="num">Anteil</th></tr></thead>
              <tbody>{([["Unterschiede zwischen den Würfen", g.var_part], ["Dieselbe Person misst noch einmal", g.var_repeatability], ["Verschiedene Personen messen", g.var_reproducibility]] as const).map(([name, v]) => <tr key={name}><td>{name}</td><td className="num">{two(v)}</td><td className="num">{share(v)}</td></tr>)}</tbody>
            </table>
          </div>
          <p className="muted notes" style={{ marginTop: 8 }}>Addieren lassen sich nur Varianzen. %GRR vergleicht Standardabweichungen und ist deshalb die Wurzel aus dem Anteil der unteren beiden Zeilen.</p>
        </>
      );
    }
    case "model": {
      const hand = result.effects.some((e) => e.by_hand !== null);
      const dropped = result.effects.some((e) => !e.kept);
      return (
        <>
          <h3 className="chart-title">Effekte in cm</h3>
          <Effects effects={result.effects.filter((e) => e.kept)} />
          <div className="group-body table-scroll" style={{ marginBottom: 18 }}>
            <table className="table">
              <thead><tr><th>Effekt</th><th className="num">Modell in cm</th>{hand && <><th className="num">Von Hand in cm</th><th>Eure Rechnung</th></>}<th>Hebt sich ab</th>{dropped && <th>Im Modell</th>}</tr></thead>
              <tbody>
                {result.effects.map((e) => (
                  <tr key={e.name}>
                    <td>{e.name}</td>
                    <td className="num">{signed(e.cm)}</td>
                    {hand && <><td className="num">{e.by_hand === null ? "" : signed(e.by_hand)}</td><td>{e.check && <Pill tone={CHECK[e.check].tone}>{CHECK[e.check].text}</Pill>}</td></>}
                    <td>{e.clear ? "ja" : "nein"}{e.p !== null && <span className="muted"> ({pText(e.p)})</span>}</td>
                    {dropped && <td>{e.kept ? "ja" : <span className="muted">entfernt</span>}</td>}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          {result.cells.length === 4 && <><h3 className="chart-title">Mittlere Weiten in cm</h3><Interaction cells={result.cells} /></>}
          <div className="stats">
            <Stat label="R²" value={`${num(result.r2 * 100)} %`} detail="der Unterschiede erklärt" />
            {result.r2_predicted !== null && <Stat label="R² für neue Würfe" value={`${num(Math.max(0, result.r2_predicted) * 100)} %`} detail="richtig vorhergesagt" />}
            {result.sigma !== null && <Stat label="Reststreuung" value={`${num(result.sigma)} cm`} detail="von Wurf zu Wurf" />}
          </div>
          {!hand && <><h3 className="chart-title">Was das Modell nicht erklärt, Wurf für Wurf in cm</h3><Residuals residuals={result.residuals} /></>}
          {(result.notes.length > 0 || result.p_lack_of_fit !== null || result.p_curvature !== null) && (
            <ul className="remarks">
              {result.notes.map((n) => <li key={n}>{n}</li>)}
              {result.p_curvature !== null && <li>{result.p_curvature < 0.1 ? `In der Mitte knickt die Weite ab (${pText(result.p_curvature)}). Das Modell berücksichtigt das; welcher Faktor es verursacht, lässt der Plan offen.` : `In der Mitte ist kein Knick zu erkennen (${pText(result.p_curvature)}).`}</li>}
              {result.p_lack_of_fit !== null && <li>{result.p_lack_of_fit < 0.05 ? `Das Modell weicht stärker ab, als die Streuung gleicher Würfe erklärt (${pText(result.p_lack_of_fit)}). Etwas fehlt ihm.` : `Die Abweichungen sind nicht größer als die Streuung gleicher Würfe (${pText(result.p_lack_of_fit)}).`}</li>}
            </ul>
          )}
        </>
      );
    }
    case "forecast": {
      const p = result.prediction;
      return (
        <>
          <div className="stats">
            <Stat label="Erwartete Weite" value={`${num(p.value)} cm`} detail={result.setting.map((s) => `${s.name} ${settingText(s)}`).join(", ")} />
            <Stat label="95 % der Würfe, in cm" value={`${num(p.pi_low)} bis ${num(p.pi_high)}`} detail={result.inside ? "ganz im Zielbereich" : "ragt über den Zielbereich hinaus"} />
          </div>
          <Strip values={[]} target={result.target} prediction={p} />
        </>
      );
    }
    case "confirmation": {
      const { summary, values, inside } = result.series;
      return (
        <>
          <div className="stats">
            <Stat label="Mittelwert" value={`${num(summary.mean)} cm`} detail={`${signed(summary.mean - result.target.cm)} cm zum Ziel`} />
            <Stat label="Prognose dafür, in cm" value={`${num(result.mean_range[0])} bis ${num(result.mean_range[1])}`} detail={`Mittelwert aus ${summary.n} Würfen`} />
            <Stat label="Im Zielbereich" value={`${inside} von ${summary.n}`} detail={`s = ${num(summary.sd)} cm`} />
          </div>
          <Strip values={values} mean={summary.mean} target={result.target} prediction={result.prediction} meanRange={result.mean_range} />
          <Notes series={result.series} />
        </>
      );
    }
    case "chart":
      return <Control numbers={result.numbers} values={result.values} chart={result.chart} />;
    case "capability": {
      const c = result.capability;
      return (
        <>
          <div className="stats">
            <Stat label="Cpk" value={two(c.cpk)} detail="mit der Lage, die ihr habt" />
            <Stat label="Cp" value={two(c.cp)} detail="wenn ihr genau zentriert wärt" />
            <Stat label="Im Zielbereich" value={`${c.inside} von ${c.n}`} detail={zone(result.target)} />
          </div>
          <Strip values={result.series.values} mean={c.mean} target={result.target} />
          <Notes series={result.series} />
        </>
      );
    }
    case "comparison": {
      const { before, after, target } = result;
      const line = (name: string, of: (s: Side) => string) => <tr key={name}><td>{name}</td><td className="num">{of(before)}</td><td className="num">{of(after)}</td></tr>;
      return (
        <>
          {([["Vorher", before], ["Nachher", after]] as const).map(([name, side]) => (
            <div key={name}><h3 className="chart-title">{name}</h3><Strip values={side.series.values} mean={side.series.summary.mean} target={target} also={[...before.series.values, ...after.series.values]} /></div>
          ))}
          <div className="group-body table-scroll">
            <table className="table">
              <thead><tr><th /><th className="num">Vorher</th><th className="num">Nachher</th></tr></thead>
              <tbody>
                {before.setting.map((s, i) => <tr key={s.name}><td>{s.name}</td><td className="num">{settingText(s)}</td><td className="num">{settingText(after.setting[i])}</td></tr>)}
                {line("Mittelwert", (s) => `${num(s.series.summary.mean)} cm`)}
                {line("Abstand zum Ziel", (s) => `${num(Math.abs(s.series.summary.mean - target.cm))} cm`)}
                {line("Standardabweichung", (s) => `${num(s.series.summary.sd)} cm`)}
                {line("Im Zielbereich", (s) => `${s.series.inside} von ${s.series.values.length}`)}
                {line("Cpk", (s) => (s.capability ? two(s.capability.cpk) : ""))}
              </tbody>
            </table>
          </div>
        </>
      );
    }
  }
}
