//! Was die Oberfläche auslöst: werfen, abgeben, auswerten, abschließen. Rechte prüft `sta-core`; hier kommt dazu, was
//! der Ablauf der Übung verlangt.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sta_core::{stage_title, Device, Result, Role, Row, Stage, StageStatus, State, Step};
use uuid::Uuid;

use crate::evaluate::{check_hand, evaluate, results, ENGINE};
use crate::exercise::{planned, read_setting, supported, throw, Setting};
use crate::{conflict, invalid};

/// Ein Wurf, der gemessen, aber noch nicht abgegeben ist.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Draft {
    pub number: u32,
    pub mm: i64,
}

/// Was diese Person jetzt werfen kann.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Capture {
    pub total: u32,
    /// Nummern im Projekt.
    pub entered: Vec<u32>,
    /// Abgegeben, die Projektleitung hat noch nicht entschieden.
    pub waiting: Vec<u32>,
    pub draft: Vec<Draft>,
    /// Was für diese Person noch zu werfen ist.
    pub open: Vec<u32>,
    /// Was noch niemand geworfen hat, aber einer anderen Person zugeteilt ist.
    pub others: Vec<u32>,
    pub next: Option<u32>,
    pub setting: Vec<Setting>,
}

pub(crate) fn step_of(state: &State, id: &str) -> Result<&'static Step> {
    state.assignment.template.step(id).ok_or(sta_core::Error::Newer)
}

pub(crate) fn complete(state: &State, step: &str) -> bool {
    let rows = state.rows.get(step);
    (1..=planned(state, step)).all(|n| rows.is_some_and(|r| r.contains_key(&(n, 0))))
}

