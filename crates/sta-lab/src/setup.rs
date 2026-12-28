//! Was in einem Projekt eingestellt, geworfen und angestrebt wird, gelesen aus Ablauf und Angaben.
//!
//! In der Kurzübung stehen Faktoren, Ziel und Anfang fest. Diese Zahlen gehören zu jedem Projekt, das mit ihnen
//! angelegt wurde, und ändern sich nach dem ersten Einsatz nicht mehr. Im vollen Ablauf legt die Gruppe alles selbst
//! fest; die Angaben stehen in Tausendsteln im Protokoll.

use serde::Serialize;
use serde_json::Value;
use sta_core::{Result, State, Template};
use sta_sim::{Factor, FactorInfo, Settings, Throw, World, FACTORS};
use sta_stats::{generate, Alias, Design, DesignSpec, Fraction};

use crate::{conflict, invalid};

/// Zielweite und Toleranz in cm.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Target {
    pub cm: f64,
    pub tolerance: f64,
}

impl Target {
    pub fn low(&self) -> f64 {
        self.cm - self.tolerance
    }

    pub fn high(&self) -> f64 {
        self.cm + self.tolerance
    }

    pub fn contains(&self, cm: f64) -> bool {
        (cm - self.cm).abs() <= self.tolerance + 1e-9
    }
}

/// Ein Faktor mit tiefer und hoher Stufe.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FactorSpec {
    /// So heißt er in Formularen und Ergebnissen: `a`, `b`, …
    pub key: String,
    pub name: String,
    pub unit: String,
    pub low: f64,
    pub high: f64,
    /// Teilung: So fein lässt sich der Faktor einstellen, gezählt ab der tiefen Stufe. Kennt das Katapult nur die
    /// beiden Stufen, ist sie so groß wie der Abstand.
    pub step: f64,
    /// Welche der fünf Einstellungen des Katapults es ist. Leer bei einem eigenen Faktor.
    pub part: Option<Factor>,
}

const FINE: f64 = 1e-6;
/// Bis zu so vielen Stufen gilt ein Faktor als grob gestuft, etwa die Zahl der Gummis.
const COARSE: usize = 5;

impl FactorSpec {
    /// Anzahl der einstellbaren Stufen von tief bis hoch.
    pub fn levels(&self) -> usize {
        ((self.high - self.low) / self.step).round() as usize + 1
    }

    pub fn level(&self, i: usize) -> f64 {
        round(self.low + i as f64 * self.step)
    }

    /// Genau zwischen tief und hoch lässt sich nur einstellen, was dort auch eine Stufe hat.
    pub fn has_center(&self) -> bool {
        self.levels() % 2 == 1
    }

    pub fn is_coarse(&self) -> bool {
        self.levels() <= COARSE
    }

    pub fn code(&self, value: f64) -> f64 {
        (value - (self.low + self.high) / 2.0) / ((self.high - self.low) / 2.0)
    }

    pub fn value(&self, coded: f64) -> f64 {
        round((self.low + self.high) / 2.0 + coded * (self.high - self.low) / 2.0)
    }

    pub fn is_settable(&self, value: f64) -> bool {
        let i = (value - self.low) / self.step;
        (self.low - FINE..=self.high + FINE).contains(&value) && (i - i.round()).abs() < 1e-4
    }

    /// Prüft eine Einstellung und sagt, was nicht passt.
    pub fn check(&self, value: f64) -> Result<()> {
        let name = &self.name;
        let unit = if self.unit.is_empty() { String::new() } else { format!(" {}", self.unit) };
        if !(self.low - FINE..=self.high + FINE).contains(&value) {
            let (low, high) = (de(self.low), de(self.high));
            return Err(invalid(format!("{name}: Getestet ist nur der Bereich von {low} bis {high}{unit}.")));
        }
        match self.is_settable(value) {
            true => Ok(()),
            false => Err(invalid(format!("{name} lässt sich nicht auf {}{unit} einstellen.", de(value)))),
        }
    }
}

/// Glättet Rundungsreste aus der Umrechnung; feiner als ein Tausendstel stellt niemand ein.
fn round(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

/// Zahl mit Komma, ohne überflüssige Nullen.
pub(crate) fn de(v: f64) -> String {
    let text = format!("{:.3}", v);
    text.trim_end_matches('0').trim_end_matches('.').replace('.', ",")
}

/// Eine Einstellung, wie sie am Katapult steht.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Setting {
    pub name: String,
    pub unit: String,
    pub value: f64,
}

