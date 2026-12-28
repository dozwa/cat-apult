//! Was die Oberfläche auslöst: werfen, eintragen, abgeben, auswerten, abschließen. Rechte prüft `sta-core`; hier kommt
//! dazu, was der Ablauf verlangt.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sta_core::{stage_title, Device, Error, Result, Role, Row, Stage, StageStatus, State, Step, Template};
use uuid::Uuid;

use crate::evaluate::{evaluate, hand_key, results, ENGINE};
use crate::setup::{
    alias_text, describe, factors, is_grid, measuring, read_design, read_factors, read_measuring, read_setting,
    read_target, read_throws, setting_of, simulate, slots, text, thousandths, Setting,
};
use crate::{conflict, invalid};

/// Ein Wert, der gemessen, aber noch nicht abgegeben ist. Ohne `mm`: Fehlwurf.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Draft {
    pub number: u32,
    #[serde(default)]
    pub reading: u32,
    pub mm: Option<i64>,
}

/// Was diese Person jetzt werfen oder eintragen kann.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Capture {
    pub simulated: bool,
    /// Jede Person misst dieselben Punkte: Eingabe als Tabelle.
    pub grid: bool,
    pub persons: Vec<String>,
    pub total: usize,
    /// Werte im Projekt.
    pub entered: usize,
    /// Abgegeben, die Projektleitung hat noch nicht entschieden. Nummern der Würfe.
    pub waiting: Vec<u32>,
    pub draft: Vec<Draft>,
    /// Was für diese Person noch offen ist: Wurf und Messung.
    pub open: Vec<(u32, u32)>,
    /// Was noch niemand hat, aber einer anderen Person zugeteilt ist.
    pub others: Vec<u32>,
    pub next: Option<u32>,
    pub setting: Vec<Setting>,
    /// Welche Faktoren gegenüber dem Wurf davor zu verstellen sind.
    pub changed: Vec<bool>,
}

pub(crate) fn step_of(state: &State, id: &str) -> Result<&'static Step> {
    state.assignment.template.step(id).ok_or(Error::Newer)
}

pub(crate) fn complete(state: &State, step: &str) -> bool {
    let slots = slots(state, step);
    let rows = state.rows.get(step);
    !slots.is_empty() && slots.iter().all(|k| rows.is_some_and(|r| r.contains_key(k)))
}

// ---------------------------------------------------------------- Angaben

fn filled(form: &Value, fields: &[(&str, &str)]) -> Result<()> {
    for (key, what) in fields {
        let text = text(form, key);
        if text.is_empty() || text.chars().count() > 2000 {
            return Err(invalid(format!("{what} braucht einen Text mit höchstens 2000 Zeichen.")));
        }
    }
    Ok(())
}

/// Prüft die Angaben eines Schritts gegen den jetzigen Stand.
pub(crate) fn check_form(state: &State, step: &str, form: &Value) -> Result<()> {
    let short = state.assignment.template == Template::Short;
    match step {
        "measuring_rule" => {
            if form.get("agreed").and_then(Value::as_bool) != Some(true) {
                return Err(invalid("Bestätigt zuerst, dass ihr alle nach der Messvorschrift messt."));
            }
            filled(form, &[("tool", "Das Messmittel")])
        }
        "factors" => read_factors(form, state.assignment.simulated).map(drop),
        "geometry" => {
            let factors = factors(state)?;
            for (key, what) in [("short", "Die kürzeste Weite"), ("long", "Die längste Weite")] {
                read_setting(form.get(key).unwrap_or(&Value::Null), &factors)?;
                let throws = form.get(format!("{key}_cm")).and_then(Value::as_array);
                let valid = |v: &Value| v.as_i64().is_some_and(|v| (1..=2_000_000).contains(&v));
                if !throws.is_some_and(|t| t.len() == 3 && t.iter().all(valid)) {
                    return Err(invalid(format!("{what} braucht drei Würfe.")));
                }
            }
            Ok(())
        }
        "target" => read_target(form).map(drop),
        "start_setting" => read_setting(form, &factors(state)?).and_then(|_| read_throws(form)).map(drop),
        "charter" => filled(form, &[("problem", "Die Problemstellung"), ("goal", "Das Ziel"), ("scope", "Der Umfang")]),
        "type1" => read_measuring(form).map(drop),
        "design" => read_design(form, &factors(state)?, &state.seed).map(drop),
        "hand_effects" => {
            for (key, name) in [("a", "Der erste Effekt"), ("b", "Der zweite Effekt"), ("ab", "Die Wechselwirkung")] {
                let value = thousandths(form, key).ok_or_else(|| invalid(format!("{name} fehlt.")))?;
                if value.abs() > 1000.0 {
                    return Err(invalid(format!("{name}: Ein Effekt über 10 m kann nicht stimmen.")));
                }
            }
            debug_assert_eq!(hand_key(sta_stats::Term::Factor(0)), "a");
            Ok(())
        }
        "setting" => {
            read_setting(form, &factors(state)?)?;
            if short {
                return Ok(());
            }
            read_throws(form).map(drop)
        }
        "reflection" => filled(
            form,
            &[
                ("worked", "Was gut lief"),
                ("errors", "Die Fehlerquellen"),
                ("change", "Was ihr ändern würdet"),
                ("learned", "Die lehrreichste Methode"),
            ],
        ),
        _ => Err(invalid("Dieser Schritt hat keine Angaben.")),
    }
}