/// Ist der Schritt erledigt?
pub fn done(state: &State, step: &Step) -> bool {
    (!step.form || state.forms.contains_key(step.id))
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

fn draft_key(project: &Uuid, step: &str) -> String {
    format!("draft:{project}:{step}")
}

fn draft(device: &Device, state: &State, step: &str) -> Result<Vec<Draft>> {
    let text = device.recall(&draft_key(&state.project, step))?;
    let saved: Vec<Draft> = text.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    // Hat inzwischen jemand anderes diesen Wurf abgegeben, ist der eigene hinfällig.
    let entered = |n: u32| state.rows.get(step).is_some_and(|r| r.contains_key(&(n, 0)));
    Ok(saved.into_iter().filter(|d| !entered(d.number)).collect())
}

fn save_draft(device: &Device, project: &Uuid, step: &str, draft: &[Draft]) -> Result<()> {
    device.remember(&draft_key(project, step), &serde_json::to_string(draft)?)
}

/// Welche messende Person dieses Gerät ist. `None`: Diese Person misst in der Regel nicht.
fn measuring(device: &Device, state: &State) -> (Option<usize>, usize) {
    let me = device.identity().id();
    let docs: Vec<_> = state.people.iter().filter(|p| p.active() && p.role == Role::Documentation).collect();
    match docs.is_empty() {
        true => ((state.lead() == me).then_some(0), 1),
        false => (docs.iter().position(|p| &p.id == me), docs.len()),
    }
}

/// `all`: auch Würfe übernehmen, die einer anderen Person zugeteilt sind.
pub fn capture(device: &Device, state: &State, step: &str, all: bool) -> Result<Capture> {
    let total = planned(state, step);
    let entered: Vec<u32> =
        state.rows.get(step).into_iter().flatten().map(|((n, _), _)| *n).filter(|n| *n <= total).collect();
    let mut waiting: Vec<u32> = Vec::new();
    for own in device.own_packets(&state.project)?.into_iter().filter(|p| p.fate.is_none() && p.packet.step == step) {
        waiting.extend(own.packet.rows.iter().map(|r| r.number).filter(|n| !entered.contains(n)));
    }
    let draft = draft(device, state, step)?;
    let role = state.person(device.identity().id()).map(|p| p.role);
    let (mine, of) = measuring(device, state);
    let free = |n: &u32| !entered.contains(n) && !waiting.contains(n) && draft.iter().all(|d| d.number != *n);
    // Zwei Dokumentationen teilen sich die Würfe abwechselnd, damit keine Nummer doppelt ankommt.
    let (open, others): (Vec<u32>, Vec<u32>) = match role {
        Some(Role::Lead | Role::Documentation) => {
            (1..=total).filter(free).partition(|n| all || mine == Some((*n as usize - 1) % of))
        }
        _ => (Vec::new(), (1..=total).filter(free).collect()),
    };
    let next = open.first().copied();
    let setting = next.map(|n| crate::exercise::throws(state, step, n)).transpose();
    // Die Bestätigungswürfe haben erst eine Einstellung, wenn sie festliegt.
    let setting = setting.unwrap_or_default().unwrap_or_default();
    Ok(Capture { total, entered, waiting, draft, open, others, next, setting })
}

/// Wirft den nächsten Wurf und legt ihn in den Entwurf.
pub fn throw_next(device: &Device, project: &Uuid, step: &str, all: bool) -> Result<Draft> {
    let state = device.state(project)?;
    supported(&state)?;
    unblocked(&state, step_of(&state, step)?)?;
    let capture = capture(device, &state, step, all)?;
    let number = capture.next.ok_or_else(|| conflict("Für dich ist hier kein Wurf mehr offen."))?;
    let person = measuring(device, &state).0.unwrap_or(0) as u32;
    let thrown = Draft { number, mm: throw(&state, step, number, person)? };
    let mut draft = capture.draft;
    draft.push(thrown.clone());
    save_draft(device, project, step, &draft)?;
    Ok(thrown)
}

/// Gibt den Entwurf als Datenpaket ab. Liefert, wie viele Würfe es waren.
pub fn submit(device: &Device, project: &Uuid, step: &str) -> Result<usize> {
    let state = device.state(project)?;
    let draft = draft(device, &state, step)?;
    if draft.is_empty() {
        return Err(conflict("Es gibt noch nichts abzugeben."));
    }
    let row = |d: &Draft| Row { number: d.number, reading: 0, mm: d.mm, note: String::new() };
    device.submit_packet(project, step, draft.iter().map(row).collect())?;
    save_draft(device, project, step, &[])?;
    Ok(draft.len())
}

pub fn save_form(device: &Device, project: &Uuid, step: &str, values: Value) -> Result<()> {
    let state = device.state(project)?;
    supported(&state)?;
    unblocked(&state, step_of(&state, step)?)?;
    match step {
        "hand_effects" => check_hand(&values)?,
        "setting" => {
            read_setting(&values)?;
            let thrown = state.rows.get("confirmation").is_some_and(|r| !r.is_empty());
            if thrown && state.forms.get("setting") != Some(&values) {
                return Err(conflict(
                    "Zu der alten Einstellung gibt es schon Bestätigungswürfe. Streiche sie zuerst, dann lässt sie sich ändern.",
                ));
            }
        }
        _ => return Err(invalid("Dieser Schritt hat kein Formular.")),
    }
    device.save_form(project, step, values)
}

pub fn run(device: &Device, project: &Uuid, step: &str) -> Result<()> {
    let state = device.state(project)?;
    let found = step_of(&state, step)?;
    if state.lead() != device.identity().id() {
        return Err(sta_core::Error::Forbidden("Auswerten kann nur die Projektleitung.".into()));
    }
    unblocked(&state, found)?;
    let evaluation = evaluate(&state, step)?;
    device.run_analysis(project, step, ENGINE, results(&evaluation))
}

/// Was der Stufe zum Abschluss fehlt.
pub fn missing(state: &State, stage: Stage) -> Vec<String> {
    let mut missing = state.missing(stage);
    for step in state.assignment.template.steps().iter().filter(|s| s.stage == stage && s.data) {
        let entered = state.rows.get(step.id).map_or(0, |r| r.len()) as u32;
        if entered > 0 && !complete(state, step.id) {
            missing.push(format!("{}: erst {entered} von {} Würfen", step.title, planned(state, step.id)));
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
