// Schlüssel mit einem Passwort sichern.

import { useState } from "react";
import { call } from "./api";
import { pickSave, useAct } from "./shell";
import { Banner, Modal } from "./ui";

const LEAST = 10;

export function Backup({ title, intro, onClose, onSaved }: { title: string; intro: string; onClose: () => void; onSaved: () => void }) {
  const [password, setPassword] = useState("");
  const [again, setAgain] = useState("");
  const [error, setError] = useState("");
  const { busy, act } = useAct();
  const short = password.length > 0 && password.length < LEAST;
  const differs = again.length > 0 && again !== password;
  const ready = password.length >= LEAST && again === password;
  function save() {
    if (!ready || busy) return;
    setError("");
    void act(async () => {
      const path = await pickSave("mein-schluessel.statapult-schluessel");
      if (!path) return false;
      return call("key_backup", { path, password }).then(() => true, (e) => { setError(String(e)); return false; });
    }).then((done) => done && onSaved());
  }
  return (
    <Modal
      title={title}
      onClose={onClose}
      onEnter={save}
      footer={<><button onClick={onClose}>Abbrechen</button><button className="primary" disabled={!ready || busy} onClick={save}>Sicherung speichern …</button></>}
    >
      <p>{intro}</p>
      <label className="field">
        Passwort
        <input type="password" value={password} aria-invalid={short} autoComplete="new-password" onChange={(e) => setPassword(e.target.value)} />
        <small className={short ? "wrong" : ""}>Mindestens {LEAST} Zeichen. Niemand kann es zurücksetzen.</small>
      </label>
      <label className="field">
        Passwort wiederholen
        <input type="password" value={again} aria-invalid={differs} autoComplete="new-password" onChange={(e) => setAgain(e.target.value)} />
        {differs && <small className="wrong">Die beiden Passwörter sind verschieden.</small>}
      </label>
      <p className="muted">Lege die Datei auf einen zweiten Datenträger und notiere den Kurscode dazu. Beides zusammen stellt den Kurs auf einem neuen Rechner wieder her.</p>
      {error && <Banner kind="error">{error}</Banner>}
    </Modal>
  );
}
