// Hinweis der Kursleitung an eine Gruppe.

import { useState } from "react";
import { call, Project } from "./api";
import { useAct } from "./shell";
import { Modal } from "./ui";

export function HintDialog({ project, step, onClose }: { project: Project; step: string | null; onClose: () => void }) {
  const [to, setTo] = useState(step ?? "");
  const [message, setMessage] = useState("");
  const { busy, act } = useAct();
  const go = () => message.trim() && void act(() => call("hint_send", { project: project.id, step: to || null, message }).then(() => true), "Hinweis gesendet.").then((ok) => ok && onClose());
  return (
    <Modal title="Hinweis senden" onClose={onClose}
      footer={<><button onClick={onClose}>Abbrechen</button><button className="primary" disabled={!message.trim() || busy} onClick={go}>Senden</button></>}>
      <label className="field">
        Wo er steht
        <select value={to} onChange={(e) => setTo(e.target.value)}>
          <option value="">Im ganzen Projekt</option>
          {project.stages.flatMap((s) => s.steps).map((s) => <option key={s.id} value={s.id}>{s.title}</option>)}
        </select>
      </label>
      <label className="field">Hinweis<textarea rows={4} maxLength={2000} value={message} onChange={(e) => setMessage(e.target.value)} /><small>Alle in der Gruppe sehen ihn. Zurücknehmen lässt er sich nicht.</small></label>
    </Modal>
  );
}
