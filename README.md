# Statapult

Desktop-App für einen DMAIC-Versuch am selbst gebauten Katapult, für den Unterricht im Qualitätsmanagement. Gruppen planen, messen und werten gemeinsam aus; eine Übung mit simuliertem Katapult geht auch allein und ohne Netz.

> **Stand: im Aufbau.** Fertig sind Rechenkern und Simulator. Die App selbst zeigt bisher nur, dass sie den Rechenkern erreicht. Zusammenarbeit und Oberfläche folgen.

| Pfad | Inhalt |
| --- | --- |
| `crates/sta-stats/` | Rechenkern: Kennzahlen, Messsystemanalyse, Versuchspläne, Regression, Regelkarte, Fähigkeit |
| `crates/sta-sim/` | simuliertes Katapult mit Übungsszenarien |
| `app/` | Tauri-Hülle und Oberfläche (React, TypeScript) |
| `tools/` | Skripte, die Referenzwerte aus Python erzeugen |

## Entwickeln

Voraussetzungen: Rust (`brew install rustup`, die Fassung steht in `rust-toolchain.toml`), Node 22, unter macOS die Xcode Command Line Tools.

```bash
cargo test --workspace
cd app && npm install
npm run tauri dev
```

Muster und Teile stammen aus [Lamella](https://github.com/dozwa/lamella). Lizenz: MIT.
