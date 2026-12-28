//! Fragen für das verdeckte Urteil und die Einordnung der App. Die Grenzwerte stehen auch im QM-Methodenhandbuch.

use serde::Serialize;
use sta_core::{Result, State};

use crate::evaluate::{cm, evaluate, percent, truth, Evaluation, Truth, SIGNIFICANT};
use crate::invalid;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Choice {
    pub id: &'static str,
    pub label: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Question {
    pub text: &'static str,
    pub choices: &'static [Choice],
}

/// Was beim Aufdecken dazukommt.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Verdict {
    pub choice: &'static str,
    pub label: &'static str,
    pub text: String,
    /// Nur nach dem letzten Urteil der Übung.
    pub truth: Option<Truth>,
}

const fn choice(id: &'static str, label: &'static str) -> Choice {
    Choice { id, label }
}

static STEADY: &[Choice] = &[
    choice("good", "Ja, gleichmäßig genug"),
    choice("borderline", "Grenzwertig, erst die Einstellungen besser sichern"),
    choice("bad", "Nein, erst nachbessern"),
];
static TRUST: &[Choice] = &[
    choice("good", "Ja, ohne Einschränkung"),
    choice("borderline", "Bedingt, mit Vorsicht bei kleinen Unterschieden"),
    choice("bad", "Nein, erst die Messung verbessern"),
];
static HITS: &[Choice] = &[
    choice("both", "Lage und Streuung passen"),
    choice("spread", "Die Lage passt, die Streuung ist zu groß"),
    choice("location", "Die Streuung passt, die Lage nicht"),
    choice("neither", "Weder Lage noch Streuung passen"),
];
static USABLE: &[Choice] = &[
    choice("good", "Ja, es sagt neue Würfe gut vorher"),
    choice("borderline", "Mit Vorsicht, es bleibt viel unerklärt"),
    choice("bad", "Nein, damit lässt sich nichts vorhersagen"),
];
static CONFIRMED: &[Choice] = &[
    choice("confirmed", "Ja, die Prognose ist bestätigt"),
    choice("refuted", "Nein, die Prognose passt nicht"),
    choice("undecided", "Das lässt sich so nicht entscheiden"),
];
static STABLE: &[Choice] = &[
    choice("stable", "Ja, es gibt nur die übliche Streuung"),
    choice("unstable", "Nein, etwas Besonderes ist passiert"),
];
static CAPABLE: &[Choice] = &[
    choice("excellent", "Fähig auch nach Industriemaßstab"),
    choice("good", "Gut für ein selbst gebautes Katapult"),
    choice("improving", "Noch nicht fähig, aber nah dran"),
    choice("bad", "Nicht fähig"),
];

pub fn question(step: &str) -> Option<Question> {
    let (text, choices) = match step {
        "test_throws" => ("Wirft das Katapult gleichmäßig genug, um weiterzumachen?", STEADY),
        "gage_rr" => ("Könnt ihr eurer Messung trauen?", TRUST),
        "baseline" => ("Wie gut trifft das Katapult jetzt?", HITS),
        "model" => ("Taugt das Modell für eine Prognose?", USABLE),
        "confirmation" => ("Bestätigen die Würfe die Prognose?", CONFIRMED),
        "control_chart" => ("Läuft das Katapult stabil?", STABLE),
        "capability" => ("Trifft das Katapult dauerhaft in den Zielbereich?", CAPABLE),
        _ => return None,
    };
    Some(Question { text, choices })
}

