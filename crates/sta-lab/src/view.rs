//! Was die Oberfläche zeigt. Sie bekommt fertige Sichten und entscheidet nichts selbst: Was hier fehlt, darf diese
//! Person nicht sehen, und warum etwas nicht geht, steht als Text dabei.

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::Value;
use sta_core::{
    stage_title, Assignment, Device, Error, Options, PacketFate, PersonId, Result, Role, Scenario, Skip, Stage,
    StageStatus, State, Step, Template,
};
use uuid::Uuid;

use crate::evaluate::{cells, evaluate, results, verdict, Cell, Evaluation, Verdict, ENGINE};
use crate::exercise::{planned, throws, Setting, Target, KEYS, LEVELS, TARGET};
use crate::work::{blocked, capture, done, missing, step_of, Capture};

/// In welcher Rolle dieses Gerät auf ein Projekt schaut.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Viewer {
    /// Die Kursleitung sieht alles und greift nur über die eingeschalteten Möglichkeiten ein.
    CourseLead,
    Lead,
    Documentation,
    Member,
    /// Aus der Gruppe ausgeschieden.
    Gone,
}

#[derive(Clone, Debug, Serialize)]
pub struct PersonView {
    pub id: PersonId,
    pub name: String,
    pub role: Role,
    pub me: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct StepLine {
    pub id: &'static str,
    pub title: &'static str,
    pub done: bool,
    pub blocked: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct StageView {
    pub stage: Stage,
    pub title: &'static str,
    pub status: StageStatus,
    pub steps: Vec<StepLine>,
    /// Was zum Abschluss fehlt.
    pub missing: Vec<String>,
    /// Die Kursleitung kann diese Stufe jetzt freigeben.
    pub needs_release: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct HintView {
    pub step: Option<String>,
    pub text: String,
    pub at: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct RemarkView {
    pub at: String,
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ProjectView {
    pub id: Uuid,
    pub title: String,
    pub assignment: String,
    pub assignment_id: Uuid,
    pub simulated: bool,
    pub course: Option<Uuid>,
    pub options: Options,
    pub viewer: Viewer,
    pub people: Vec<PersonView>,
    pub stages: Vec<StageView>,
    /// Wo es weitergeht; fehlt, wenn alles abgeschlossen ist.
    pub next: Option<&'static str>,
    pub finished: bool,
    /// Schritte mit Paketen, über die die Projektleitung entscheiden muss.
    pub inbox: BTreeMap<String, usize>,
    pub hints: Vec<HintView>,
    pub remarks: Vec<RemarkView>,
    /// Nur für die Kursleitung.
    pub scenario: Option<Scenario>,
    pub changed: Option<String>,
    /// Das Projekt wartet auf fehlende Einträge.
    pub waiting: bool,
    pub discarded: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct RowView {
    pub number: u32,
    pub cm: f64,
    pub from: String,
    pub setting: Vec<Setting>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PacketView {
    pub id: Uuid,
    pub from: String,
    pub at: String,
    pub values: Vec<(u32, f64)>,
    pub problem: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ReturnedView {
    pub id: Uuid,
    pub numbers: Vec<u32>,
    pub note: String,
    pub at: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AnalysisStatus {
    None,
    Current,
    /// Seit der Auswertung haben sich Werte geändert.
    Outdated,
}

#[derive(Clone, Debug, Serialize)]
pub struct AnalysisView {
    pub status: AnalysisStatus,
    pub at: Option<String>,
    /// Warum sich jetzt nicht auswerten lässt.
    pub why_not: Option<String>,
    pub result: Option<Evaluation>,
    /// Dieses Gerät kommt auf etwas anderes als die Projektleitung.
    pub differs: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct OpinionView {
    pub name: String,
    pub me: bool,
    pub choice: Option<String>,
    pub reason: String,
    /// Warum die Person übersprungen wurde.
    pub skipped: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct JudgementView {
    pub id: String,
    pub revealed: bool,
    /// Muss diese Person noch urteilen?
    pub asked: bool,
    pub own: Option<(String, String)>,
    pub waiting: Vec<PersonView>,
    pub count: usize,
    pub of: usize,
    pub opinions: Vec<OpinionView>,
    pub verdict: Option<Verdict>,
}

#[derive(Clone, Debug, Serialize)]
pub struct FactorView {
    pub key: &'static str,
    pub name: &'static str,
    pub unit: &'static str,
    pub low: f64,
    pub high: f64,
    pub step: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct StepView {
    pub id: &'static str,
    pub title: &'static str,
    pub stage: Stage,
    pub done: bool,
    pub blocked: Option<String>,
    pub target: Target,
    pub factors: Vec<FactorView>,
    pub capture: Option<Capture>,
    pub inbox: Vec<PacketView>,
    pub returned: Vec<ReturnedView>,
    pub rows: Vec<RowView>,
    /// Hat der Schritt Angaben der Projektleitung?
    pub has_form: bool,
    pub form: Option<Value>,
    /// Würfe des Plans nach Kombination, sobald alle da sind. Ohne Mittelwerte: Die rechnet die Gruppe selbst.
    pub by_combination: Vec<Cell>,
    pub analysis: Option<AnalysisView>,
    pub judgement: Option<JudgementView>,
}

pub fn viewer(device: &Device, state: &State) -> Viewer {
    let me = device.identity().id();
    if state.leader() == Some(me) {
        return Viewer::CourseLead;
    }
    match state.person(me).map(|p| p.role) {
        Some(Role::Lead) => Viewer::Lead,
        Some(Role::Documentation) => Viewer::Documentation,
        Some(Role::Member) => Viewer::Member,
        None => Viewer::Gone,
    }
}

fn person_name(state: &State, id: &PersonId) -> String {
    state.people.iter().find(|p| &p.id == id).map_or_else(|| "Unbekannt".into(), |p| p.name.clone())
}

fn person_view(device: &Device, state: &State, id: &PersonId) -> Option<PersonView> {
    let p = state.person(id)?;
    Some(PersonView { id: p.id.clone(), name: p.name.clone(), role: p.role, me: &p.id == device.identity().id() })
}

pub fn project(device: &Device, id: &Uuid) -> Result<ProjectView> {
    let state = device.state(id)?;
    let viewer = viewer(device, &state);
    let template = state.assignment.template;
    let all = template.steps();
    let release = state.assignment.options.release;
    let stages: Vec<StageView> = template
        .stages()
        .into_iter()
        .enumerate()
        .map(|(i, stage)| StageView {
            stage,
            title: stage_title(stage),
            status: state.status(stage),
            missing: missing(&state, stage),
            needs_release: release && i > 0 && !state.released.contains(&stage),
            steps: all
                .iter()
                .filter(|s| s.stage == stage)
                .map(|s| StepLine { id: s.id, title: s.title, done: done(&state, s), blocked: blocked(&state, s) })
                .collect(),
        })
        .collect();
    let mut inbox = BTreeMap::new();
    for pending in device.pending(id)? {
        *inbox.entry(pending.packet.step).or_insert(0) += 1;
    }
    // In der ersten offenen Stufe: der erste offene Schritt, sonst der letzte, denn dort steht der Knopf zum Abschließen.
    let current = template.stages().into_iter().find(|s| !state.closed.contains(s));
    let next = current.and_then(|stage| {
        let mut of_stage = all.iter().filter(|s| s.stage == stage);
        of_stage.clone().find(|s| !done(&state, s)).or_else(|| of_stage.next_back())
    });
    Ok(ProjectView {
        id: *id,
        title: state.group_name.clone(),
        assignment: state.assignment.title.clone(),
        assignment_id: state.assignment.id,
        simulated: state.assignment.simulated,
        course: state.course.as_ref().map(|c| c.id),
        options: state.assignment.options,
        viewer,
        people: state.people.iter().filter_map(|p| person_view(device, &state, &p.id)).collect(),
        finished: stages.iter().all(|s| s.status == StageStatus::Closed),
        stages,
        next: next.map(|s| s.id),
        inbox,
        hints: state
            .hints
            .iter()
            .map(|h| HintView { step: h.step.clone(), text: h.text.clone(), at: h.at.clone() })
            .collect(),
        remarks: state.remarks.iter().map(|r| RemarkView { at: r.at.clone(), text: r.text.clone() }).collect(),
        scenario: (viewer == Viewer::CourseLead).then_some(state.scenario),
        changed: device.last_change(id)?,
        waiting: device.is_waiting(id)?,
        discarded: device.discarded(id)?.len(),
    })
}

fn analysis(state: &State, step: &Step, viewer: Viewer) -> AnalysisView {
    let entry = state.analyses.get(step.id);
    let current = state.analysis_is_current(step.id);
    let why_not = match (viewer, blocked(state, step), evaluate(state, step.id)) {
        (Viewer::Lead, Some(why), _) => Some(why),
        (Viewer::Lead, None, Err(e)) => Some(e.to_string()),
        _ => None,
    };
    let result = current.then(|| evaluate(state, step.id).ok()).flatten();
    let differs = match (entry, &result) {
        (Some(entry), Some(result)) => {
            let mine = results(result);
            // Eine andere Fassung darf anders rechnen; der Hinweis kommt trotzdem, damit niemand rätselt.
            entry.engine != ENGINE
                || entry.results.len() != mine.len()
                || mine.iter().any(|(k, v)| entry.results.get(k).is_none_or(|other| (other - v).abs() > 1))
        }
        (Some(_), None) => current,
        _ => false,
    };
    AnalysisView {
        status: match (entry, current) {
            (None, _) => AnalysisStatus::None,
            (Some(_), true) => AnalysisStatus::Current,
            (Some(_), false) => AnalysisStatus::Outdated,
        },
        at: entry.map(|a| a.at.clone()),
        why_not,
        result,
        differs,
    }
}

fn judgement(device: &Device, state: &State, step: &Step) -> Result<Option<JudgementView>> {
    let Some(j) = state.judgement(step.id).filter(|_| state.analysis_is_current(step.id)) else { return Ok(None) };
    let me = device.identity().id();
    let own = device.own_judgement(&state.project, &j.id)?;
    let skipped = |id: &PersonId| j.skipped.iter().find(|s: &&Skip| &s.person == id).map(|s| s.reason.clone());
    let opinions = match j.revealed {
        false => Vec::new(),
        // In der Reihenfolge der Gruppe, damit die Urteile überall gleich dastehen.
        true => state
            .people
            .iter()
            .map(|p| &p.id)
            .filter(|id| j.commits.contains_key(*id) || skipped(id).is_some())
            .map(|id| {
                let said = j.disclosed.get(id);
                OpinionView {
                    name: person_name(state, id),
                    me: id == me,
                    choice: said.map(|o| o.choice.clone()),
                    reason: said.map(|o| o.reason.clone()).unwrap_or_default(),
                    skipped: skipped(id),
                }
            })
            .collect(),
    };
    let waiting: Vec<_> = state.outstanding(j).iter().filter_map(|p| person_view(device, state, p)).collect();
    Ok(Some(JudgementView {
        id: j.id.clone(),
        revealed: j.revealed,
        asked: !j.revealed && own.is_none() && state.person(me).is_some() && j.participants.contains(me),
        own,
        count: j.commits.len(),
        of: j.commits.len() + waiting.len(),
        waiting,
        opinions,
        verdict: j.revealed.then(|| verdict(state)).transpose()?,
    }))
}

/// `all`: auch Würfe anbieten, die einer anderen Person zugeteilt sind.
pub fn step(device: &Device, id: &Uuid, step: &str, all: bool) -> Result<StepView> {
    let state = device.state(id)?;
    crate::exercise::supported(&state)?;
    let found = step_of(&state, step)?;
    let viewer = viewer(device, &state);
    let cm = |mm: i64| mm as f64 / 10.0;
    let rows = state.rows.get(found.id).into_iter().flatten();
    let inbox = device.pending(id)?.into_iter().filter(|p| p.packet.step == found.id);
    let own = device.own_packets(id)?.into_iter().filter(|p| p.packet.step == found.id);
    let entered = |n: u32| state.rows.get(found.id).is_some_and(|r| r.contains_key(&(n, 0)));
    Ok(StepView {
        id: found.id,
        title: found.title,
        stage: found.stage,
        done: done(&state, found),
        blocked: blocked(&state, found),
        target: TARGET,
        factors: LEVELS
            .iter()
            .zip(KEYS)
            .map(|((factor, low, high), key)| {
                let info = factor.info();
                FactorView { key, name: info.name, unit: info.unit, low: *low, high: *high, step: info.step }
            })
            .collect(),
        capture: found.data.then(|| capture(device, &state, found.id, all)).transpose()?,
        inbox: inbox
            .map(|p| PacketView {
                id: p.packet.id,
                from: person_name(&state, &p.from),
                at: p.at,
                values: p.packet.rows.iter().map(|r| (r.number, cm(r.mm))).collect(),
                problem: p.problem,
            })
            .collect(),
        // Ein zurückgegebenes Paket ist erledigt, sobald seine Würfe auf anderem Weg im Projekt stehen.
        returned: own
            .filter_map(|p| match p.fate {
                Some(PacketFate::Returned { note }) if p.packet.rows.iter().any(|r| !entered(r.number)) => {
                    let numbers = p.packet.rows.iter().map(|r| r.number).collect();
                    Some(ReturnedView { id: p.packet.id, numbers, note, at: p.at })
                }
                _ => None,
            })
            .collect(),
        rows: rows
            .filter(|((n, _), _)| *n <= planned(&state, found.id))
            .map(|((number, _), m)| RowView {
                number: *number,
                cm: cm(m.mm),
                from: person_name(&state, &m.from),
                setting: throws(&state, found.id, *number).unwrap_or_default(),
            })
            .collect(),
        has_form: found.form,
        form: state.forms.get(found.id).cloned(),
        by_combination: match found.id {
            "hand_effects" => cells(&state).unwrap_or_default().into_iter().map(|c| Cell { mean: 0.0, ..c }).collect(),
            _ => Vec::new(),
        },
        analysis: (!found.inputs.is_empty()).then(|| analysis(&state, found, viewer)),
        judgement: if found.judged { judgement(device, &state, found)? } else { None },
    })
}

// ---------------------------------------------------------------- Übersicht

#[derive(Clone, Debug, Serialize)]
pub struct ProjectLine {
    pub id: Uuid,
    pub course: Option<Uuid>,
    pub title: String,
    pub assignment: Option<Uuid>,
    pub assignment_title: String,
    pub viewer: Viewer,
    pub people: Vec<PersonView>,
    pub simulated: bool,
    pub done: usize,
    pub of: usize,
    /// Der nächste Schritt; fehlt, wenn alles abgeschlossen ist.
    pub next: Option<&'static str>,
    pub inbox: usize,
    pub changed: Option<String>,
    /// Der Beitritt ist verschickt, das Projekt aber noch nicht angekommen.
    pub arriving: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct CourseLine {
    pub id: Uuid,
    pub title: String,
    pub leader: String,
    pub mine: bool,
    /// Wer den Kurscode kennt, kann eine Gruppe gründen.
    pub can_found: bool,
    pub assignments: Vec<Assignment>,
}

fn line(device: &Device, id: &Uuid) -> Result<ProjectLine> {
    let view = match project(device, id) {
        Ok(view) => view,
        Err(Error::NotFound(_) | Error::Waiting(_)) => {
            return Ok(ProjectLine {
                id: *id,
                course: None,
                title: device.recall(&format!("arriving:{id}"))?.unwrap_or_else(|| "Neue Gruppe".into()),
                assignment: None,
                assignment_title: String::new(),
                viewer: Viewer::Member,
                people: Vec::new(),
                simulated: false,
                done: 0,
                of: 0,
                next: None,
                inbox: 0,
                changed: None,
                arriving: true,
            })
        }
        Err(e) => return Err(e),
    };
    let steps: Vec<&StepLine> = view.stages.iter().flat_map(|s| &s.steps).collect();
    Ok(ProjectLine {
        id: *id,
        course: view.course,
        assignment: Some(view.assignment_id),
        assignment_title: view.assignment,
        viewer: view.viewer,
        done: steps.iter().filter(|s| s.done).count(),
        of: steps.len(),
        next: view.next.and_then(|n| steps.iter().find(|s| s.id == n)).map(|s| s.title),
        title: view.title,
        people: view.people,
        simulated: view.simulated,
        inbox: view.inbox.values().sum(),
        changed: view.changed,
        arriving: false,
    })
}

pub fn projects(device: &Device) -> Result<Vec<ProjectLine>> {
    device.projects()?.iter().map(|id| line(device, id)).collect()
}

pub fn courses(device: &Device) -> Result<Vec<CourseLine>> {
    let me = device.identity().id();
    let lines = device.courses()?.into_iter().map(|c| {
        let known = device.course_code(&c.id)?.is_some();
        let mine = &c.leader == me;
        Ok(CourseLine {
            id: c.id,
            title: c.title,
            leader: c.leader_name,
            mine,
            can_found: known && !mine,
            assignments: c.assignments,
        })
    });
    lines.collect()
}

/// Oberprojekt für die Übung allein auf dem eigenen Rechner.
pub fn solo() -> Result<Assignment> {
    Assignment::new("Kurzübung", Template::Short, true, Options::default())
}
