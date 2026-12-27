import "@fontsource-variable/hanken-grotesk/wght.css";
import "@fontsource-variable/literata/wght.css";
import { invoke } from "@tauri-apps/api/core";
import { StrictMode, useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import "./styles.css";

type EngineCheck = { version: string; effects: { name: string; effect: number }[] };

/** Gerüst: zeigt, dass Oberfläche und Rechenkern zusammenarbeiten. Die eigentliche Oberfläche folgt in Etappe 3. */
function App() {
  const [check, setCheck] = useState<EngineCheck | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    invoke<EngineCheck>("engine_check").then(setCheck, (e) => setError(String(e)));
  }, []);
  return (
    <main>
      <h1>Statapult</h1>
      <p className="muted">Gerüst der App. Der Rechenkern läuft auf diesem Rechner.</p>
      <div className="card">
        {error && <p role="alert">{error}</p>}
        {!check && !error && <p>Rechne …</p>}
        {check && (
          <>
            <table>
              <thead>
                <tr><th>Beispiel</th><th>Effekt in cm</th></tr>
              </thead>
              <tbody>
                {check.effects.map((e) => (
                  <tr key={e.name}><td>{e.name}</td><td>{e.effect.toLocaleString("de-DE")}</td></tr>
                ))}
              </tbody>
            </table>
            <p className="muted">Version {check.version}</p>
          </>
        )}
      </div>
    </main>
  );
}

createRoot(document.getElementById("root")!).render(<StrictMode><App /></StrictMode>);
