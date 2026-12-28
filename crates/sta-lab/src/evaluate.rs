//! Auswertung je Schritt. Jedes Gerät rechnet selbst; im Protokoll stehen nur die Hauptergebnisse zum Vergleich.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::Value;
use sta_core::{Result, Scenario, State};
use sta_sim::Settings;
use sta_stats::{summarize, FitOptions, Model, Observation, Prediction, Summary, Term};

use crate::exercise::{chosen, coded, describe, plan, planned, uncoded, Setting, Target, KEYS, LEVELS, TARGET};
use crate::{conflict, invalid};

/// Fassung der Auswertung. Sie steht bei jedem Ergebnis im Protokoll und ändert sich, sobald etwas anders gerechnet wird.
pub const ENGINE: &str = "sta-lab 1";
/// Bis zu dieser Abweichung gilt ein von Hand gerechneter Effekt als richtig: Zwischenergebnisse werden gerundet.
const BY_HAND: f64 = 1.0;
const SIGNIFICANT: f64 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Measured {
    pub number: u32,
    pub cm: f64,
}

/// Wie der Wert von Hand zum gerechneten passt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Check {
    Right,
    Sign,
    Half,
    Double,
    Off,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct EffectLine {
    pub name: String,
    pub cm: f64,
    /// Hebt sich der Effekt von der Streuung ab?
    pub clear: bool,
    pub p: Option<f64>,
    pub by_hand: Option<f64>,
    pub check: Option<Check>,
}

/// Eine Kombination des Plans mit ihren Würfen.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Cell {
    pub setting: Vec<Setting>,
    /// Hohe Stufe je Faktor?
    pub high: [bool; 2],
    pub values: Vec<f64>,
    pub mean: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Choice {
    Confirmed,
    Refuted,
    Undecided,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Evaluation {
    Baseline {
        values: Vec<Measured>,
        summary: Summary,
        target: Target,
        inside: usize,
    },
    Model {
        effects: Vec<EffectLine>,
        cells: Vec<Cell>,
        sigma: Option<f64>,
        r2: f64,
    },
    Forecast {
        setting: Vec<Setting>,
        prediction: Prediction,
        target: Target,
        inside: bool,
    },
    Confirmation {
        values: Vec<Measured>,
        summary: Summary,
        prediction: Prediction,
        mean_range: (f64, f64),
        target: Target,
        inside: usize,
    },
}

/// Was beim Aufdecken dazukommt: Einordnung der App und was das simulierte Katapult wirklich tut.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Verdict {
    pub choice: Choice,
    pub text: String,
    /// Wahre Effekte: Name, wahr, geschätzt.
    pub truth: Vec<(String, f64, f64)>,
    pub scenario: &'static str,
}

/// Ergebnis der Suche nach einer Einstellung.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Solved {
    /// Rechnerische Lösung; fehlt, wenn das Ziel so nicht zu erreichen ist.
    pub exact: Option<f64>,
    /// Auf die Teilung des Katapults gerundet.
    pub value: Option<f64>,
    /// Weiten, die mit diesem Faktor allein erreichbar sind.
    pub low: f64,
    pub high: f64,
}

fn values(state: &State, step: &str) -> Result<Vec<Measured>> {
    let rows = state.rows.get(step);
    let found: Vec<Measured> = rows
        .into_iter()
        .flatten()
        .filter(|((number, _), _)| *number <= planned(state, step))
        .map(|((number, _), m)| Measured { number: *number, cm: m.mm as f64 / 10.0 })
        .collect();
    let missing = planned(state, step) as usize - found.len().min(planned(state, step) as usize);
    match missing {
        0 => Ok(found),
        1 => Err(conflict("Es fehlt noch 1 Wurf.")),
        n => Err(conflict(format!("Es fehlen noch {n} Würfe."))),
    }
}

fn numbers(values: &[Measured]) -> Vec<f64> {
    values.iter().map(|v| v.cm).collect()
}

fn stats<T>(result: sta_stats::Result<T>) -> Result<T> {
    result.map_err(|e| invalid(e.to_string()))
}

fn model(state: &State) -> Result<Model> {
    let plan = plan(state)?;
    let data: Vec<Observation> = values(state, "trials")?
        .iter()
        .map(|v| Observation { coded: coded(plan[v.number as usize - 1]).to_vec(), block: 1, y: v.cm })
        .collect();
    stats(Model::fit(&data, FitOptions::default()))
}