/// Werte, die mit diesen Angaben entstanden sind. Solange es sie gibt, stehen die Angaben fest.
fn built_on(step: &str) -> &'static [&'static str] {
    match step {
        "factors" => &["test_throws", "gage_rr", "baseline", "trials", "confirmation"],
        "start_setting" => &["test_throws", "gage_rr", "baseline"],
        "type1" => &["type1", "gage_rr"],
        "design" => &["trials"],
        "setting" => &["confirmation"],
        _ => &[],
    }
}

fn form_done(state: &State, step: &str) -> bool {
    state.forms.get(step).is_some_and(|f| check_form(state, step, f).is_ok())
}

/// Was der Versuchsplan bedeutet, bevor er festliegt.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Preview {
    pub runs: usize,
    pub combinations: usize,
    pub center: usize,
    /// Bei zwei Minuten je Wurf.
    pub minutes: usize,
    /// Kann ein Faktor in der Mitte stehen?
    pub can_center: bool,
    /// Effekte, die der Plan nicht trennen kann.
    pub aliases: Vec<String>,
}

pub fn preview(state: &State, form: &Value) -> Result<Preview> {
    let factors = factors(state)?;
    let design = read_design(form, &factors, &state.seed)?;
    Ok(Preview {
        runs: design.runs.len(),
        combinations: design.corners,
        center: design.runs.iter().filter(|r| r.center).count(),
        minutes: 2 * design.runs.len(),
        can_center: factors.iter().any(|f| f.has_center()),
        aliases: design.aliases.iter().map(|a| alias_text(&factors, a)).collect(),
    })
}

// ---------------------------------------------------------------- Stand der Schritte

/// Ist der Schritt erledigt?
pub fn done(state: &State, step: &Step) -> bool {
    (!step.form || form_done(state, step.id))
        && (!step.data || complete(state, step.id))
        && (step.inputs.is_empty() || state.analysis_is_current(step.id))
        && (!step.judged || state.judgement(step.id).is_some_and(|j| j.revealed))
}

/// Warum an einem Schritt gerade nicht gearbeitet werden kann.
pub fn blocked(state: &State, step: &Step) -> Option<String> {
    let stages = state.assignment.template.stages();
    match state.status(step.stage) {
        StageStatus::Closed => return Some("Die Stufe ist abgeschlossen.".into()),
        StageStatus::Locked => {
            let before = stages.iter().filter(|s| **s < step.stage).find(|s| !state.closed.contains(s));
            return Some(match before {
                Some(before) => format!("Die Stufe öffnet sich, sobald {} abgeschlossen ist.", stage_title(*before)),
                None => "Die Kursleitung hat diese Stufe noch nicht freigegeben.".into(),
            });
        }
        StageStatus::Open | StageStatus::Recheck => {}
    }
    let steps = state.assignment.template.steps().iter();
    let before = steps.take_while(|s| s.id != step.id).find(|s| s.stage == step.stage && !done(state, s));
    before.map(|s| format!("Vorher kommt „{}“.", s.title))
}

fn unblocked(state: &State, step: &Step) -> Result<()> {
    match blocked(state, step) {
        Some(why) => Err(conflict(why)),
        None => Ok(()),
    }
}

// ---------------------------------------------------------------- Werfen und messen

fn draft_key(project: &Uuid, step: &str) -> String {
    format!("draft:{project}:{step}")
}

fn draft(device: &Device, state: &State, step: &str) -> Result<Vec<Draft>> {
    let text = device.recall(&draft_key(&state.project, step))?;
    let saved: Vec<Draft> = text.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    // Hat inzwischen jemand anderes diesen Wert abgegeben, ist der eigene hinfällig.
    let entered = |d: &Draft| state.rows.get(step).is_some_and(|r| r.contains_key(&(d.number, d.reading)));
    Ok(saved.into_iter().filter(|d| !entered(d)).collect())
}

