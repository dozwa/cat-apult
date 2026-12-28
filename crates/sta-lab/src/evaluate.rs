//! Auswertung je Schritt. Jedes Gerät rechnet selbst; im Protokoll stehen nur die Hauptergebnisse zum Vergleich.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use sta_core::{Result, Scenario, State, Template};
use sta_sim::Settings;

use sta_stats::{
    capability, control_chart, gage_rr, prune, shapiro_wilk, summarize, type1, Capability, ControlChart, FitOptions,
    GageRr, Model, Observation, Prediction, PruneStep, Reading, Summary, Term,
};

use crate::setup::{
    chosen, de, describe, design, factors, fixed, measuring, slots, target, thousandths, FactorSpec, Setting, Target,
};
use crate::{conflict, invalid};

/// Fassung der Auswertung. Sie steht bei jedem Ergebnis im Protokoll und ändert sich, sobald etwas anders gerechnet
/// wird.
pub const ENGINE: &str = "sta-lab 2";
/// Bis zu dieser Abweichung gilt ein von Hand gerechneter Effekt als richtig: Zwischenergebnisse werden gerundet.
const BY_HAND: f64 = 1.0;
pub(crate) const SIGNIFICANT: f64 = 0.05;
/// Darunter erkennt der Test auf Normalverteilung kaum etwas.
const FEWEST_FOR_SHAPIRO: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Measured {
    pub number: u32,
    pub cm: f64,
}

/// Eine Reihe von Würfen an derselben Einstellung.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Series {
    pub values: Vec<Measured>,
    /// Nummern der Fehlwürfe. Sie gehen in keine Rechnung ein.
    pub misses: Vec<u32>,
    pub summary: Summary,
    /// Gültige Würfe im Zielbereich.
    pub inside: usize,
    /// p-Wert des Tests auf Normalverteilung; fehlt bei wenigen oder gleichen Würfen.
    pub normal: Option<f64>,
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
    /// Im Modell, mit dem vorhergesagt wird?
    pub kept: bool,
    pub by_hand: Option<f64>,
    pub check: Option<Check>,
}

/// Eine Kombination zweier Faktoren mit ihren Würfen.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Cell {
    pub setting: Vec<Setting>,
    /// Hohe Stufe je Faktor?
    pub high: [bool; 2],
    pub values: Vec<f64>,
    pub mean: f64,
}

/// Ein Term der Gleichung, mit der vorhergesagt wird.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Coefficient {
    pub name: String,
    pub value: f64,
    pub se: Option<f64>,
    pub p: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Residual {
    pub number: u32,
    pub fitted: f64,
    pub residual: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PersonLine {
    pub name: String,
    pub mean: f64,
    pub bias: f64,
    pub repeatability: f64,
}

/// Vorher oder nachher.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Side {
    pub setting: Vec<Setting>,
    pub series: Series,
    pub capability: Option<Capability>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Evaluation {
    /// Testwürfe und Ausgangslage.
    Series {
        series: Series,
        target: Target,
    },
    Type1 {
        reference: f64,
        persons: Vec<PersonLine>,
    },
    Gage {
        persons: Vec<String>,
        /// Je Wurf die Werte der Personen.
        rows: Vec<Vec<Option<f64>>>,
        grr: GageRr,
    },
    Model {
        effects: Vec<EffectLine>,
        /// Die vier Kombinationen des stärksten Paares, für das Diagramm mit zwei Linien.
        cells: Vec<Cell>,
        sigma: Option<f64>,
        r2: f64,
        r2_predicted: Option<f64>,
        /// Weicht das Modell stärker ab, als die Streuung gleicher Würfe erklärt?
        p_lack_of_fit: Option<f64>,
        p_curvature: Option<f64>,
        residuals: Vec<Residual>,
        coefficients: Vec<Coefficient>,
        /// Die Gleichung in kodierten Stufen: tief −1, hoch +1.
        equation: String,
        /// Was beim Ausdünnen geschah, und was sonst auffällt.
        notes: Vec<String>,
    },
    Forecast {
        setting: Vec<Setting>,
        prediction: Prediction,
        target: Target,
        inside: bool,
    },
    Confirmation {
        series: Series,
        prediction: Prediction,
        mean_range: (f64, f64),
        target: Target,
    },
    Chart {
        numbers: Vec<u32>,
        values: Vec<f64>,
        chart: ControlChart,
    },
    Capability {
        series: Series,
        capability: Capability,
        target: Target,
    },
    Comparison {
        before: Box<Side>,
        after: Box<Side>,
        target: Target,
    },
}

/// Eine einstellbare Einstellung und was das Modell dafür erwartet.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Suggestion {
    /// Werte in der Reihenfolge der Faktoren.
    pub values: Vec<f64>,
    pub cm: f64,
}

