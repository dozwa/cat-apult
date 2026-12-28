<img src="docs/logo.png" width="480" alt="Logo: Katze in der Silhouette eines Katapults">

# Cat:apult

Desktop-App für einen DMAIC-Versuch am selbst gebauten Katapult, für den Unterricht im Qualitätsmanagement. Gruppen planen, messen und werten gemeinsam aus; eine Übung mit simuliertem Katapult geht auch allein und ohne Netz.

> **Stand: im Aufbau.** Zwei Abläufe laufen durchgehend: eine Kurzübung am simulierten Katapult und der Versuch mit allen fünf DMAIC-Stufen, am eigenen oder am simulierten Katapult. Beides geht allein oder als Gruppe mit Projektleitung, Dokumentation und Mitgliedern, begleitet von der Kursleitung. Für den Bericht speichert die App Grafiken, Tabellen und eine Zusammenfassung als ZIP. Es fehlen Installationspakete mit fester Signatur.

| Pfad | Inhalt |
| --- | --- |
| `crates/sta-stats/` | Rechenkern: Kennzahlen, Messsystemanalyse, Versuchspläne, Regression, Regelkarte, Fähigkeit |
| `crates/sta-sim/` | simuliertes Katapult mit Übungsszenarien |
| `crates/sta-core/` | Projekte, Rollen, Stufen, Datenpakete, verdeckte Urteile, Verschlüsselung |
| `crates/sta-lab/` | Arbeitsschritte: Versuchsplan, simulierte Würfe, Auswertung, was welche Rolle sieht |
| `crates/sta-server/` | Poststelle für versiegelte Umschläge (axum, SQLite) |
| `crates/sta-sync/` | Netzteil der App |
| `server/` | Container für den Server |
| `app/` | Tauri-Hülle und Oberfläche (React, TypeScript) |
| `docs/INTERFACE.md` | Regeln der Oberfläche |
| `tools/` | Skripte, die Referenzwerte aus Python erzeugen |

## Installieren

Die Pakete stehen unter [Releases](https://github.com/dozwa/cat-apult/releases). Es sind Vorabversionen ohne Signatur von Apple oder Microsoft, deshalb warnt das System beim ersten Start:

| System | Paket | Erster Start |
| --- | --- | --- |
| macOS 11 oder neuer, Apple-Chip | `.dmg` | App in „Programme“ ziehen und öffnen. Nach der Warnung: Systemeinstellungen → Datenschutz & Sicherheit → „Dennoch öffnen“ |
| Windows, 64 Bit | `.exe` | „Weitere Informationen“ → „Trotzdem ausführen“ |
| Linux, 64 Bit | `.AppImage` | Datei ausführbar machen (`chmod +x`) und starten |

Allein üben geht sofort und ohne Netz. Für einen Kurs braucht es einen eigenen Server (siehe unten).

## Entwickeln

Voraussetzungen: Rust (`brew install rustup`, die Fassung steht in `rust-toolchain.toml`), Node 22, unter macOS die Xcode Command Line Tools.

```bash
cargo test --workspace
cd app && npm install
npm run tauri dev
```

## Wer was sieht

- Namen, Messwerte und Urteile sind auf dem Laptop verschlüsselt, bevor sie ihn verlassen. Der Server sieht Kennungen, öffentliche Schlüssel, Größen und Zeiten.
- Gültig ist, was die Projektleitung in das Protokoll ihres Projekts übernommen hat. Jedes Gerät prüft jeden Eintrag selbst.
- Ein Datenpaket lesen bis zur Übernahme nur Projektleitung und Kursleitung.
- Von einem Urteil verlässt bis zum Aufdecken nur eine Prüfsumme das Gerät.
- Der Server löscht einen Kurs auf Knopfdruck, spätestens sechs Monate nach Kursende.

## Server

Einstellungen und Container stehen in `server/`. Lasttest gegen einen laufenden Server:

```bash
CATAPULT_TOKEN=… cargo run --release -p sta-server --example load -- https://… 40 180
```

Muster und Teile stammen aus [Lamella](https://github.com/dozwa/lamella). Lizenz: MIT.
