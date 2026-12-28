# Oberfläche: Regeln

SetpointCatapult gehört zur selben Familie wie Lamella und queskat und folgt deren Regeln (`open-review-tool/docs/INTERFACE.md`). Hier steht, was davon in diesem Fenster gilt und was es nur hier gibt. Wer eine Seite baut oder ändert, hält sich daran; eine Abweichung kommt in die Tabelle am Ende, mit ihrem Grund.

## Aufbau

- **Links** die Stufen und Schritte mit ihrem Stand, unten Abgleich und Person. **Mitte** genau ein Arbeitsschritt. **Rechts** „Nachschlagen“.
- **Erklärungen stehen nur unter „Nachschlagen“** (`Lookup.tsx`). Auf der Seite steht ein Satz, was hier geschieht. Genau diese Trennung fehlte dem Notebook.
- Immer sichtbar: die eigene Rolle, der Abgleichstand und bei Übungen „Simulierte Daten“.
- Nach einem erledigten Schritt bleibt die Seite stehen. Weiter geht es mit dem Knopf unten; sonst verschwände das Ergebnis, bevor es jemand liest.

## Formen

Jede Form ist ein Baustein in `app/src/ui.tsx`: `Modal`, `Banner`, `Confirmed`, `Working`, `More`, `Group`, `Row`, `Pill`, `Stat`, `Segmented`, `Empty`, `Companion`. Eine Seite baut keine eigene Fassung davon. Dazu kommen hier:

| Form | Wo | Wofür |
| --- | --- | --- |
| Aufgabe | `.task` | Was diese Person jetzt tun kann, mit dem gefüllten Knopf der Seite. |
| Grund | `Reason` | Dialog für alles, was einen Grund braucht (zurückgeben, wieder öffnen). |
| Diagramm | `Charts.tsx` | SVG mit Tooltip. Jede Zahl darin steht auch in einer Tabelle oder Kennzahl daneben. |

## Verhalten

- **Ein gefüllter Knopf je Seite**, benannt nach dem, was er tut. Was gerade nicht geht, sagt warum, daneben (`.why`) oder als Zeile mit Schloss.
- **Warum etwas gesperrt ist, sagt der Kern** (`blocked`, `why_not`). Die Oberfläche entscheidet nichts und rechnet nichts.
- **Dialoge:** Titel sagt, was getan wird; „Abbrechen“ links vom gefüllten Knopf; Esc bricht ab; ein Klick daneben schließt nicht; der Fokus kehrt zurück.
- **Meldungen:** Es gibt nur die Antwort auf den letzten Schritt. Sieht man das Ergebnis ohnehin auf der Seite, gibt es keine.
- **Eingaben gehen nie verloren.** Getipptes bleibt stehen, bis es gespeichert ist; schnelle Eingaben in Tabellen werden der Reihe nach gespeichert (`Capture.tsx`), die Abgabe wartet darauf.
- **Abgeschlossene Stufen** klappen in der Seitenleiste zusammen, damit der jetzige Schritt zu sehen bleibt.
- **Was andere sehen,** steht dort, wo man es auslöst.
- **Zahlen:** deutsches Komma, eine Nachkommastelle bei Weiten, richtiges Minus, Einheit dabei.

## Aussehen

Alle Werte stehen im Kopf von `app/src/styles.css`. Tinte für Text und Bedienung, **Petrol** für den Hauptknopf und den aktuellen Ort (Grundfarben aus PM_QM), Rot für Wartendes und Fehler, Grün für Erledigtes, Gelb für Hinweise. Zwei Farben gehören nur den Diagrammen; sie sind hell und dunkel mit dem Paletten-Prüfer geprüft. Es gibt keine gezeichneten Katapulte.

Hell, dunkel oder wie das System; drei Schriftgrößen, die größte für den Beamer.

## Begriffe

| Begriff | Bedeutung |
| --- | --- |
| Kurs, Oberprojekt, Projekt | Kurs der Kursleitung; darin Aufgaben für alle Gruppen; je Gruppe eines |
| Stufe, Schritt | Define bis Control; ein Schritt ist eine Seite |
| Fehlwurf | Der Ball kam nicht regulär auf. Zählt als geworfen, geht in keine Rechnung ein. |
| Teilung | kleinster Schritt, den ein Faktor am Katapult erlaubt |
| Datenpaket | Würfe, die die Dokumentation abgibt; die Projektleitung übernimmt es oder gibt es zurück |
| Urteil, Aufdecken | verdeckte Einschätzung jeder Person; danach stehen alle nebeneinander |
| Kurscode, Gruppencode | der eine gründet Gruppen, der andere holt Personen dazu |

## Bekannte Abweichungen von Lamella

| Wo | Was | Warum |
| --- | --- | --- |
| Hauptknopf | Petrol statt Tinte, keine Wahl der Akzentfarbe | Farbwelt der Lehrunterlagen |
| Löschen des Kurses | Name muss eingetippt werden | trifft einen ganzen Kurs und lässt sich nicht zurücknehmen |
| Sprache | nur Deutsch | Einsatz in einem deutschsprachigen Kurs |