/// Ergebnis der Suche nach einem Faktor, wenn die anderen feststehen.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Solved {
    /// Rechnerische Lösung; fehlt, wenn das Ziel so nicht zu erreichen ist.
    pub exact: Option<f64>,
    /// Die nächsten einstellbaren Werte darunter und darüber, der bessere zuerst.
    pub choices: Vec<(f64, f64)>,
    /// Weiten, die mit diesem Faktor allein erreichbar sind.
    pub low: f64,
    pub high: f64,
}

pub(crate) fn stats<T>(result: sta_stats::Result<T>) -> Result<T> {
    result.map_err(|e| invalid(e.to_string()))
}

/// Alle Werte eines Schritts. Fehlt noch etwas, sagt der Fehler, wie viel.
fn readings(state: &State, step: &str) -> Result<BTreeMap<(u32, u32), Option<f64>>> {
    let slots = slots(state, step);
    let rows = state.rows.get(step);
    let found: BTreeMap<_, _> = slots
        .iter()
        .filter_map(|key| rows.and_then(|r| r.get(key)).map(|m| (*key, m.mm.map(|mm| mm as f64 / 10.0))))
        .collect();
    match (slots.len(), slots.len() - found.len()) {
        (0, _) => Err(conflict("Für diesen Schritt fehlen noch Angaben.")),
        (_, 0) => Ok(found),
        (_, 1) => Err(conflict("Es fehlt noch 1 Wert.")),
        (_, n) => Err(conflict(format!("Es fehlen noch {n} Werte."))),
    }
}

fn series(state: &State, step: &str) -> Result<Series> {
    let all = readings(state, step)?;
    let target = target(state)?;
    let values: Vec<Measured> = all.iter().filter_map(|((n, _), v)| v.map(|cm| Measured { number: *n, cm })).collect();
    let misses: Vec<u32> = all.iter().filter(|(_, v)| v.is_none()).map(|((n, _), _)| *n).collect();
    if values.len() < 2 {
        return Err(conflict("Es gibt zu wenige gültige Würfe."));
    }
    let numbers: Vec<f64> = values.iter().map(|v| v.cm).collect();
    let normal = (numbers.len() >= FEWEST_FOR_SHAPIRO).then(|| shapiro_wilk(&numbers).ok().map(|s| s.p)).flatten();
    Ok(Series {
        inside: numbers.iter().filter(|v| target.contains(**v)).count(),
        summary: stats(summarize(&numbers))?,
        normal,
        misses,
        values,
    })
}

fn cm_of(series: &Series) -> Vec<f64> {
    series.values.iter().map(|v| v.cm).collect()
}

struct Trials {
    factors: Vec<FactorSpec>,
    data: Vec<Observation>,
    numbers: Vec<u32>,
    misses: Vec<u32>,
    /// Kombinationen des Plans, zu denen es keinen gültigen Wurf gibt.
    empty: usize,
}

