//! Stufen und Schritte eines Projekts. Was hier steht, gilt auf allen Geräten gleich.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Define,
    Measure,
    Analyze,
    Improve,
    Control,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Template {
    /// Kurzübung für QM-Tag 1.
    Short,
    /// Alle fünf Stufen.
    Full,
}

/// Ein Arbeitsschritt. Er kann Angaben, Messwerte und eine Auswertung haben, auch mehreres zugleich.
#[derive(Debug, PartialEq, Serialize)]
pub struct Step {
    pub id: &'static str,
    pub title: &'static str,
    pub stage: Stage,
    /// Die Projektleitung trägt Angaben ein.
    pub form: bool,
    /// Die Dokumentation erfasst Messwerte.
    pub data: bool,
    /// Schritte, deren Angaben und Werte in die Auswertung eingehen. Leer: keine Auswertung.
    pub inputs: &'static [&'static str],
    /// Vor der Einordnung durch die App urteilt jede Person verdeckt.
    pub judged: bool,
}

const fn form(stage: Stage, id: &'static str, title: &'static str) -> Step {
    Step { id, title, stage, form: true, data: false, inputs: &[], judged: false }
}

const fn data(
    stage: Stage,
    id: &'static str,
    title: &'static str,
    inputs: &'static [&'static str],
    judged: bool,
) -> Step {
    Step { id, title, stage, form: false, data: true, inputs, judged }
}

const fn analysis(
    stage: Stage,
    id: &'static str,
    title: &'static str,
    inputs: &'static [&'static str],
    judged: bool,
) -> Step {
    Step { id, title, stage, form: false, data: false, inputs, judged }
}

use Stage::{Analyze, Control, Define, Improve, Measure};

static FULL: &[Step] = &[
    form(Define, "measuring_rule", "Messvorschrift"),
    form(Define, "factors", "Faktoren"),
    form(Define, "geometry", "Vermessung"),
    form(Define, "target", "Zielweite"),
    form(Define, "start_setting", "Anfangseinstellung"),
    data(Define, "test_throws", "Testwürfe", &["target", "test_throws"], true),
    form(Define, "charter", "Projektauftrag"),
    // Angaben: Bezugswert und wer misst.
    Step { form: true, ..data(Measure, "type1", "Messverfahren prüfen", &["type1"], false) },
    data(Measure, "gage_rr", "Messsystem prüfen", &["type1", "gage_rr"], true),
    data(Measure, "baseline", "Ausgangslage", &["target", "baseline"], true),
    form(Analyze, "design", "Versuchsplan"),
    data(Analyze, "trials", "Versuche", &[], false),
    analysis(Analyze, "model", "Modell", &["factors", "design", "trials"], true),
    form(Improve, "setting", "Einstellung"),
    analysis(Improve, "forecast", "Prognose", &["target", "factors", "design", "trials", "setting"], false),
    data(
        Improve,
        "confirmation",
        "Bestätigungswürfe",
        &["target", "factors", "design", "trials", "setting", "confirmation"],
        true,
    ),
    analysis(Control, "control_chart", "Regelkarte", &["confirmation"], true),
    analysis(Control, "capability", "Fähigkeit", &["target", "confirmation"], true),
    analysis(Control, "comparison", "Vorher und nachher", &["target", "baseline", "confirmation"], false),
    form(Control, "reflection", "Reflexion"),
];

static SHORT: &[Step] = &[
    data(Measure, "baseline", "Ausgangslage", &["baseline"], false),
    data(Analyze, "trials", "Versuche", &[], false),
    form(Analyze, "hand_effects", "Effekte von Hand"),
    analysis(Analyze, "model", "Modell", &["trials"], false),
    form(Improve, "setting", "Einstellung"),
    analysis(Improve, "forecast", "Prognose", &["trials", "setting"], false),
    data(Improve, "confirmation", "Bestätigungswürfe", &["trials", "setting", "confirmation"], true),
];

impl Template {
    pub fn steps(self) -> &'static [Step] {
        match self {
            Template::Short => SHORT,
            Template::Full => FULL,
        }
    }

    pub fn step(self, id: &str) -> Option<&'static Step> {
        self.steps().iter().find(|s| s.id == id)
    }

    /// Die Stufen in ihrer Reihenfolge.
    pub fn stages(self) -> Vec<Stage> {
        let mut stages: Vec<Stage> = self.steps().iter().map(|s| s.stage).collect();
        stages.dedup();
        stages
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flow_is_consistent() {
        for template in [Template::Short, Template::Full] {
            let steps = template.steps();
            for (i, step) in steps.iter().enumerate() {
                assert_eq!(steps.iter().filter(|s| s.id == step.id).count(), 1, "{} doppelt", step.id);
                assert!(!step.judged || !step.inputs.is_empty(), "{}: Urteil ohne Auswertung", step.id);
                for input in step.inputs {
                    let at = steps.iter().position(|s| s.id == *input).unwrap_or_else(|| panic!("{input} fehlt"));
                    assert!(at <= i, "{} braucht einen späteren Schritt", step.id);
                    assert!(steps[at].form || steps[at].data, "{input} hat nichts einzugeben");
                }
            }
            let stages = template.stages();
            assert!(stages.windows(2).all(|w| w[0] < w[1]));
        }
    }
}
