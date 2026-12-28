# CLAUDE.md

Cat:apult ist die Desktop-App (Rust, Tauri 2, React) für den DMAIC-Versuch am Katapult im Modul Qualitätsmanagement. Sie löst ein Jupyter-Notebook ab. Die Lehrunterlagen liegen im privaten Repo PM_QM.

## Regeln

- Prosa, Kommentare, Oberfläche und Commits auf Deutsch, Bezeichner im Code auf Englisch (wie in Lamella).
- **Fachlogik nur in den Crates**, nie in der Oberfläche oder der Tauri-Hülle.
- **Der Rechenkern hat eine Referenz.** Weicht er vom Notebook ab, gehört die Abweichung in `crates/sta-stats/README.md` und ein Test in `tests/behaviour.rs`.
- **Rechte und Regeln stehen in `sta-core/src/state.rs`**, nirgends sonst. Der Stand entsteht allein aus dem Protokoll und muss auf jedem Gerät gleich sein, egal in welcher Reihenfolge etwas ankommt.
- **Was fachlich zu tun ist, steht in `sta-lab`**: Versuchsplan, simulierte Würfe, Auswertung, Sicht je Rolle. Die Zahlen der Kurzübung (`setup.rs`) gehören zu jedem Projekt, das damit angelegt wurde, und ändern sich nach dem ersten Einsatz nicht mehr.
- **Ein Fehlwurf ist kein Wert.** Er steht ohne Weite im Protokoll und geht in keine Rechnung ein; nirgends wird daraus eine Null.
- **Nur Einstellbares vorschlagen:** Jeder Faktor hat eine Teilung (`FactorSpec::step`). Vorschläge und gelöste Werte liegen immer darauf und im getesteten Bereich.
- **Server lokal:** `cd server && docker compose up -d --build`, erreichbar unter `http://127.0.0.1:8790`. Das Zugangswort steht in `server/.env` (nicht im Repo).
- **Name:** In Texten steht „Cat:apult“. Dateien, Pakete, Kennungen und das Repo schreiben „cat-apult“, denn ein Doppelpunkt ist in Dateinamen unter Windows verboten.
- **Logo:** eine Pixelkatze in der Silhouette des Katapults, mit Gradskala auf dem Rücken (`app/src/assets/cat-*.png`). Die Symbole baut `python3 tools/icon.py`, die Logos mit Schriftzug `python3 tools/logo.py`. Nur ganzzahlig vergrößern.
- **Oberfläche:** Regeln und Begriffe in `docs/INTERFACE.md`, Bausteine in `app/src/ui.tsx`. Die Seiten zeigen fertige Sichten aus `sta-lab`.
- **Alte Protokolle bleiben gültig.** Einträge und Regeln nur ergänzen; eine strengere Regel macht vorhandene Projekte unlesbar.
- **Einträge der Kursleitung hängen nicht vom Stand der Projektleitung ab** (Ausnahme: Übertragung, sie nennt ihren Anschluss). Begründung in `log.rs`.
- **Auf dem Server nie je Internetadresse sperren.** Ein Kurs teilt sich eine. Protokolliert werden keine Adressen, Schlüssel oder Inhalte.
- **Zufall nur über `sta_stats::Rng`.** Reihenfolge der Würfe und simulierte Weiten müssen auf allen Laptops gleich sein; die Folge darf sich nie ändern.
- Keine Namen, Noten oder Musterlösungen im Repo, es ist öffentlich. Tests und Beispiele nutzen erfundene Zahlen, nie die aus den Aufgaben in PM_QM.

## Befehle

Rust liegt bei Homebrew außerhalb des Suchpfads: `export PATH=/opt/homebrew/opt/rustup/bin:$PATH`.

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
python3 scripts/set-version.py --check
cd app && npm run typecheck && npm run tauri dev
python3 tools/reference.py "<PM_QM>/02_Katapult-Versuch"      # nur, wenn sich Referenzfälle ändern
python3 tools/reference_sim.py "<PM_QM>/02_Katapult-Versuch"
```

Oberfläche im Browser gegen den echten Kern, je Person eine Brücke mit eigenem Ordner:

```bash
cargo build -p cat-apult --features bridge -p sta-server
CATAPULT_TOKEN=<mindestens 24 Zeichen> CATAPULT_DB=/tmp/server.sqlite CATAPULT_ADRESSE=127.0.0.1:8791 target/debug/sta-server
CATAPULT_BRIDGE_PORT=5191 CATAPULT_DATA_DIR=/tmp/ada target/debug/cat-apult
cd app && npx vite     # dann http://127.0.0.1:5183/?bridge=5191
```