fn trials(state: &State) -> Result<Trials> {
    let (factors, design) = (factors(state)?, design(state)?);
    let all = readings(state, "trials")?;
    let mut t = Trials { factors, data: Vec::new(), numbers: Vec::new(), misses: Vec::new(), empty: 0 };
    let key = |coded: &[f64]| coded.iter().map(|c| c.round() as i8).collect::<Vec<_>>();
    let (mut planned, mut valid) = (BTreeSet::new(), BTreeSet::new());
    for run in &design.runs {
        planned.insert(key(&run.coded));
        match all[&(run.number as u32, 0)] {
            None => t.misses.push(run.number as u32),
            Some(y) => {
                valid.insert(key(&run.coded));
                t.numbers.push(run.number as u32);
                t.data.push(Observation { coded: run.coded.clone(), block: run.block, y });
            }
        }
    }
    t.empty = planned.len() - valid.len();
    Ok(t)
}

fn full_model(t: &Trials) -> Result<Model> {
    stats(Model::fit(&t.data, FitOptions::default()))
}

/// Das Modell, mit dem vorhergesagt wird. Die Kurzübung behält alle Effekte, damit sich nichts ändert, was von Hand
/// gerechnet wurde; sonst fliegt heraus, was sich nicht von der Streuung abhebt.
pub(crate) fn model(state: &State) -> Result<(Vec<FactorSpec>, Model)> {
    let t = trials(state)?;
    let full = full_model(&t)?;
    let model = match state.assignment.template {
        Template::Short => full,
        Template::Full => prune(&full, SIGNIFICANT).0,
    };
    Ok((t.factors, model))
}

fn term_name(factors: &[FactorSpec], term: Term) -> String {
    match term {
        Term::Mean => "Mittelwert".into(),
        Term::Block => "Block".into(),
        Term::Factor(i) => factors[i].name.clone(),
        Term::Interaction(..) if factors.len() == 2 => "Wechselwirkung".into(),
        Term::Interaction(i, j) => format!("{} × {}", factors[i].name, factors[j].name),
        Term::Square(i) => format!("Krümmung von {}", factors[i].name),
        Term::Curvature => "Krümmung".into(),
    }
}

/// Die Würfe eines Faktorpaares nach Kombination geordnet, ohne Mittelpunkte.
fn cells(t: &Trials, (i, j): (usize, usize)) -> Vec<Cell> {
    let combinations = [[false, false], [true, false], [false, true], [true, true]];
    let sign = |high: bool| if high { 1.0 } else { -1.0 };
    let cell = |high: [bool; 2]| {
        let at = |o: &&Observation| o.coded[i] == sign(high[0]) && o.coded[j] == sign(high[1]);
        let values: Vec<f64> = t.data.iter().filter(at).map(|o| o.y).collect();
        let pair = [t.factors[i].clone(), t.factors[j].clone()];
        let setting = describe(&pair, &[pair[0].value(sign(high[0])), pair[1].value(sign(high[1]))]);
        Cell { setting, high, mean: sta_stats::mean(&values), values }
    };
    let cells: Vec<Cell> = combinations.into_iter().map(cell).collect();
    // Ohne gültigen Wurf in einer Ecke gibt es kein Bild.
    if cells.iter().any(|c| c.values.is_empty()) {
        return Vec::new();
    }
    cells
}

/// Für die Rechnung von Hand in der Kurzübung.
pub(crate) fn combinations(state: &State) -> Result<Vec<Cell>> {
    Ok(cells(&trials(state)?, (0, 1)))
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

/// So heißen die von Hand gerechneten Effekte in ihrem Formular.
pub(crate) fn hand_key(term: Term) -> &'static str {
    match term {
        Term::Factor(0) => "a",
        Term::Factor(_) => "b",
        _ => "ab",
    }
}

