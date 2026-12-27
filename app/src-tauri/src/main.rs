//! Tauri-Hülle von Statapult: dünne Befehle über den Crates. Rechte und Prüfungen liegen im Kern.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Serialize;
use sta_stats::{FitOptions, Model, Observation, Term};

#[derive(Serialize)]
struct NamedEffect {
    name: &'static str,
    effect: f64,
}

#[derive(Serialize)]
struct EngineCheck {
    version: &'static str,
    effects: Vec<NamedEffect>,
}

/// Rechnet die Effekte eines erfundenen Beispiels (40, 60 und 10 cm).
#[tauri::command]
fn engine_check() -> Result<EngineCheck, String> {
    let data = [(-1.0, -1.0, 255.0), (1.0, -1.0, 285.0), (-1.0, 1.0, 305.0), (1.0, 1.0, 355.0)]
        .map(|(angle, bands, y)| Observation { coded: vec![angle, bands], block: 1, y });
    let model = Model::fit(&data, FitOptions::default()).map_err(|e| e.to_string())?;
    let effects = model
        .effects()
        .into_iter()
        .map(|e| {
            let name = match e.term {
                Term::Factor(0) => "Faktor A",
                Term::Factor(_) => "Faktor B",
                _ => "Wechselwirkung",
            };
            NamedEffect { name, effect: (e.effect * 10.0).round() / 10.0 }
        })
        .collect();
    Ok(EngineCheck { version: env!("CARGO_PKG_VERSION"), effects })
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![engine_check])
        .run(tauri::generate_context!())
        .expect("Statapult konnte nicht starten");
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_check_shows_the_known_effects() {
        let effects: Vec<f64> = super::engine_check().unwrap().effects.iter().map(|e| e.effect).collect();
        assert_eq!(effects, [60.0, 40.0, 10.0]);
    }
}
