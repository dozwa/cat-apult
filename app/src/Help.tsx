// Hilfe und Datenschutz in einem Text.

import { PageHeader } from "./ui";

export function Help() {
  return (
    <div className="help">
      <PageHeader title="So funktioniert SetpointCatapult" />
      <p>Ihr arbeitet euch Schritt für Schritt durch die Stufen eines Versuchs. Links steht, wo ihr seid, in der Mitte genau eine Aufgabe, rechts zum Nachschlagen, was ihr dafür wissen müsst.</p>
      <h2>Wer macht was?</h2>
      <ul>
        <li><strong>Projektleitung:</strong> gründet die Gruppe, übernimmt Datenpakete, wertet aus und schließt Stufen ab. Es gibt immer genau eine.</li>
        <li><strong>Dokumentation:</strong> ein oder zwei Personen. Sie werfen, messen und geben ihre Werte als Paket ab.</li>
        <li><strong>Mitglied:</strong> liest mit und urteilt.</li>
        <li><strong>Kursleitung:</strong> sieht alle Gruppen und kann je nach Oberprojekt freigeben, Hinweise schicken oder die Projektleitung übertragen.</li>
      </ul>
      <h2>Urteilen</h2>
      <p>Zuerst entscheidet jede Person für sich. Bis zum Aufdecken verlässt nur eine Prüfsumme deinen Laptop, auch die Projektleitung sieht dein Urteil nicht. Danach stehen alle Urteile nebeneinander, und die App ordnet ein. Eine Note gibt es dafür nicht.</p>
      <h2>Wer sieht welche Daten?</h2>
      <ul>
        <li>Dein Name, deine Messwerte und deine aufgedeckten Urteile sind für deine Gruppe und die Kursleitung sichtbar, für andere Gruppen nicht.</li>
        <li>Offene Datenpakete sehen nur du, die Projektleitung und die Kursleitung.</li>
        <li>Alles ist verschlüsselt, bevor es deinen Laptop verlässt. Der Server kennt nur zufällige Kennungen, Größen und Zeiten und löscht den Kurs spätestens sechs Monate nach seinem Ende.</li>
        <li>Übungen allein bleiben ganz auf deinem Rechner.</li>
      </ul>
      <h2>Wenn das Netz ausfällt</h2>
      <p>Arbeite einfach weiter. Die App schickt alles nach, sobald der Server wieder da ist. Dauert es länger, gebt ihr den Abgleich als Datei weiter: Einstellungen, „Ohne Netz weitergeben“.</p>
    </div>
  );
}