fn evaluate_model(state: &State) -> Result<Evaluation> {
    let t = trials(state)?;
    let full = full_model(&t)?;
    let short = state.assignment.template == Template::Short;
    let (model, steps) = if short { (full.clone(), Vec::new()) } else { prune(&full, SIGNIFICANT) };
    let p = |x: f64| {
        if x < 0.001 {
            "p < 0,001".to_string()
        } else {
            format!("p = {}", format!("{x:.3}").replace('.', ","))
        }
    };
    // Was entfernt wurde, steht mit seinem p-Wert in der Tabelle der Effekte; hier nur, was dort nicht zu sehen ist.
    let mut notes: Vec<String> = steps
        .iter()
        .filter_map(|step| match step {
            PruneStep::Protected { term, p: value, by } => Some(format!(
                "{} bleibt trotz {}, weil {} ihn braucht.",
                term_name(&t.factors, *term),
                p(*value),
                term_name(&t.factors, *by)
            )),
            PruneStep::Removed { .. } => None,
        })
        .collect();
    let removed = |term: Term| {
        steps.iter().find_map(|s| match s {
            PruneStep::Removed { term: t, p } if *t == term => Some(*p),
            _ => None,
        })
    };
    if !model.inseparable.is_empty() {
        let names: Vec<String> = model.inseparable.iter().map(|x| term_name(&t.factors, *x)).collect();
        notes.push(format!("Nicht zu trennen und deshalb nicht im Modell: {}.", names.join(", ")));
    }
    if !t.misses.is_empty() {
        let count = if t.misses.len() == 1 {
            "1 Fehlwurf zählt".to_string()
        } else {
            format!("{} Fehlwürfe zählen", t.misses.len())
        };
        notes.push(format!("{count} nicht mit."));
    }
    if t.empty > 0 {
        let which = if t.empty == 1 { "einer Kombination".to_string() } else { format!("{} Kombinationen", t.empty) };
        notes.push(format!("Zu {which} gibt es keinen gültigen Wurf. Dort ist das Modell nur eine Vermutung."));
    }
    let hand = state.forms.get("hand_effects");
    let line = |term: Term, value: f64, value_p: Option<f64>| {
        let cm = 2.0 * value;
        let by_hand = hand.filter(|_| short).and_then(|f| thousandths(f, hand_key(term)));
        EffectLine {
            name: term_name(&t.factors, term),
            cm,
            clear: value_p.is_some_and(|p| p < SIGNIFICANT),
            p: value_p,
            kept: model.coefficient(term).is_some(),
            by_hand,
            check: by_hand.map(|h| compare(h, cm)),
        }
    };
    // Was im Modell blieb, mit dessen Zahlen; das Entfernte mit denen vor dem Ausdünnen.
    let mut effects: Vec<(Term, EffectLine)> = full
        .coefficients
        .iter()
        .filter(|c| matches!(c.term, Term::Factor(_) | Term::Interaction(..)))
        .map(|c| {
            let c = model.coefficient(c.term).unwrap_or(c);
            (c.term, line(c.term, c.value, removed(c.term).or(c.p)))
        })
        .collect();
    if !short {
        effects.sort_by(|a, b| b.1.kept.cmp(&a.1.kept).then(b.1.cm.abs().total_cmp(&a.1.cm.abs())));
    }
    // Das Paar mit der stärksten Wechselwirkung, sonst die beiden stärksten Faktoren.
    let strongest = effects.iter().find_map(|(term, e)| match term {
        Term::Interaction(i, j) if e.kept => Some((*i, *j)),
        _ => None,
    });
    let pair = strongest.unwrap_or_else(|| {
        let mut top = effects.iter().filter_map(|(term, _)| if let Term::Factor(i) = term { Some(*i) } else { None });
        let (i, j) = (top.next().unwrap_or(0), top.next().unwrap_or(1));
        (i.min(j), i.max(j))
    });
    let coefficients: Vec<Coefficient> = model
        .coefficients
        .iter()
        .map(|c| Coefficient { name: term_name(&t.factors, c.term), value: c.value, se: c.se, p: c.p })
        .collect();
    let part = |c: &Coefficient| {
        let sign = if c.value < 0.0 { "−" } else { "+" };
        format!(" {sign} {} · {}", format!("{:.1}", c.value.abs()).replace('.', ","), c.name)
    };
    let equation = format!(
        "Weite in cm = {}{}",
        format!("{:.1}", coefficients[0].value).replace('.', ","),
        coefficients[1..].iter().map(part).collect::<String>()
    );
    let residuals = t.numbers.iter().zip(model.fitted.iter().zip(&model.residuals));
    Ok(Evaluation::Model {
        cells: cells(&t, pair),
        sigma: model.sigma,
        r2: model.r2,
        r2_predicted: model.press().map(|p| p.r2_predicted),
        p_lack_of_fit: model.lack_of_fit().map(|l| l.p),
        p_curvature: model.p_curvature,
        residuals: residuals.map(|(n, (f, r))| Residual { number: *n, fitted: *f, residual: *r }).collect(),
        effects: effects.into_iter().map(|(_, e)| e).collect(),
        coefficients,
        equation,
        notes,
    })
}

