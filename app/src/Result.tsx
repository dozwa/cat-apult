// Ergebnis einer Auswertung: Zahlen, Diagramm, ein Satz dazu, was sie bedeuten.

import { Check, Evaluation, num, plain, settingText, signed } from "./api";
import { Effects, Interaction, Strip } from "./Charts";
import { Pill, Stat } from "./ui";

const CHECK: Record<Check, { tone: string; text: string }> = {
  right: { tone: "green", text: "stimmt" },
  sign: { tone: "red", text: "Vorzeichen verdreht" },
  half: { tone: "red", text: "nur die Hälfte" },
  double: { tone: "red", text: "das Doppelte" },
  off: { tone: "red", text: "weicht ab" },
};

export function Result({ result }: { result: Evaluation }) {
  switch (result.kind) {
    case "baseline":
      return (
        <>
          <div className="stats">
            <Stat label="Mittelwert" value={`${num(result.summary.mean)} cm`} detail={`${signed(result.summary.mean - result.target.cm)} cm zum Ziel`} />
            <Stat label="Standardabweichung" value={`${num(result.summary.sd)} cm`} detail={`aus ${result.summary.n} Würfen`} />
            <Stat label="Im Zielbereich" value={`${result.inside} von ${result.summary.n}`} detail={`${plain(result.target.cm)} ± ${plain(result.target.tolerance)} cm`} />
          </div>
          <Strip values={result.values} mean={result.summary.mean} target={result.target} />
        </>
      );
    case "model":
      return (
        <>
          <Effects effects={result.effects} />
          <div className="group-body table-scroll" style={{ marginBottom: 18 }}>
            <table className="table">
              <thead><tr><th>Effekt</th><th className="num">Modell in cm</th><th className="num">Von Hand in cm</th><th>Eure Rechnung</th><th>Hebt sich ab</th></tr></thead>
              <tbody>
                {result.effects.map((e) => (
                  <tr key={e.name}>
                    <td>{e.name}</td>
                    <td className="num">{signed(e.cm)}</td>
                    <td className="num">{e.by_hand === null ? "" : signed(e.by_hand)}</td>
                    <td>{e.check && <Pill tone={CHECK[e.check].tone}>{CHECK[e.check].text}</Pill>}</td>
                    <td>{e.clear ? "ja" : "nein"}{e.p !== null && <span className="muted"> (p {e.p < 0.001 ? "< 0,001" : `= ${e.p.toFixed(3).replace(".", ",")}`})</span>}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <Interaction cells={result.cells} />
          <div className="stats">
            <Stat label="R²" value={`${num(result.r2 * 100)} %`} detail="der Unterschiede erklärt" />
            {result.sigma !== null && <Stat label="Reststreuung" value={`${num(result.sigma)} cm`} detail="von Wurf zu Wurf" />}
          </div>
        </>
      );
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
    case "confirmation":
      return (
        <>
          <div className="stats">
            <Stat label="Mittelwert" value={`${num(result.summary.mean)} cm`} detail={`${signed(result.summary.mean - result.target.cm)} cm zum Ziel`} />
            <Stat label="Prognose dafür, in cm" value={`${num(result.mean_range[0])} bis ${num(result.mean_range[1])}`} detail={`Mittelwert aus ${result.summary.n} Würfen`} />
            <Stat label="Im Zielbereich" value={`${result.inside} von ${result.summary.n}`} detail={`s = ${num(result.summary.sd)} cm`} />
          </div>
          <Strip values={result.values} mean={result.summary.mean} target={result.target} prediction={result.prediction} meanRange={result.mean_range} />
        </>
      );
  }
}
