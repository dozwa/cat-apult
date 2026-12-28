//! Die Kurzübung: 5 Würfe Ausgangslage, ein 2²-Plan mit 12 Würfen, 5 Bestätigungswürfe am simulierten Katapult.
//!
//! Die Zahlen hier gehören zu jedem Projekt, das mit ihnen angelegt wurde. Sie ändern sich nicht mehr; eine andere
//! Übung ist ein neuer Ablauf in `sta-core/src/flow.rs`.

use serde::Serialize;
use serde_json::Value;
use sta_core::{Error, Result, State, Template};
use sta_sim::{Factor, Settings, Throw, World};
use sta_stats::{generate, DesignSpec, Fraction};

use crate::{conflict, invalid};

/// Zielweite und Toleranz in cm.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Target {
    pub cm: f64,
    pub tolerance: f64,
}

pub const TARGET: Target = Target { cm: 350.0, tolerance: 15.0 };

/// Die beiden Faktoren mit tiefer und hoher Stufe.
pub(crate) const LEVELS: [(Factor, f64, f64); 2] =
    [(Factor::PullAngle, 140.0, 160.0), (Factor::BandPosition, 11.0, 15.0)];
/// Damit beginnt jede Gruppe. Das Katapult wirft dann zu weit, das Ziel liegt aber gut im getesteten Bereich.
const START: [f64; 2] = [155.0, 14.0];
/// So heißen sie in Formularen und Ergebnissen.
pub(crate) const KEYS: [&str; 2] = ["a", "b"];
const REPLICATES: usize = 3;
const BASELINE: u32 = 5;
const CONFIRMATION: u32 = 5;

/// Eine Einstellung, wie sie am Katapult steht.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Setting {
    pub name: &'static str,
    pub unit: &'static str,
    pub value: f64,
}

pub(crate) fn supported(state: &State) -> Result<()> {
    match state.assignment.template {
        Template::Short => Ok(()),
        Template::Full => Err(Error::Newer),
    }
}

/// Wie viele Würfe ein Schritt hat; 0, wenn er keine hat.
pub fn planned(state: &State, step: &str) -> u32 {
    match (state.assignment.template, step) {
        (Template::Short, "baseline") => BASELINE,
        (Template::Short, "trials") => 4 * REPLICATES as u32,
        (Template::Short, "confirmation") => CONFIRMATION,
        _ => 0,
    }
}

pub(crate) fn describe(values: [f64; 2]) -> Vec<Setting> {
    LEVELS
        .iter()
        .zip(values)
        .map(|((factor, ..), value)| Setting { name: factor.info().name, unit: factor.info().unit, value })
        .collect()
}

pub(crate) fn coded(values: [f64; 2]) -> [f64; 2] {
    std::array::from_fn(|i| {
        let (_, low, high) = LEVELS[i];
        (values[i] - (low + high) / 2.0) / ((high - low) / 2.0)
    })
}

pub(crate) fn uncoded(i: usize, coded: f64) -> f64 {
    let (_, low, high) = LEVELS[i];
    (low + high) / 2.0 + coded * (high - low) / 2.0
}

/// Der Versuchsplan in ausgeloster Reihenfolge: je Wurf die Einstellung beider Faktoren.
pub(crate) fn plan(state: &State) -> Result<Vec<[f64; 2]>> {
    let spec = DesignSpec {
        has_center: vec![false; 2],
        fraction: Fraction::Full,
        replicates: REPLICATES,
        center_points: 0,
        blocks: false,
        seed: format!("{}/trials", state.seed),
    };
    let design = generate(&spec).map_err(|e| invalid(e.to_string()))?;
    Ok(design.runs.iter().map(|run| [uncoded(0, run.coded[0]), uncoded(1, run.coded[1])]).collect())
}

/// Die festgelegte Einstellung aus „Einstellung“.
pub(crate) fn chosen(state: &State) -> Result<[f64; 2]> {
    let form = state.forms.get("setting").ok_or_else(|| conflict("Die Einstellung steht noch nicht fest."))?;
    read_setting(form)
}

pub(crate) fn read_setting(form: &Value) -> Result<[f64; 2]> {
    let mut values = [0.0; 2];
    for (i, key) in KEYS.iter().enumerate() {
        let info = LEVELS[i].0.info();
        let thousandths = form.get(key).and_then(Value::as_i64);
        let value = thousandths.ok_or_else(|| invalid(format!("{} fehlt.", info.name)))? as f64 / 1000.0;
        let (_, low, high) = LEVELS[i];
        if !(low..=high).contains(&value) {
            return Err(invalid(format!(
                "{}: Getestet ist nur der Bereich von {low} bis {high} {}.",
                info.name, info.unit
            )));
        }
        if ((value / info.step).round() * info.step - value).abs() > 1e-9 {
            let step = info.step.to_string().replace('.', ",");
            return Err(invalid(format!(
                "{} lässt sich nur in Schritten von {step} {} einstellen.",
                info.name, info.unit
            )));
        }
        values[i] = value;
    }
    Ok(values)
}

/// Einstellung für einen Wurf.
pub fn throws(state: &State, step: &str, number: u32) -> Result<Vec<Setting>> {
    Ok(describe(setting_of(state, step, number)?))
}

pub(crate) fn setting_of(state: &State, step: &str, number: u32) -> Result<[f64; 2]> {
    if number == 0 || number > planned(state, step) {
        return Err(invalid("Diesen Wurf sieht der Schritt nicht vor."));
    }
    match step {
        "baseline" => Ok(START),
        "trials" => Ok(plan(state)?[number as usize - 1]),
        _ => chosen(state),
    }
}

/// Wirft das simulierte Katapult. `person` ist die wievielte messende Person (ab 0). Liefert die Weite in mm.
pub(crate) fn throw(state: &State, step: &str, number: u32, person: u32) -> Result<i64> {
    if !state.assignment.simulated {
        return Err(conflict("Dieses Projekt nutzt das echte Katapult."));
    }
    let values = setting_of(state, step, number)?;
    let settings = Settings(LEVELS.iter().zip(values).map(|((factor, ..), value)| (*factor, value)).collect());
    let world = World { seed: state.seed.clone(), scenario: state.scenario };
    let throw = Throw { series: step, number, of: planned(state, step) };
    let landing = world.landing(throw, &settings);
    Ok((world.measure(throw, landing, person, 0) * 10.0).round() as i64)
}