fn code(factors: &[FactorSpec], values: &[f64]) -> Vec<f64> {
    factors.iter().zip(values).map(|(f, v)| f.code(*v)).collect()
}

fn forecast(state: &State) -> Result<(Vec<Setting>, Prediction)> {
    let (factors, model) = model(state)?;
    let setting = chosen(state)?;
    Ok((describe(&factors, &setting), stats(model.predict(&code(&factors, &setting)))?))
}

pub fn evaluate(state: &State, step: &str) -> Result<Evaluation> {
    match step {
        "test_throws" | "baseline" => Ok(Evaluation::Series { series: series(state, step)?, target: target(state)? }),
        "type1" => {
            let all = readings(state, step)?;
            let (reference, names) = measuring(state)?;
            let line = |(i, name): (usize, String)| {
                let own: Vec<f64> = all.iter().filter(|((_, p), _)| *p as usize == i).filter_map(|(_, v)| *v).collect();
                let t = stats(type1(&own, reference))?;
                Ok(PersonLine { name, mean: t.mean, bias: t.bias, repeatability: t.repeatability })
            };
            let persons = names.into_iter().enumerate().map(line).collect::<Result<_>>()?;
            Ok(Evaluation::Type1 { reference, persons })
        }
        "gage_rr" => {
            let all = readings(state, step)?;
            let (_, persons) = measuring(state)?;
            let values = all
                .iter()
                .filter_map(|((n, p), v)| v.map(|value| Reading { part: *n as usize, person: *p as usize, value }));
            let grr = stats(gage_rr(&values.collect::<Vec<_>>()))?;
            let rows =
                (1..=10).map(|n| (0..persons.len() as u32).map(|p| all.get(&(n, p)).copied().flatten()).collect());
            Ok(Evaluation::Gage { rows: rows.collect(), persons, grr })
        }
        "model" => evaluate_model(state),
        "forecast" => {
            let (setting, prediction) = forecast(state)?;
            let target = target(state)?;
            let inside = prediction.pi_low >= target.low() && prediction.pi_high <= target.high();
            Ok(Evaluation::Forecast { setting, prediction, target, inside })
        }
        "confirmation" => {
            let series = series(state, step)?;
            let (_, prediction) = forecast(state)?;
            let mean_range = prediction.interval_for_mean_of(series.values.len());
            Ok(Evaluation::Confirmation { series, prediction, mean_range, target: target(state)? })
        }
        "control_chart" => {
            let series = series(state, "confirmation")?;
            let values = cm_of(&series);
            let chart = stats(control_chart(&values, None))?;
            Ok(Evaluation::Chart { numbers: series.values.iter().map(|v| v.number).collect(), values, chart })
        }
        "capability" => {
            let (series, target) = (series(state, "confirmation")?, target(state)?);
            let capability = stats(capability(&cm_of(&series), target.low(), target.high()))?;
            Ok(Evaluation::Capability { series, capability, target })
        }
        "comparison" => {
            let (factors, target) = (factors(state)?, target(state)?);
            let side = |step: &str, setting: Vec<f64>| {
                let series = series(state, step)?;
                let capability = capability(&cm_of(&series), target.low(), target.high()).ok();
                Ok::<_, sta_core::Error>(Side { setting: describe(&factors, &setting), series, capability })
            };
            let before = Box::new(side("baseline", crate::setup::start(state)?)?);
            let after = Box::new(side("confirmation", chosen(state)?)?);
            Ok(Evaluation::Comparison { before, after, target })
        }
        _ => Err(invalid("Dieser Schritt hat keine Auswertung.")),
    }
}