// ---------------------------------------------------------------- Angaben lesen

pub(crate) const KEYS: [&str; 6] = ["a", "b", "c", "d", "e", "f"];
pub(crate) const FEWEST_FACTORS: usize = 2;
/// Stufen und Ziel sind durch Nachrechnen gewählt: In rund 95 von 100 Übungen bestätigen die Würfe die Prognose, und das
/// Ziel ist mit beiden Turmpositionen zu treffen. Weitere Spannen machen die Krümmung der Mechanik sichtbar, und die
/// gerade Linie des Modells liegt dann daneben.
const SHORT_TARGET: Target = Target { cm: 325.0, tolerance: 15.0 };
const SHORT_LEVELS: [(Factor, f64, f64); 2] = [(Factor::PullAngle, 160.0, 175.0), (Factor::TowerPosition, 3.0, 4.0)];
/// Damit beginnt jede Gruppe der Kurzübung. Das Katapult wirft dann zu weit, das Ziel liegt aber gut im Bereich.
const SHORT_START: [f64; 2] = [166.0, 4.0];

pub(crate) fn thousandths(form: &Value, key: &str) -> Option<f64> {
    form.get(key).and_then(Value::as_i64).map(|v| v as f64 / 1000.0)
}

pub(crate) fn text<'a>(form: &'a Value, key: &str) -> &'a str {
    form.get(key).and_then(Value::as_str).unwrap_or_default().trim()
}

fn form<'a>(state: &'a State, step: &str) -> Result<&'a Value> {
    let title = state.assignment.template.step(step).map_or("", |s| s.title);
    state.forms.get(step).ok_or_else(|| conflict(format!("Es fehlt noch: {title}.")))
}

fn known(key: &str, factor: Factor, low: f64, high: f64) -> FactorSpec {
    let info = factor.info();
    FactorSpec {
        key: key.into(),
        name: info.name.into(),
        unit: info.unit.into(),
        low,
        high,
        step: info.step,
        part: Some(factor),
    }
}

pub fn factors(state: &State) -> Result<Vec<FactorSpec>> {
    if state.assignment.template == Template::Short {
        return Ok(SHORT_LEVELS.iter().zip(KEYS).map(|((f, low, high), key)| known(key, *f, *low, *high)).collect());
    }
    read_factors(form(state, "factors")?, state.assignment.simulated)
}

/// Liest und prüft die Faktoren aus ihrem Formular.
pub(crate) fn read_factors(form: &Value, is_simulated: bool) -> Result<Vec<FactorSpec>> {
    let list = form.get("factors").and_then(Value::as_array).ok_or_else(|| invalid("Es fehlen die Faktoren."))?;
    if !(FEWEST_FACTORS..=KEYS.len()).contains(&list.len()) {
        return Err(invalid(format!("Ein Versuch braucht {FEWEST_FACTORS} bis {} Faktoren.", KEYS.len())));
    }
    let mut factors: Vec<FactorSpec> = Vec::new();
    for (entry, key) in list.iter().zip(KEYS) {
        let number = |k: &str, what: &str| {
            thousandths(entry, k).ok_or_else(|| invalid(format!("Faktor {}: {what} fehlt.", key.to_uppercase())))
        };
        let (low, high) = (number("low", "Die tiefe Stufe")?, number("high", "Die hohe Stufe")?);
        let factor = if is_simulated || entry.get("part").is_some() {
            let part = part(entry)?;
            for value in [low, high] {
                Settings(vec![(part, value)]).check_range().map_err(invalid)?;
            }
            known(key, part, low, high)
        } else {
            let (name, unit) = (text(entry, "name"), text(entry, "unit"));
            if name.is_empty() || name.chars().count() > 40 || unit.chars().count() > 20 {
                return Err(invalid(format!(
                    "Faktor {} braucht einen Namen mit höchstens 40 Zeichen.",
                    key.to_uppercase()
                )));
            }
            let step = number("step", "Die Teilung")?;
            FactorSpec { key: key.into(), name: name.into(), unit: unit.into(), low, high, step, part: None }
        };
        let name = &factor.name;
        if low >= high {
            return Err(invalid(format!("{name}: Die tiefe Stufe muss unter der hohen liegen.")));
        }
        let steps = (high - low) / factor.step.max(1e-9);
        if factor.step <= 0.0 || (steps - steps.round()).abs() > 1e-4 || steps > 2000.5 {
            return Err(invalid(format!(
                "{name}: Von {} bis {} kommt man nicht in Schritten von {}.",
                de(low),
                de(high),
                de(factor.step)
            )));
        }
        if factors.iter().any(|f| f.name.to_lowercase() == name.to_lowercase()) {
            return Err(invalid(format!("{name} kommt zweimal vor.")));
        }
        factors.push(factor);
    }
    // Haken und Becher teilen sich die Bohrungen: Auch bei der ungünstigsten Kombination sitzt der Becher außen.
    let fixed = read_fixed(form, &factors)?;
    let reach = |part: Factor, low: bool| {
        let varied = factors.iter().find(|f| f.part == Some(part)).map(|f| if low { f.low } else { f.high });
        varied.or_else(|| fixed.iter().find(|(f, _)| *f == part).map(|(_, v)| *v))
    };
    if let (Some(hook), Some(cup)) = (reach(Factor::HookPosition, false), reach(Factor::CupPosition, true)) {
        let both = vec![(Factor::HookPosition, hook), (Factor::CupPosition, cup)];
        Settings(both).check().map_err(invalid)?;
    }
    Ok(factors)
}