/// Die Würfe des Plans nach Kombination geordnet, für die Rechnung von Hand.
pub(crate) fn cells(state: &State) -> Result<Vec<Cell>> {
    let (plan, values) = (plan(state)?, values(state, "trials")?);
    let mut cells = Vec::new();
    for high in [[false, false], [true, false], [false, true], [true, true]] {
        let setting: [f64; 2] = std::array::from_fn(|i| uncoded(i, if high[i] { 1.0 } else { -1.0 }));
        let of: Vec<f64> = values.iter().filter(|v| plan[v.number as usize - 1] == setting).map(|v| v.cm).collect();
        cells.push(Cell { setting: describe(setting), high, mean: sta_stats::mean(&of), values: of });
    }
    Ok(cells)
}

fn terms() -> [(Term, String, &'static str); 3] {
    let name = |i: usize| LEVELS[i].0.info().name.to_string();
    [
        (Term::Factor(0), name(0), "a"),
        (Term::Factor(1), name(1), "b"),
        (Term::Interaction(0, 1), "Wechselwirkung".to_string(), "ab"),
    ]
}

fn compare(by_hand: f64, cm: f64) -> Check {
    let near = |other: f64| (by_hand - other).abs() <= BY_HAND;
    match () {
        _ if near(cm) => Check::Right,
        _ if near(-cm) => Check::Sign,
        _ if near(cm / 2.0) => Check::Half,
        _ if near(cm * 2.0) => Check::Double,
        _ => Check::Off,
    }
}

fn effect(model: &Model, term: Term) -> (f64, Option<f64>) {
    model.coefficient(term).map_or((0.0, None), |c| (2.0 * c.value, c.p))
}

pub fn evaluate(state: &State, step: &str) -> Result<Evaluation> {
    crate::exercise::supported(state)?;
    let inside = |values: &[Measured]| values.iter().filter(|v| (v.cm - TARGET.cm).abs() <= TARGET.tolerance).count();
    match step {
        "baseline" => {
            let values = values(state, step)?;
            let summary = stats(summarize(&numbers(&values)))?;
            Ok(Evaluation::Baseline { inside: inside(&values), values, summary, target: TARGET })
        }
        "model" => {
            let model = model(state)?;
            let by_hand = state.forms.get("hand_effects");
            let effects = terms()
                .into_iter()
                .map(|(term, name, key)| {
                    let (cm, p) = effect(&model, term);
                    let hand = by_hand.and_then(|f| f.get(key)).and_then(Value::as_i64).map(|v| v as f64 / 1000.0);
                    let clear = p.is_some_and(|p| p < SIGNIFICANT);
                    EffectLine { name, cm, clear, p, by_hand: hand, check: hand.map(|h| compare(h, cm)) }
                })
                .collect();
            Ok(Evaluation::Model { effects, cells: cells(state)?, sigma: model.sigma, r2: model.r2 })
        }
        "forecast" => {
            let setting = chosen(state)?;
            let prediction = stats(model(state)?.predict(&coded(setting)))?;
            let inside =
                prediction.pi_low >= TARGET.cm - TARGET.tolerance && prediction.pi_high <= TARGET.cm + TARGET.tolerance;
            Ok(Evaluation::Forecast { setting: describe(setting), prediction, target: TARGET, inside })
        }
        "confirmation" => {
            let values = values(state, step)?;
            let summary = stats(summarize(&numbers(&values)))?;
            let prediction = stats(model(state)?.predict(&coded(chosen(state)?)))?;
            let mean_range = prediction.interval_for_mean_of(values.len());
            let inside = inside(&values);
            Ok(Evaluation::Confirmation { values, summary, prediction, mean_range, target: TARGET, inside })
        }
        _ => Err(invalid("Dieser Schritt hat keine Auswertung.")),
    }
}

/// Hauptergebnisse in Tausendsteln, wie sie im Protokoll stehen.
pub fn results(evaluation: &Evaluation) -> BTreeMap<String, i64> {
    let mut out = BTreeMap::new();
    let mut put = |key: &str, value: f64| out.insert(key.to_string(), (value * 1000.0).round() as i64);
    match evaluation {
        Evaluation::Baseline { summary, .. } => {
            put("mean", summary.mean);
            put("sd", summary.sd);
        }
        Evaluation::Model { effects, r2, .. } => {
            for (line, (.., key)) in effects.iter().zip(terms()) {
                put(key, line.cm);
            }
            put("r2", *r2);
        }
        Evaluation::Forecast { prediction, .. } => {
            put("value", prediction.value);
            put("low", prediction.pi_low);
            put("high", prediction.pi_high);
        }
        Evaluation::Confirmation { summary, mean_range, .. } => {
            put("mean", summary.mean);
            put("low", mean_range.0);
            put("high", mean_range.1);
        }
    }
    out
}

fn measured_by(state: &State) -> usize {
    let from: BTreeSet<_> = state.rows.values().flatten().map(|(_, m)| &m.from).collect();
    from.len()
}

/// Einordnung und Auflösung. Die Sicht zeigt sie erst, wenn alle geurteilt haben.
pub(crate) fn verdict(state: &State) -> Result<Verdict> {
    let Evaluation::Confirmation { summary, mean_range: (low, high), .. } = evaluate(state, "confirmation")? else {
        return Err(invalid("Hier gibt es nichts einzuordnen."));
    };
    let fits = (low..=high).contains(&summary.mean);
    let cm = |v: f64| format!("{v:.1}").replace('.', ",");
    let range = format!("{} bis {} cm", cm(low), cm(high));
    let mean = cm(summary.mean);
    let (choice, text) = match fits {
        true => (
            Choice::Confirmed,
            format!("Der Mittelwert {mean} cm liegt im erwarteten Bereich von {range}. Die Würfe passen zum Modell."),
        ),
        false => (
            Choice::Refuted,
            format!(
                "Der Mittelwert {mean} cm liegt außerhalb des erwarteten Bereichs von {range}. Bei richtigem Modell \
                 käme das nur in etwa 5 von 100 Fällen vor."
            ),
        ),
    };
    let truth = sta_sim::truth(&LEVELS, &Settings::default());
    let model = model(state)?;
    let truth = terms()
        .into_iter()
        .zip([truth.main[0], truth.main[1], truth.together[0].2])
        .map(|((term, name, _), true_cm)| (name, true_cm, effect(&model, term).0))
        .collect();
    let scenario = match state.scenario {
        Scenario::Normal => "Das Katapult hat die ganze Zeit gleich gearbeitet. Es gab nur die übliche Streuung.",
        Scenario::FadingRubber => "Das Gummi hat nachgelassen: In jeder Reihe flog jeder Wurf etwas kürzer als der davor.",
        Scenario::RubberChange => "Nach der Hälfte jeder Reihe wurde das Gummi gewechselt. Ab da flog der Ball weiter.",
        Scenario::BiasedPerson if measured_by(state) > 1 => "Die zweite Dokumentation hat immer etwas zu weit gemessen.",
        Scenario::BiasedPerson => {
            "Eine zweite messende Person hätte immer etwas zu weit gemessen. Bei euch hat nur eine Person gemessen, deshalb blieb das ohne Folgen."
        }
    };
    Ok(Verdict { choice, text, truth, scenario })
}

/// Sucht zu einer festen Einstellung des einen Faktors die passende des anderen.
pub fn solve(state: &State, fixed: usize, value: f64) -> Result<Solved> {
    if fixed > 1 || !(LEVELS[fixed].1..=LEVELS[fixed].2).contains(&value) {
        return Err(invalid("Der feste Wert liegt außerhalb des getesteten Bereichs."));
    }
    let free = 1 - fixed;
    let mut at = [0.0; 2];
    at[fixed] = value;
    at[free] = uncoded(free, 0.0);
    let solution = stats(model(state)?.solve(&coded(at), free, TARGET.cm))?;
    let exact = solution.coded.map(|c| uncoded(free, c));
    let step = LEVELS[free].0.info().step;
    let value = exact.map(|e| ((e / step).round() * step).clamp(LEVELS[free].1, LEVELS[free].2));
    Ok(Solved { exact, value, low: solution.low, high: solution.high })
}

pub(crate) fn check_hand(form: &Value) -> Result<()> {
    for (_, name, key) in terms() {
        let value = form.get(key).and_then(Value::as_i64).ok_or_else(|| invalid(format!("{name} fehlt.")))?;
        if value.abs() > 1_000_000 {
            return Err(invalid(format!("{name}: Ein Effekt über 10 m kann nicht stimmen.")));
        }
    }
    debug_assert_eq!(KEYS.len(), 2);
    Ok(())
}