fn save_draft(device: &Device, project: &Uuid, step: &str, draft: &[Draft]) -> Result<()> {
    device.remember(&draft_key(project, step), &serde_json::to_string(draft)?)
}

/// Welche messende Person dieses Gerät ist. `None`: Diese Person misst in der Regel nicht.
fn measuring_as(device: &Device, state: &State) -> (Option<usize>, usize) {
    let me = device.identity().id();
    let docs: Vec<_> = state.people.iter().filter(|p| p.active() && p.role == Role::Documentation).collect();
    match docs.is_empty() {
        true => ((state.lead() == me).then_some(0), 1),
        false => (docs.iter().position(|p| &p.id == me), docs.len()),
    }
}

/// `all`: auch übernehmen, was einer anderen Person zugeteilt ist.
pub fn capture(device: &Device, state: &State, step: &str, all: bool) -> Result<Capture> {
    let slots = slots(state, step);
    let grid = is_grid(step);
    let has = |key: &(u32, u32)| state.rows.get(step).is_some_and(|r| r.contains_key(key));
    let mut waiting: Vec<(u32, u32)> = Vec::new();
    for own in device.own_packets(&state.project)?.into_iter().filter(|p| p.fate.is_none() && p.packet.step == step) {
        waiting.extend(own.packet.rows.iter().map(|r| (r.number, r.reading)).filter(|k| !has(k)));
    }
    let draft = draft(device, state, step)?;
    let role = state.person(device.identity().id()).map(|p| p.role);
    let (mine, of) = measuring_as(device, state);
    // Am Übungskatapult teilen sich zwei Dokumentationen die Würfe abwechselnd, damit keine Nummer doppelt ankommt.
    // Ein echtes Katapult gibt es nur einmal: Dort trägt eine Person ein, und die andere kann einspringen.
    let shared = state.assignment.simulated && !grid;
    let is_mine = |n: u32| if shared { mine == Some((n as usize - 1) % of) } else { mine == Some(0) };
    let free = |k: &(u32, u32)| !has(k) && !waiting.contains(k) && draft.iter().all(|d| (d.number, d.reading) != *k);
    let rest: Vec<(u32, u32)> = slots.iter().copied().filter(free).collect();
    let (open, others): (Vec<_>, Vec<_>) = match role {
        Some(Role::Lead | Role::Documentation) => rest.into_iter().partition(|(n, _)| all || is_mine(*n)),
        _ => (Vec::new(), rest),
    };
    let numbers = |of: &[(u32, u32)]| {
        let mut numbers: Vec<u32> = of.iter().map(|(n, _)| *n).collect();
        numbers.sort_unstable();
        numbers.dedup();
        numbers
    };
    let next = open.first().map(|(n, _)| *n);
    // Fehlen noch Angaben, gibt es auch keine Einstellung.
    let at = |n: u32| setting_of(state, step, n).unwrap_or_default();
    let now = next.map(at).unwrap_or_default();
    let before = next.filter(|n| *n > 1).map(|n| at(n - 1)).unwrap_or_default();
    Ok(Capture {
        simulated: state.assignment.simulated,
        grid,
        persons: if grid { measuring(state).map(|(_, p)| p).unwrap_or_default() } else { Vec::new() },
        total: slots.len(),
        entered: slots.iter().filter(|k| has(k)).count(),
        waiting: numbers(&waiting),
        others: numbers(&others),
        changed: now.iter().enumerate().map(|(i, v)| before.get(i).is_some_and(|b| b != v)).collect(),
        setting: factors(state).map(|f| describe(&f, &now)).unwrap_or_default(),
        draft,
        open,
        next,
    })
}

fn working(device: &Device, project: &Uuid, step: &str, all: bool) -> Result<(State, Capture)> {
    let state = device.state(project)?;
    unblocked(&state, step_of(&state, step)?)?;
    let capture = capture(device, &state, step, all)?;
    Ok((state, capture))
}

/// Wirft mit dem simulierten Katapult und legt das Ergebnis in den Entwurf. In einer Tabelle messen gleich alle
/// Personen alle Punkte.
pub fn throw_next(device: &Device, project: &Uuid, step: &str, all: bool) -> Result<Vec<Draft>> {
    let (state, capture) = working(device, project, step, all)?;
    let person = measuring_as(device, &state).0.unwrap_or(0) as u32;
    let count = if capture.grid { capture.open.len() } else { 1 };
    let thrown: Vec<Draft> = capture
        .open
        .iter()
        .take(count)
        .map(|k| Ok(Draft { number: k.0, reading: k.1, mm: Some(simulate(&state, step, *k, person)?) }))
        .collect::<Result<_>>()?;
    if thrown.is_empty() {
        return Err(conflict("Für dich ist hier nichts mehr offen."));
    }
    save_draft(device, project, step, &[capture.draft, thrown.clone()].concat())?;
    Ok(thrown)
}