/// Welche Einstellung des Katapults ein Eintrag meint.
fn part(entry: &Value) -> Result<Factor> {
    let known = FACTORS.iter().find(|i| serde_json::to_value(i.factor).ok().as_ref() == entry.get("part"));
    known.map(|i| i.factor).ok_or_else(|| invalid("Diese Einstellung hat das Katapult nicht."))
}

/// Einstellungen, die im ganzen Versuch gleich bleiben. Die App nennt sie bei jedem Schritt mit Würfen.
fn read_fixed(form: &Value, factors: &[FactorSpec]) -> Result<Vec<(Factor, f64)>> {
    let mut fixed: Vec<(Factor, f64)> = Vec::new();
    for entry in form.get("fixed").and_then(Value::as_array).into_iter().flatten() {
        let part = part(entry)?;
        let name = part.info().name;
        let value = thousandths(entry, "value").ok_or_else(|| invalid(format!("{name}: Der Wert fehlt.")))?;
        Settings(vec![(part, value)]).check_range().map_err(invalid)?;
        if (value - value.round()).abs() > FINE {
            return Err(invalid(format!("{name}: Möglich sind nur ganze Zahlen.")));
        }
        if fixed.iter().any(|(f, _)| *f == part) || factors.iter().any(|f| f.part == Some(part)) {
            return Err(invalid(format!("{name} kommt zweimal vor.")));
        }
        fixed.push((part, value));
    }
    Ok(fixed)
}

/// Was fest bleibt, in der Reihenfolge der Einstellungen am Katapult.
pub(crate) fn fixed(state: &State) -> Result<Vec<(Factor, f64)>> {
    let factors = factors(state)?;
    let said = match state.assignment.template {
        Template::Short => Vec::new(),
        Template::Full => read_fixed(form(state, "factors")?, &factors)?,
    };
    let open = FACTORS.iter().filter(|i| factors.iter().all(|f| f.part != Some(i.factor)));
    let value = |i: &FactorInfo| said.iter().find(|(f, _)| *f == i.factor).map(|(_, v)| *v);
    // Das simulierte Katapult steht immer irgendwo; beim echten nennt die App nur, was die Gruppe angegeben hat.
    let value = |i: &FactorInfo| value(i).or(state.assignment.simulated.then_some(i.default));
    Ok(open.filter_map(|i| value(i).map(|v| (i.factor, v))).collect())
}

pub(crate) fn describe_fixed(state: &State) -> Vec<Setting> {
    let line = |(f, value): (Factor, f64)| Setting { name: f.info().name.into(), unit: f.info().unit.into(), value };
    fixed(state).unwrap_or_default().into_iter().map(line).collect()
}

/// Liest eine Einstellung aller Faktoren.
pub(crate) fn read_setting(form: &Value, factors: &[FactorSpec]) -> Result<Vec<f64>> {
    let read = |f: &FactorSpec| {
        let value = thousandths(form, &f.key).ok_or_else(|| invalid(format!("{} fehlt.", f.name)))?;
        f.check(value).map(|()| value)
    };
    factors.iter().map(read).collect()
}

pub fn target(state: &State) -> Result<Target> {
    match state.assignment.template {
        Template::Short => Ok(SHORT_TARGET),
        Template::Full => read_target(form(state, "target")?),
    }
}

