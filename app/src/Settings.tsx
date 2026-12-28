// Einstellungen: Person, Darstellung, Server, Schlüssel, Austausch ohne Netz.

import { useState } from "react";
import { call, plural, Start, useView, when } from "./api";
import { Backup } from "./Backup";
import { Size, Theme, useSetting } from "./appearance";
import { pickOpen, pickSave, useAct, useShell } from "./shell";
import { Group, PageHeader, Pill, Row, Segmented } from "./ui";

export function Settings({ start }: { start: Start }) {
  const { revision, pulse, go } = useShell();
  const [name, setName] = useState(start.name);
  const [server, setServer] = useState(start.server ?? "");
  const [theme, setTheme] = useSetting<Theme>("theme", "system");
  const [size, setSize] = useSetting<Size>("size", "normal");
  const [saving, setSaving] = useState(false);
  const { busy, act } = useAct();
  const { data: problems } = useView<[string, string][]>("problems", {}, revision);
  async function exportMail() {
    const path = await pickSave("abgleich.setpoint");
    if (path) await act(() => call("mail_export", { path }), "Datei gespeichert. Gib sie der anderen Person, sie liest sie unter Einstellungen ein.");
  }
  async function importMail() {
    const path = await pickOpen("setpoint", "Abgleich von SetpointCatapult");
    if (path) await act(() => call<number>("mail_import", { path }), (n) => `${plural(n, "Umschlag", "Umschläge")} eingelesen.`);
  }
  return (
    <>
      <PageHeader title="Einstellungen" />
      <Group title="Person" footer="Ein neuer Name gilt für alles, was du ab jetzt anlegst oder betrittst.">
        <Row>
          <label htmlFor="name">Name</label>
          <span className="task-actions">
            <input id="name" style={{ width: 240 }} value={name} maxLength={80} onChange={(e) => setName(e.target.value)} />
            <button disabled={!name.trim() || name.trim() === start.name || busy} onClick={() => void act(() => call("sign_in", { name }), "Name gespeichert.")}>Speichern</button>
          </span>
        </Row>
      </Group>
      <Group title="Darstellung">
        <Row><span>Aussehen</span><Segmented label="Aussehen" value={theme} onChange={setTheme} options={[{ value: "system", label: "Wie das System" }, { value: "light", label: "Hell" }, { value: "dark", label: "Dunkel" }]} /></Row>
        <Row><span>Schriftgröße</span><Segmented label="Schriftgröße" value={size} onChange={setSize} options={[{ value: "normal", label: "Normal" }, { value: "large", label: "Groß" }, { value: "beamer", label: "Beamer" }]} /></Row>
      </Group>
      <Group title="Server" footer="Nur für Kurse. Er reicht verschlüsselte Umschläge weiter und kann sie nicht lesen.">
        <Row>
          <label htmlFor="server">Adresse</label>
          <span className="task-actions">
            <input id="server" style={{ width: 240 }} value={server} spellCheck={false} placeholder="setpoint.example.org" onChange={(e) => setServer(e.target.value)} />
            <button disabled={!server.trim() || server.trim() === start.server || busy} onClick={() => void act(() => call("server_set", { address: server }), "Adresse gespeichert.")}>Speichern</button>
          </span>
        </Row>
      </Group>
      <Group title="Schlüssel" footer="Der Schlüssel öffnet deine Projekte. Leitest du einen Kurs, brauchst du die Sicherung, falls dein Laptop ausfällt.">
        <Row>
          <span>Sicherung {start.backed_up ? <Pill tone="green">vorhanden</Pill> : <Pill>keine</Pill>}</span>
          <button onClick={() => setSaving(true)}>Schlüssel sichern …</button>
        </Row>
      </Group>
      <Group title="Ohne Netz weitergeben" footer="Fällt das WLAN aus, wandert der Abgleich als Datei von Laptop zu Laptop, etwa per USB-Stick. Lesen kann sie nur, für wen sie bestimmt ist.">
        <Row><span>{pulse.unsent === 0 ? "Nichts wartet auf den Versand." : `${plural(pulse.unsent, "Umschlag wartet", "Umschläge warten")} auf den Versand.`}</span><button disabled={pulse.unsent === 0 || busy} onClick={() => void exportMail()}>Als Datei speichern …</button></Row>
        <Row><span>Datei von einer anderen Person</span><button disabled={busy} onClick={() => void importMail()}>Einlesen …</button></Row>
      </Group>
      {problems && problems.length > 0 && (
        <Group title="Auffälligkeiten beim Abgleich" footer="Meist harmlos. Bei Problemen hilft diese Liste der Kursleitung.">
          <ul className="log">{problems.slice(0, 20).map(([at, text], i) => <li key={i}><time dateTime={at}>{when(at)}</time><span>{text}</span></li>)}</ul>
        </Group>
      )}
      <p className="muted">SetpointCatapult {start.version}. Deine Daten liegen in <span className="mono" style={{ overflowWrap: "anywhere" }}>{start.folder}</span>. <button className="link" onClick={() => go({ page: "help" })}>So funktioniert SetpointCatapult</button></p>
      {saving && (
        <Backup title="Schlüssel sichern" intro="Mit der Datei und dem Passwort richtest du die App auf einem anderen Rechner wieder ein." onClose={() => setSaving(false)} onSaved={() => setSaving(false)} />
      )}
    </>
  );
}