/// Trägt einen gemessenen Wert in den Entwurf ein oder ändert ihn. Ohne `mm`: Fehlwurf.
pub fn enter(device: &Device, project: &Uuid, step: &str, value: Draft) -> Result<()> {
    let (state, capture) = working(device, project, step, true)?;
    if state.assignment.simulated {
        return Err(conflict("In der Übung wirft und misst das simulierte Katapult."));
    }
    if value.mm.is_some_and(|mm| !(1..=20_000).contains(&mm)) {
        return Err(invalid("Eine Weite liegt zwischen 0,1 und 2000 cm. Kam der Ball nicht auf, ist es ein Fehlwurf."));
    }
    let key = (value.number, value.reading);
    let mut draft = capture.draft;
    match draft.iter_mut().find(|d| (d.number, d.reading) == key) {
        Some(known) => known.mm = value.mm,
        None if capture.open.contains(&key) => draft.push(value),
        None => return Err(conflict("Dieser Wert ist schon eingetragen.")),
    }
    draft.sort_by_key(|d| (d.number, d.reading));
    save_draft(device, project, step, &draft)
}

/// Nimmt einen Wert aus dem Entwurf zurück.
pub fn withdraw(device: &Device, project: &Uuid, step: &str, number: u32, reading: u32) -> Result<()> {
    let state = device.state(project)?;
    if state.assignment.simulated {
        return Err(conflict("Ein Wurf der Übung lässt sich nicht zurücknehmen."));
    }
    let mut draft = draft(device, &state, step)?;
    draft.retain(|d| (d.number, d.reading) != (number, reading));
    save_draft(device, project, step, &draft)
}

/// Gibt den Entwurf als Datenpaket ab. Liefert, wie viele Werte es waren.
pub fn submit(device: &Device, project: &Uuid, step: &str) -> Result<usize> {
    let state = device.state(project)?;
    let draft = draft(device, &state, step)?;
    if draft.is_empty() {
        return Err(conflict("Es gibt noch nichts abzugeben."));
    }
    let row = |d: &Draft| Row { number: d.number, reading: d.reading, mm: d.mm, note: String::new() };
    device.submit_packet(project, step, draft.iter().map(row).collect())?;
    save_draft(device, project, step, &[])?;
    Ok(draft.len())
}

// ---------------------------------------------------------------- Projektleitung

pub fn save_form(device: &Device, project: &Uuid, step: &str, values: Value) -> Result<()> {
    let state = device.state(project)?;
    unblocked(&state, step_of(&state, step)?)?;
    check_form(&state, step, &values)?;
    if state.forms.get(step) != Some(&values) {
        let used = built_on(step).iter().find(|s| state.rows.get(**s).is_some_and(|r| !r.is_empty()));
        if let Some(title) = used.and_then(|s| state.assignment.template.step(s)).map(|s| s.title) {
            return Err(conflict(format!(
                "Dazu gibt es schon Werte unter „{title}“. Streicht sie zuerst, dann lässt sich das ändern."
            )));
        }
    }
    device.save_form(project, step, values)
}

pub fn run(device: &Device, project: &Uuid, step: &str) -> Result<()> {
    let state = device.state(project)?;
    let found = step_of(&state, step)?;
    if state.lead() != device.identity().id() {
        return Err(Error::Forbidden("Auswerten kann nur die Projektleitung.".into()));
    }
    unblocked(&state, found)?;
    let evaluation = evaluate(&state, step)?;
    device.run_analysis(project, step, ENGINE, results(&evaluation))
}

/// Was der Stufe zum Abschluss fehlt.
pub fn missing(state: &State, stage: Stage) -> Vec<String> {
    let mut missing = state.missing(stage);
    for step in state.assignment.template.steps().iter().filter(|s| s.stage == stage) {
        if step.form && state.forms.contains_key(step.id) && !form_done(state, step.id) {
            missing.push(format!("{}: Die Angaben passen nicht mehr zu den Faktoren", step.title));
        }
        let entered = state.rows.get(step.id).map_or(0, |r| r.len());
        if step.data && entered > 0 && !complete(state, step.id) {
            missing.push(format!("{}: erst {entered} von {} Werten", step.title, slots(state, step.id).len()));
        }
    }
    missing
}

pub fn close(device: &Device, project: &Uuid, stage: Stage) -> Result<()> {
    let missing = missing(&device.state(project)?, stage);
    match missing.is_empty() {
        true => device.close_stage(project, stage),
        false => Err(conflict(format!("Zum Abschließen fehlt noch: {}.", missing.join("; ")))),
    }
}