pub(crate) fn read_target(form: &Value) -> Result<Target> {
    let (cm, tolerance) = (thousandths(form, "cm"), thousandths(form, "tolerance"));
    let (cm, tolerance) = cm.zip(tolerance).ok_or_else(|| invalid("Zielweite und Toleranz fehlen."))?;
    match cm > 0.0 && cm <= 2000.0 && tolerance > 0.0 && tolerance < cm {
        true => Ok(Target { cm, tolerance }),
        false => Err(invalid("Die Zielweite liegt zwischen 0 und 2000 cm, die Toleranz ist kleiner als sie.")),
    }
}

/// Anfangseinstellung für Testwürfe und Ausgangslage.
pub(crate) fn start(state: &State) -> Result<Vec<f64>> {
    match state.assignment.template {
        Template::Short => Ok(SHORT_START.to_vec()),
        Template::Full => read_setting(form(state, "start_setting")?, &factors(state)?),
    }
}

/// Die festgelegte Einstellung aus „Einstellung“.
pub(crate) fn chosen(state: &State) -> Result<Vec<f64>> {
    read_setting(form(state, "setting")?, &factors(state)?)
}

/// Wie viele Würfe eine Gruppe für Ausgangslage und Bestätigung macht.
pub(crate) const THROWS: [u32; 3] = [10, 15, 20];

pub(crate) fn read_throws(form: &Value) -> Result<u32> {
    let n = form.get("throws").and_then(Value::as_u64).unwrap_or(0) as u32;
    match THROWS.contains(&n) {
        true => Ok(n),
        false => Err(invalid("Möglich sind 10, 15 oder 20 Würfe.")),
    }
}

/// Wer beim Messsystem misst, und der Bezugswert in cm.
pub(crate) fn read_measuring(form: &Value) -> Result<(f64, Vec<String>)> {
    let reference = thousandths(form, "reference").filter(|r| *r > 0.0 && *r <= 2000.0);
    let reference = reference.ok_or_else(|| invalid("Der Bezugswert liegt zwischen 0 und 2000 cm."))?;
    let persons: Vec<String> = form
        .get("persons")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|p| p.trim().to_string())
        .collect();
    let mut seen = persons.clone();
    seen.sort();
    seen.dedup();
    let fine = |p: &String| !p.is_empty() && p.chars().count() <= 80;
    match (2..=4).contains(&persons.len()) && seen.len() == persons.len() && persons.iter().all(fine) {
        true => Ok((reference, persons)),
        false => Err(invalid("Zwei bis vier verschiedene Personen messen.")),
    }
}

pub(crate) fn measuring(state: &State) -> Result<(f64, Vec<String>)> {
    read_measuring(form(state, "type1")?)
}

// ---------------------------------------------------------------- Versuchsplan

const SHORT_REPLICATES: usize = 3;

pub(crate) fn read_design(form: &Value, factors: &[FactorSpec], seed: &str) -> Result<Design> {
    let number = |key: &str| form.get(key).and_then(Value::as_u64).unwrap_or(0) as usize;
    let fraction = match text(form, "fraction") {
        "half" => Fraction::Half,
        "quarter" => Fraction::Quarter,
        _ => Fraction::Full,
    };
    let spec = DesignSpec {
        has_center: factors.iter().map(FactorSpec::has_center).collect(),
        fraction,
        replicates: number("replicates"),
        center_points: number("center_points"),
        blocks: form.get("blocks").and_then(Value::as_bool).unwrap_or(false),
        seed: format!("{seed}/trials"),
    };
    let design = generate(&spec).map_err(|e| invalid(e.to_string()))?;
    match design.runs.len() {
        0..=120 => Ok(design),
        n => Err(invalid(format!("{n} Würfe sind zu viele, höchstens 120 gehen."))),
    }
}

pub(crate) fn design(state: &State) -> Result<Design> {
    let factors = factors(state)?;
    match state.assignment.template {
        Template::Short => {
            let form = serde_json::json!({"replicates": SHORT_REPLICATES, "center_points": 0});
            read_design(&form, &factors, &state.seed)
        }
        Template::Full => read_design(form(state, "design")?, &factors, &state.seed),
    }
}

/// Vermengte Effekte in Worten.
pub(crate) fn alias_text(factors: &[FactorSpec], alias: &Alias) -> String {
    let name = |e: &[usize]| e.iter().map(|i| factors[*i].name.as_str()).collect::<Vec<_>>().join(" × ");
    format!("{} und {}", name(&alias.effect), name(&alias.same_as))
}

