// Erster Start: der eigene Name, oder ein gesicherter Schlüssel.

import { useState } from "react";
import launching from "./assets/cat-launching.png";
import sitting from "./assets/cat-sitting.png";
import { call } from "./api";
import { pickOpen, useAct } from "./shell";
import { Banner, Modal } from "./ui";

export function Welcome() {
  const [name, setName] = useState("");
  const [error, setError] = useState("");
  const [restoring, setRestoring] = useState(false);
  const { busy, act } = useAct();
  function begin() {
    setError("");
    void act(() => call("sign_in", { name }).catch((e) => { setError(String(e)); }));
  }
  return (
    <div className="setup">
      <div className="content-drag" data-tauri-drag-region style={{ position: "fixed", left: 0, right: 0 }} />
      <form className="setup-card" onSubmit={(e) => { e.preventDefault(); if (name.trim()) begin(); }}>
        {/* Mit dem Namen ist die Katze bereit: Sie duckt sich, und der Schwanz schnellt hoch wie der Wurfarm. */}
        <img className="setup-cat" src={name.trim() ? launching : sitting} alt="" />
        <h1>SetpointCatapult</h1>
        <p className="subtitle">Versuche am Katapult planen, durchführen und auswerten</p>
        <label className="field">
          Dein Name
          <input autoFocus value={name} maxLength={80} onChange={(e) => setName(e.target.value)} placeholder="Vor- und Nachname" />
          <small>Den Namen sehen nur deine Gruppe und die Kursleitung. Allein auf deinem Rechner sieht ihn niemand.</small>
        </label>
        {error && <Banner kind="error">{error}</Banner>}
        <button className="primary large" disabled={!name.trim() || busy}>Loslegen</button>
        <button type="button" className="link center" onClick={() => setRestoring(true)}>Schlüssel aus einer Sicherung holen</button>
      </form>
      {restoring && <Restore name={name} onClose={() => setRestoring(false)} />}
    </div>
  );
}

function Restore({ name: before, onClose }: { name: string; onClose: () => void }) {
  const [name, setName] = useState(before);
  const [path, setPath] = useState("");
  const [password, setPassword] = useState("");
  const [error, setError] = useState("");
  const { busy, act } = useAct();
  const ready = !!name.trim() && !!path && !!password;
  const go = () => ready && void act(() => call("key_restore", { path, password, name }).catch((e) => { setError(String(e)); }));
  return (
    <Modal
      title="Schlüssel wiederherstellen"
      onClose={onClose}
      onEnter={go}
      footer={<><button onClick={onClose}>Abbrechen</button><button className="primary" disabled={!ready || busy} onClick={go}>Wiederherstellen</button></>}
    >
      <p className="muted">Danach gibst du deinen Kurscode ein, und die App holt alle Projekte vom Server zurück.</p>
      <label className="field">Dein Name<input value={name} maxLength={80} onChange={(e) => setName(e.target.value)} /></label>
      <div className="field">
        Sicherungsdatei
        <span className="task-actions">
          <button onClick={() => void pickOpen("setpoint-schluessel", "Schlüsselsicherung").then((p) => p && setPath(p))}>Datei wählen …</button>
          <span className="why">{path ? path.split(/[\\/]/).pop() : "Noch keine gewählt"}</span>
        </span>
      </div>
      <label className="field">Passwort der Sicherung<input type="password" value={password} onChange={(e) => setPassword(e.target.value)} /></label>
      {error && <Banner kind="error">{error}</Banner>}
    </Modal>
  );
}
