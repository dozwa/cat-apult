# CLAUDE.md

Statapult ist die Desktop-App (Rust, Tauri 2, React) für den DMAIC-Versuch am Katapult im Modul Qualitätsmanagement. Sie löst ein Jupyter-Notebook ab. Die Lehrunterlagen liegen im privaten Repo PM_QM.

## Regeln

- Prosa, Kommentare, Oberfläche und Commits auf Deutsch, Bezeichner im Code auf Englisch (wie in Lamella).
- **Fachlogik nur in den Crates**, nie in der Oberfläche oder der Tauri-Hülle.
- **Der Rechenkern hat eine Referenz.** Weicht er vom Notebook ab, gehört die Abweichung in `crates/sta-stats/README.md` und ein Test in `tests/behaviour.rs`.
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