/// Hauptergebnisse in Tausendsteln, wie sie im Protokoll stehen.
pub fn results(evaluation: &Evaluation) -> BTreeMap<String, i64> {
    let mut out = BTreeMap::new();
    let mut put = |key: String, value: f64| out.insert(key, (value * 1000.0).round() as i64);
    match evaluation {
        Evaluation::Series { series, .. } => {
            put("mean".into(), series.summary.mean);
            put("sd".into(), series.summary.sd);
        }
        Evaluation::Type1 { persons, .. } => {
            for (i, p) in persons.iter().enumerate() {
                put(format!("bias_{i}"), p.bias);
                put(format!("sd_{i}"), p.repeatability);
            }
        }
        Evaluation::Gage { grr, .. } => {
            put("grr".into(), grr.percent_grr);
        }
        Evaluation::Model { effects, r2, .. } => {
            for (i, line) in effects.iter().enumerate() {
                put(format!("effect_{i}"), line.cm);
            }
            put("r2".into(), *r2);
        }
        Evaluation::Forecast { prediction, .. } => {
            put("value".into(), prediction.value);
            put("low".into(), prediction.pi_low);
            put("high".into(), prediction.pi_high);
        }
        Evaluation::Confirmation { series, mean_range, .. } => {
            put("mean".into(), series.summary.mean);
            put("low".into(), mean_range.0);
            put("high".into(), mean_range.1);
        }
        Evaluation::Chart { chart, .. } => {
            put("center".into(), chart.center);
            put("low".into(), chart.lower);
            put("high".into(), chart.upper);
        }
        Evaluation::Capability { capability, .. } => {
            put("cp".into(), capability.cp);
            put("cpk".into(), capability.cpk);
        }
        Evaluation::Comparison { before, after, .. } => {
            put("before".into(), before.series.summary.mean);
            put("after".into(), after.series.summary.mean);
        }
    }
    out
}

// ---------------------------------------------------------------- Einstellung suchen

/// Sucht für `free` die Stufe zum Ziel; die anderen Faktoren stehen wie in `values`.
pub fn solve(state: &State, values: &[f64], free: usize) -> Result<Solved> {
    let (factors, model) = model(state)?;
    if values.len() != factors.len() || free >= factors.len() {
        return Err(invalid("Diesen Faktor gibt es nicht."));
    }
    for (i, f) in factors.iter().enumerate().filter(|(i, _)| *i != free) {
        f.check(values[i])?;
    }
    solve_with(&factors, &model, values, free, target(state)?.cm)
}

fn solve_with(factors: &[FactorSpec], model: &Model, values: &[f64], free: usize, target: f64) -> Result<Solved> {
    let mut at = values.to_vec();
    at[free] = factors[free].low;
    let solution = stats(model.solve(&code(factors, &at), free, target))?;
    let f = &factors[free];
    let exact = solution.coded.map(|c| f.value(c));
    let mut choices = Vec::new();
    if let Some(exact) = exact {
        let i = (exact - f.low) / f.step;
        let mut around = vec![(i + 1e-6).floor() as usize, (i - 1e-6).ceil() as usize];
        around.dedup();
        for i in around.into_iter().filter(|i| *i < f.levels()) {
            at[free] = f.level(i);
            choices.push((at[free], model.value_at(&code(factors, &at))));
        }
        choices.sort_by(|a, b| (a.1 - target).abs().total_cmp(&(b.1 - target).abs()));
    }
    Ok(Solved { exact, choices, low: solution.low, high: solution.high })
}

