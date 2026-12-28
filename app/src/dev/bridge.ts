// Nur Entwicklung: Die Vorschau im Browser spricht über die Entwicklungsbrücke (`bridge.rs`) mit dem echten Kern.
// Aufruf: http://127.0.0.1:5183/?bridge=<port>.
//
// Dateidialoge gibt es im Browser nicht. „Speichern“ legt die Datei im Ausgabeverzeichnis der Brücke ab; „Öffnen“
// nimmt den nächsten Pfad aus `window.__picks`, wenn dort einer liegt.

import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";

declare global {
  interface Window { __picks: string[]; __saved: string[] }
}

export function installBridge(port: string) {
  window.__picks = [];
  window.__saved = [];
  mockWindows("main");
  async function send(cmd: string, args: unknown) {
    const answer = await (await fetch(`http://127.0.0.1:${port}/`, { method: "POST", body: JSON.stringify({ cmd, args }) })).json();
    if (answer && "err" in answer) throw answer.err;
    return answer?.ok ?? null;
  }
  mockIPC(async (cmd, args) => {
    const a = (args ?? {}) as Record<string, unknown>;
    if (cmd === "plugin:dialog|open") return window.__picks.shift() ?? null;
    if (cmd === "plugin:dialog|save") {
      const name = String((a.options as { defaultPath?: string } | undefined)?.defaultPath ?? "datei");
      const path = `${await send("__bridge_out", {})}/${name}`;
      window.__saved.push(path);
      return path;
    }
    return cmd.startsWith("plugin:") ? null : send(cmd, a);
  });
}