/// Einordnung und Auflösung. Die Sicht zeigt sie erst, wenn alle geurteilt haben.
pub(crate) fn verdict(state: &State, step: &str) -> Result<Verdict> {
    let (id, text) = match evaluate(state, step)? {
        Evaluation::Series { series, .. } if step == "test_throws" => {
            let cv = series.summary.cv.unwrap_or(0.0);
            let id = if cv < 15.0 {
                "good"
            } else if cv <= 30.0 {
                "borderline"
            } else {
                "bad"
            };
            let value = percent(cv);
            (id, format!("Die Würfe streuen um {value} ihres Mittelwerts. Bis 15 % gilt das als gleichmäßig, über 30 % stimmt etwas am Katapult nicht."))
        }
        Evaluation::Series { series, target } => {
            let (mean, sd) = (series.summary.mean, series.summary.sd);
            let (located, narrow) = (target.contains(mean), 2.0 * sd <= target.tolerance);
            let id = match (located, narrow) {
                (true, true) => "both",
                (true, false) => "spread",
                (false, true) => "location",
                (false, false) => "neither",
            };
            let side = if located { "im Zielbereich" } else { "außerhalb des Zielbereichs" };
            let room = if narrow { "passt" } else { "passt nicht" };
            (id, format!("Der Mittelwert {} liegt {side}. Zwei Standardabweichungen sind {}, das {room} in die Toleranz von ± {}.", cm(mean), cm(2.0 * sd), cm(target.tolerance)))
        }
        Evaluation::Gage { grr, .. } => {
            let value = grr.percent_grr;
            let id = if value < 10.0 {
                "good"
            } else if value <= 30.0 {
                "borderline"
            } else {
                "bad"
            };
            let who = match grr.var_reproducibility > grr.var_repeatability {
                true => "Der größere Teil kommt von Unterschieden zwischen den Personen.",
                false => "Der größere Teil kommt vom Ablesen selbst, nicht von Unterschieden zwischen den Personen.",
            };
            (id, format!("Das Messen macht {} der Streuung aus (%GRR). Unter 10 % ist das unbedenklich, über 30 % zu viel. {who}", percent(value)))
        }
        Evaluation::Model { r2_predicted, p_lack_of_fit, .. } => {
            let value = r2_predicted.unwrap_or(0.0);
            let id = if value >= 0.8 {
                "good"
            } else if value >= 0.5 {
                "borderline"
            } else {
                "bad"
            };
            let mut text = format!("Von den Unterschieden zwischen Würfen, die es nicht kennt, sagt das Modell {} richtig vorher. Ab 80 % ist das gut, unter 50 % zu wenig.", percent(100.0 * value.max(0.0)));
            if p_lack_of_fit.is_some_and(|p| p < SIGNIFICANT) {
                text.push_str(
                    " Es weicht aber stärker ab, als die Streuung gleicher Würfe erklärt: Irgendetwas fehlt ihm.",
                );
            }
            (id, text)
        }
        Evaluation::Confirmation { series, mean_range: (low, high), .. } => {
            let mean = series.summary.mean;
            let range = format!("{} bis {}", cm(low), cm(high));
            match (low..=high).contains(&mean) {
                true => ("confirmed", format!("Der Mittelwert {} liegt im erwarteten Bereich von {range}. Die Würfe passen zum Modell.", cm(mean))),
                false => ("refuted", format!("Der Mittelwert {} liegt außerhalb des erwarteten Bereichs von {range}. Bei richtigem Modell käme das nur in etwa 5 von 100 Fällen vor.", cm(mean))),
            }
        }
        Evaluation::Chart { chart, numbers, .. } => {
            if chart.stable {
                ("stable", "Kein Wurf liegt außerhalb der Eingriffsgrenzen, kein Sprung ist zu groß, und es gibt keine acht Würfe in Folge auf einer Seite der Mitte.".to_string())
            } else {
                let names = |of: &[usize], shift: usize| {
                    of.iter().map(|i| numbers[i + shift].to_string()).collect::<Vec<_>>().join(", ")
                };
                let mut why = Vec::new();
                if !chart.outside.is_empty() {
                    why.push(format!("Außerhalb der Eingriffsgrenzen: Wurf {}.", names(&chart.outside, 0)));
                }
                if !chart.ranges_outside.is_empty() {
                    why.push(format!("Ungewöhnlicher Sprung vor Wurf {}.", names(&chart.ranges_outside, 1)));
                }
                if !chart.runs.is_empty() {
                    why.push(format!(
                        "Acht oder mehr Würfe in Folge auf einer Seite der Mitte, bis Wurf {}.",
                        names(&chart.runs[chart.runs.len() - 1..], 0)
                    ));
                }
                ("unstable", why.join(" "))
            }
        }
        Evaluation::Capability { capability, .. } => {
            let cpk = capability.cpk;
            let id = match cpk {
                c if c >= 1.33 => "excellent",
                c if c >= 1.0 => "good",
                c if c >= 0.67 => "improving",
                _ => "bad",
            };
            let number = |v: f64| format!("{v:.2}").replace('.', ",").replace('-', "−");
            let mut text = format!(
                "Cpk ist {}. Die Industrie verlangt 1,33, für ein selbst gebautes Katapult ist 1,0 gut.",
                number(cpk)
            );
            if capability.cp - cpk > 0.2 {
                text.push_str(&format!(" Besser zentriert wären {} möglich (Cp).", number(capability.cp)));
            }
            (id, text)
        }
        _ => return Err(invalid("Hier gibt es nichts einzuordnen.")),
    };
    let known = question(step).and_then(|q| q.choices.iter().find(|c| c.id == id));
    let label = known.ok_or_else(|| invalid("Zu diesem Schritt gibt es keine Frage."))?.label;
    // Aufgelöst wird die Übung erst mit dem letzten Urteil, sonst verriete sie die Antwort auf die folgenden.
    let last = state.assignment.template.steps().iter().rfind(|s| s.judged).map(|s| s.id);
    let truth = if last == Some(step) { truth(state)? } else { None };
    Ok(Verdict { choice: id, label, text, truth })
}

#[cfg(test)]
mod tests {
    use sta_core::Template;

    use super::question;

    #[test]
    fn every_judged_step_has_a_question() {
        for template in [Template::Short, Template::Full] {
            for step in template.steps() {
                assert!(!step.judged || question(step.id).is_some(), "{}", step.id);
            }
        }
    }
}