// ---------------------------------------------------------------- Würfe und Messungen

/// Nummern (Wurf, Messung), die ein Schritt braucht. Leer, wenn er keine Werte hat oder Angaben dazu fehlen.
pub fn slots(state: &State, step: &str) -> Vec<(u32, u32)> {
    let throws = |n: u32| (1..=n).map(|i| (i, 0)).collect::<Vec<_>>();
    let grid = || {
        let persons = measuring(state).map_or(0, |(_, p)| p.len() as u32);
        (1..=10).flat_map(|i| (0..persons).map(move |p| (i, p))).collect::<Vec<_>>()
    };
    let chosen = |step: &str| form(state, step).and_then(read_throws).unwrap_or(0);
    let short = state.assignment.template == Template::Short;
    match step {
        "test_throws" => throws(5),
        "type1" | "gage_rr" => grid(),
        "baseline" => throws(if short { 5 } else { chosen("start_setting") }),
        "trials" => throws(design(state).map_or(0, |d| d.runs.len() as u32)),
        "confirmation" => throws(if short { 5 } else { chosen("setting") }),
        _ => Vec::new(),
    }
}

/// Misst hier jede Person dieselben Punkte?
pub(crate) fn is_grid(step: &str) -> bool {
    matches!(step, "type1" | "gage_rr")
}

pub(crate) fn describe(factors: &[FactorSpec], values: &[f64]) -> Vec<Setting> {
    let line = |(f, v): (&FactorSpec, &f64)| Setting { name: f.name.clone(), unit: f.unit.clone(), value: *v };
    factors.iter().zip(values).map(line).collect()
}

/// Einstellung für einen Wurf. Leer beim Messverfahren: Dort wird nicht geworfen.
pub(crate) fn setting_of(state: &State, step: &str, number: u32) -> Result<Vec<f64>> {
    match step {
        "type1" => Ok(Vec::new()),
        "trials" => {
            let run = design(state)?.runs.into_iter().find(|r| r.number == number as usize);
            let run = run.ok_or_else(|| invalid("Diesen Wurf sieht der Plan nicht vor."))?;
            Ok(factors(state)?.iter().zip(&run.coded).map(|(f, c)| f.value(*c)).collect())
        }
        "confirmation" => chosen(state),
        _ => start(state),
    }
}

pub fn throws(state: &State, step: &str, number: u32) -> Result<Vec<Setting>> {
    Ok(describe(&factors(state)?, &setting_of(state, step, number)?))
}

fn world(state: &State) -> Result<World> {
    match state.assignment.simulated {
        true => Ok(World { seed: state.seed.clone(), scenario: state.scenario }),
        false => Err(conflict("Dieses Projekt nutzt das echte Katapult.")),
    }
}

fn settings(state: &State, values: &[f64]) -> Result<Settings> {
    let mut all = fixed(state)?;
    all.extend(factors(state)?.iter().zip(values).filter_map(|(f, v)| f.part.map(|s| (s, *v))));
    Ok(Settings(all))
}

/// Wirft oder misst mit dem simulierten Katapult. `person` ist die wievielte messende Person (ab 0), in mm.
pub(crate) fn simulate(state: &State, step: &str, (number, reading): (u32, u32), person: u32) -> Result<i64> {
    let world = world(state)?;
    let slots = slots(state, step);
    if !slots.contains(&(number, reading)) {
        return Err(invalid("Diesen Wurf sieht der Schritt nicht vor."));
    }
    let throw = Throw { series: step, number, of: slots.iter().map(|(n, _)| *n).max().unwrap_or(1) };
    let person = if is_grid(step) { reading } else { person };
    let landing = match step {
        // Alle messen denselben markierten Punkt.
        "type1" => measuring(state)?.0,
        _ => world.landing(throw, &settings(state, &setting_of(state, step, number)?)?),
    };
    Ok((world.measure(throw, landing, person, 0) * 10.0).round() as i64)
}

/// Probewurf außerhalb des Protokolls, etwa beim Vermessen oder auf der Suche nach einer Einstellung. In cm.
pub fn try_out(state: &State, values: &Value, series: &str, number: u32) -> Result<f64> {
    let world = world(state)?;
    let at = read_setting(values, &factors(state)?)?;
    let series = format!("probe-{series}");
    let throw = Throw { series: &series, number, of: 1 };
    Ok(world.measure(throw, world.landing(throw, &settings(state, &at)?), 0, 0))
}