/// Einstellbare Einstellungen, mit denen das Modell das Ziel am besten trifft. Grob gestufte Faktoren stehen dabei nur
/// auf Stufen, die es gibt.
pub fn suggestions(state: &State, most: usize) -> Result<Vec<Suggestion>> {
    let (factors, model) = model(state)?;
    let target = target(state)?;
    let stops: Vec<Vec<f64>> = factors
        .iter()
        .map(|f| match f.is_coarse() {
            true => (0..f.levels()).map(|i| f.level(i)).collect(),
            false => [0, (f.levels() - 1) / 2, f.levels() - 1].map(|i| f.level(i)).to_vec(),
        })
        .collect();
    let mut found: Vec<Suggestion> = Vec::new();
    let mut add = |values: Vec<f64>, cm: f64| {
        if target.contains(cm) && !found.iter().any(|s| s.values == values) {
            found.push(Suggestion { values, cm });
        }
    };
    let mut at = vec![0usize; factors.len()];
    loop {
        let values: Vec<f64> = at.iter().zip(&stops).map(|(i, s)| s[*i]).collect();
        add(values.clone(), model.value_at(&code(&factors, &values)));
        for free in (0..factors.len()).filter(|i| at[*i] == 0) {
            for (value, cm) in solve_with(&factors, &model, &values, free, target.cm)?.choices {
                let mut values = values.clone();
                values[free] = value;
                add(values, cm);
            }
        }
        // Nächste Kombination wie bei einem Zählwerk
        let Some(i) = (0..at.len()).find(|i| at[*i] + 1 < stops[*i].len()) else { break };
        at[i] += 1;
        at[..i].fill(0);
    }
    // Zuerst was das Ziel trifft, bei gleicher Güte was weiter vom Rand weg liegt.
    let edge = |s: &Suggestion| code(&factors, &s.values).iter().map(|c| c * c).sum::<f64>();
    let miss = |s: &Suggestion| ((s.cm - target.cm).abs() / (target.tolerance / 5.0)).floor();
    found.sort_by(|a, b| miss(a).total_cmp(&miss(b)).then(edge(a).total_cmp(&edge(b))));
    found.truncate(most);
    Ok(found)
}

// ---------------------------------------------------------------- Auflösung der Übung

/// Was das simulierte Katapult wirklich tut.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Truth {
    /// Name, wahrer und geschätzter Effekt.
    pub effects: Vec<(String, f64, f64)>,
    pub scenario: String,
}

fn measured_by(state: &State) -> usize {
    let from: BTreeSet<_> = state.rows.values().flatten().map(|(_, m)| &m.from).collect();
    from.len()
}

pub(crate) fn truth(state: &State) -> Result<Option<Truth>> {
    if !state.assignment.simulated {
        return Ok(None);
    }
    let (factors, model) = model(state)?;
    let levels: Vec<_> = factors.iter().filter_map(|f| f.part.map(|s| (s, f.low, f.high))).collect();
    let truth = sta_sim::truth(&levels, &Settings(fixed(state)?));
    let found = |term: Term| model.coefficient(term).map_or(0.0, |c| 2.0 * c.value);
    let main = truth.main.iter().enumerate().map(|(i, e)| (Term::Factor(i), *e));
    let together = truth.together.iter().map(|(i, j, e)| (Term::Interaction(*i, *j), *e));
    let effects = main.chain(together).map(|(term, e)| (term_name(&factors, term), e, found(term))).collect();
    let several = measured_by(state) > 1 || state.assignment.template == Template::Full;
    let scenario = match state.scenario {
        Scenario::Normal => "Das Katapult hat die ganze Zeit gleich gearbeitet. Es gab nur die übliche Streuung.",
        Scenario::FadingRubber => {
            "Das Gummi hat nachgelassen: In jeder Reihe flog jeder Wurf etwas kürzer als der davor."
        }
        Scenario::RubberChange => "Nach der Hälfte jeder Reihe wurde das Gummi gewechselt. Ab da flog der Ball weiter.",
        Scenario::BiasedPerson if several => "Die zweite messende Person hat immer etwas zu weit gemessen.",
        Scenario::BiasedPerson => {
            "Eine zweite messende Person hätte immer etwas zu weit gemessen. Bei euch hat nur eine Person gemessen, \
             deshalb blieb das ohne Folgen."
        }
    };
    Ok(Some(Truth { effects, scenario: scenario.into() }))
}

pub(crate) fn cm(v: f64) -> String {
    format!("{} cm", format!("{v:.1}").replace('.', ",").replace('-', "−"))
}

pub(crate) fn percent(v: f64) -> String {
    format!("{} %", de((v * 10.0).round() / 10.0))
}
