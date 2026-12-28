//! Der Stand eines Projekts, berechnet aus dem Protokoll. Hier stehen alle Rechte und Regeln: Ein Eintrag, der
//! dagegen verstößt, wird auf jedem Gerät abgewiesen.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::{json, Value};
use sta_sim::Scenario;
use uuid::Uuid;

use crate::canonical::to_canonical;
use crate::course::{name, Assignment, CourseDoc};
use crate::error::{conflict, forbidden, integrity, invalid, not_found, Error, Result};
use crate::flow::{Stage, Step};
use crate::identity::{sha256_hex, PersonId, Signed};
use crate::log::{Body, Chain, Correction, CourseRef, Entry, Role, Skip};
use crate::message::{Commit, Disclosure, Join, Packet};

pub const MAX_PEOPLE: usize = 6;
pub const MAX_DOCUMENTATION: usize = 2;
const MAX_ROWS: usize = 500;
const MAX_FORM: usize = 64 * 1024;
/// 20 m, weiter wirft kein Tischkatapult.
const MAX_MM: i64 = 20_000;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Person {
    pub id: PersonId,
    pub name: String,
    pub role: Role,
    /// Nummer des Eintrags, mit dem die Person ausgeschieden ist.
    pub removed_at: Option<u32>,
    /// Belegt den Beitritt; fehlt bei der Person, die das Projekt angelegt hat.
    #[serde(skip)]
    pub join: Option<Signed>,
}

impl Person {
    pub fn active(&self) -> bool {
        self.removed_at.is_none()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StageStatus {
    /// Die vorige Stufe ist offen, oder die Freigabe fehlt.
    Locked,
    Open,
    Closed,
    /// Eine frühere Stufe wurde wieder geöffnet.
    Recheck,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Measured {
    /// Ohne Wert: Fehlwurf.
    pub mm: Option<i64>,
    pub note: String,
    pub from: PersonId,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case", tag = "type")]
pub enum PacketFate {
    Accepted,
    Returned { note: String },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Analysis {
    /// Prüfsumme des Eintrags, zugleich Kennung des Urteils dazu.
    pub id: String,
    pub engine: String,
    pub input: String,
    pub results: BTreeMap<String, i64>,
    pub at: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Judgement {
    pub id: String,
    pub step: String,
    pub participants: BTreeSet<PersonId>,
    pub commits: BTreeMap<PersonId, String>,
    pub skipped: Vec<Skip>,
    pub revealed: bool,
    pub disclosed: BTreeMap<PersonId, Opinion>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Opinion {
    pub choice: String,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Hint {
    pub step: Option<String>,
    pub text: String,
    pub at: String,
}

/// Was im Verlauf auffallen soll: Korrekturen, Wiederöffnen, Übertragung.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Remark {
    pub at: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct State {
    pub project: Uuid,
    pub group: Uuid,
    pub group_name: String,
    pub course: Option<CourseRef>,
    pub assignment: Assignment,
    pub seed: String,
    pub scenario: Scenario,
    pub people: Vec<Person>,
    pub closed: BTreeSet<Stage>,
    pub recheck: BTreeSet<Stage>,
    pub released: BTreeSet<Stage>,
    pub forms: BTreeMap<String, Value>,
    #[serde(serialize_with = "rows_as_list")]
    pub rows: BTreeMap<String, BTreeMap<(u32, u32), Measured>>,
    pub packets: BTreeMap<Uuid, PacketFate>,
    pub analyses: BTreeMap<String, Analysis>,
    pub judgements: Vec<Judgement>,
    pub hints: Vec<Hint>,
    pub remarks: Vec<Remark>,
    pub lead_seq: u32,
    pub lead_hash: String,
    pub course_seq: u32,
    pub course_hash: Option<String>,
    seen: u32,
}

fn rows_as_list<S: serde::Serializer>(
    rows: &BTreeMap<String, BTreeMap<(u32, u32), Measured>>,
    s: S,
) -> std::result::Result<S::Ok, S::Error> {
    s.collect_map(rows.iter().map(|(step, rows)| {
        let list: Vec<Value> = rows
            .iter()
            .map(|((number, reading), v)| json!({"number": number, "reading": reading, "mm": v.mm, "note": v.note, "from": v.from}))
            .collect();
        (step, list)
    }))
}

fn reason(text: &str, what: &str) -> Result<()> {
    match text.trim().is_empty() || text.chars().count() > 2000 {
        true => Err(invalid(format!("{what} braucht einen Text mit höchstens 2000 Zeichen."))),
        false => Ok(()),
    }
}

/// Berechnet den Stand. Einträge der Kursleitung kommen an die Stelle, an der die Projektleitung sie kannte; was
/// sie noch nicht kannte, ans Ende.
pub fn fold(lead: &[Entry], course: &[Entry], doc: Option<&CourseDoc>) -> Result<State> {
    let first = lead.first().ok_or_else(|| not_found("Das Projekt hat noch keinen Eintrag."))?;
    let mut state = State::create(first, doc)?;
    for entry in &lead[1..] {
        if entry.seen < state.seen {
            return Err(integrity("Die Reihenfolge der Einträge stimmt nicht."));
        }
        let known = course
            .get(..entry.seen as usize)
            .ok_or_else(|| Error::Waiting("Ein Eintrag der Kursleitung ist noch nicht angekommen.".into()))?;
        for from_course in &known[state.course_seq as usize..] {
            state.apply_course(from_course)?;
        }
        state.seen = entry.seen;
        state.apply_lead(entry)?;
    }
    for from_course in &course[state.course_seq as usize..] {
        state.apply_course(from_course)?;
    }
    Ok(state)
}

impl State {
    fn create(entry: &Entry, doc: Option<&CourseDoc>) -> Result<State> {
        let Body::ProjectCreated { group, group_name, name: person, seed, course, assignment } = entry.body()? else {
            return Err(integrity("Das Protokoll beginnt nicht mit dem Anlegen des Projekts."));
        };
        if entry.seq != 1 || entry.prev.is_some() || entry.seen != 0 {
            return Err(integrity("Der erste Eintrag des Protokolls ist beschädigt."));
        }
        if let Some(course) = &course {
            let doc = doc.filter(|d| d.id == course.id);
            let known = doc
                .and_then(|d| d.assignment(&assignment.id))
                .ok_or_else(|| Error::Waiting("Das Kursdokument dazu ist noch nicht angekommen.".into()))?;
            if known != &assignment || doc.is_some_and(|d| d.leader != course.leader) {
                return Err(integrity("Das Projekt passt nicht zum Kursdokument."));
            }
        }
        Ok(State {
            project: entry.project,
            group,
            group_name: name(&group_name, "Der Gruppenname")?,
            course,
            assignment,
            seed,
            scenario: Scenario::Normal,
            people: vec![Person {
                id: entry.author.clone(),
                name: name(&person, "Der Name")?,
                role: Role::Lead,
                removed_at: None,
                join: None,
            }],
            closed: BTreeSet::new(),
            recheck: BTreeSet::new(),
            released: BTreeSet::new(),
            forms: BTreeMap::new(),
            rows: BTreeMap::new(),
            packets: BTreeMap::new(),
            analyses: BTreeMap::new(),
            judgements: Vec::new(),
            hints: Vec::new(),
            remarks: Vec::new(),
            lead_seq: 1,
            lead_hash: entry.hash.clone(),
            course_seq: 0,
            course_hash: None,
            seen: 0,
        })
    }

    pub fn person(&self, id: &PersonId) -> Option<&Person> {
        self.people.iter().find(|p| &p.id == id && p.active())
    }

    pub fn lead(&self) -> &PersonId {
        &self.people.iter().find(|p| p.role == Role::Lead).expect("es gibt immer eine Projektleitung").id
    }

    pub fn leader(&self) -> Option<&PersonId> {
        self.course.as_ref().map(|c| &c.leader)
    }

    fn active(&self) -> impl Iterator<Item = &Person> {
        self.people.iter().filter(|p| p.active())
    }

    fn step(&self, id: &str) -> Result<&'static Step> {
        self.assignment.template.step(id).ok_or(Error::Newer)
    }

    pub fn status(&self, stage: Stage) -> StageStatus {
        if self.closed.contains(&stage) {
            return StageStatus::Closed;
        }
        if self.recheck.contains(&stage) {
            return StageStatus::Recheck;
        }
        match self.before_closed(stage) && self.is_released(stage) {
            true => StageStatus::Open,
            false => StageStatus::Locked,
        }
    }

    fn before_closed(&self, stage: Stage) -> bool {
        self.assignment.template.stages().iter().filter(|s| **s < stage).all(|s| self.closed.contains(s))
    }

    fn is_released(&self, stage: Stage) -> bool {
        !self.assignment.options.release
            || self.assignment.template.stages().first() == Some(&stage)
            || self.released.contains(&stage)
    }

    fn writable(&self, id: &str) -> Result<&'static Step> {
        let step = self.step(id)?;
        match self.status(step.stage) {
            StageStatus::Open | StageStatus::Recheck => Ok(step),
            StageStatus::Closed => {
                Err(conflict("Die Stufe ist abgeschlossen. Zum Ändern muss sie wieder geöffnet werden."))
            }
            StageStatus::Locked => Err(conflict("Die Stufe ist noch nicht offen.")),
        }
    }

    /// Prüfsumme über alles, was in die Auswertung eingeht. Fehlt etwas, sagt der Fehler, was.
    pub fn input_hash(&self, step: &str) -> Result<String> {
        let step = self.step(step)?;
        if step.inputs.is_empty() {
            return Err(invalid(format!("„{}“ hat keine Auswertung.", step.title)));
        }
        let mut inputs = Vec::new();
        for id in step.inputs {
            let source = self.step(id)?;
            let form = self.forms.get(*id);
            let rows = self.rows.get(*id).filter(|r| !r.is_empty());
            if (source.form && form.is_none()) || (source.data && rows.is_none()) {
                return Err(conflict(format!("Für die Auswertung fehlt noch: {}.", source.title)));
            }
            let rows: Vec<_> = rows.into_iter().flatten().map(|((n, r), v)| json!([n, r, v.mm])).collect();
            inputs.push(json!({"step": id, "form": form, "rows": rows}));
        }
        Ok(sha256_hex(to_canonical(&json!({"step": step.id, "inputs": inputs}))?.as_bytes()))
    }

    /// Liegt eine Auswertung vor, die zu den jetzigen Werten passt?
    pub fn analysis_is_current(&self, step: &str) -> bool {
        self.analyses.get(step).is_some_and(|a| self.input_hash(step).is_ok_and(|h| h == a.input))
    }

    /// Das Urteil zur jetzigen Auswertung eines Schritts.
    pub fn judgement(&self, step: &str) -> Option<&Judgement> {
        let current = &self.analyses.get(step)?.id;
        self.judgements.iter().find(|j| &j.id == current)
    }

    /// Wer noch urteilen muss. Ausgeschiedene zählen nicht.
    pub fn outstanding(&self, judgement: &Judgement) -> Vec<PersonId> {
        let open = |p: &&PersonId| !judgement.commits.contains_key(*p) && self.person(p).is_some();
        judgement.participants.iter().filter(open).cloned().collect()
    }

    /// Was zum Abschluss der Stufe fehlt.
    pub fn missing(&self, stage: Stage) -> Vec<String> {
        let mut missing = Vec::new();
        for step in self.assignment.template.steps().iter().filter(|s| s.stage == stage) {
            let mut need = |ok: bool, what: &str| {
                if !ok {
                    missing.push(format!("{}: {what}", step.title));
                }
            };
            need(!step.form || self.forms.contains_key(step.id), "Angaben fehlen");
            need(!step.data || self.rows.get(step.id).is_some_and(|r| !r.is_empty()), "Messwerte fehlen");
            if !step.inputs.is_empty() {
                let current = self.analysis_is_current(step.id);
                need(current, "Auswertung fehlt oder ist überholt");
                let judged = self.judgement(step.id).is_some_and(|j| j.revealed);
                need(!step.judged || !current || judged, "Urteile sind nicht aufgedeckt");
            }
        }
        missing
    }

    fn follows(entry: &Entry, seq: u32, prev: Option<&String>) -> Result<()> {
        match entry.seq == seq + 1 && entry.prev.as_ref() == prev {
            true => Ok(()),
            false => Err(integrity("Ein Eintrag schließt nicht an seinen Vorgänger an.")),
        }
    }

    fn apply_course(&mut self, entry: &Entry) -> Result<()> {
        Self::follows(entry, self.course_seq, self.course_hash.as_ref())?;
        if self.leader() != Some(&entry.author) {
            return Err(forbidden("Dieser Eintrag stammt nicht von der Kursleitung."));
        }
        let options = self.assignment.options;
        let allowed = |on: bool| match on {
            true => Ok(()),
            false => Err(forbidden("Diese Möglichkeit ist im Oberprojekt ausgeschaltet.")),
        };
        // Außer der Übertragung, die ihren Anschluss nennt, darf hier nichts vom Stand der Projektleitung
        // abhängen: Die Stelle, an der der Eintrag wirkt, verschiebt sich, bis sie ihn kennt.
        match entry.body()? {
            Body::StageReleased { stage } => {
                allowed(options.release)?;
                if !self.assignment.template.stages().contains(&stage) {
                    return Err(invalid("Diese Stufe gibt es im Projekt nicht."));
                }
                self.released.insert(stage);
            }
            Body::HintSent { step, text } => {
                allowed(options.hints)?;
                reason(&text, "Der Hinweis")?;
                if let Some(step) = &step {
                    self.step(step)?;
                }
                self.hints.push(Hint { step, text, at: entry.at.clone() });
            }
            Body::ScenarioAssigned { scenario } => {
                allowed(options.scenarios)?;
                self.scenario = scenario;
            }
            Body::LeadTransferred { to, base_seq, base_hash, reason: why } => {
                allowed(options.transfer)?;
                reason(&why, "Die Übertragung")?;
                if (self.lead_seq, &self.lead_hash) != (base_seq, &base_hash) {
                    return Err(integrity("Die Übertragung schließt nicht an diesen Stand an."));
                }
                let role = self.person(&to).ok_or_else(|| not_found("Die Person gehört nicht zur Gruppe."))?.role;
                if role == Role::Lead {
                    return Err(conflict("Die Person leitet das Projekt bereits."));
                }
                let new_name = self.person(&to).expect("eben gefunden").name.clone();
                for p in self.people.iter_mut().filter(|p| p.removed_at.is_none()) {
                    if p.id == to {
                        p.role = Role::Lead;
                    } else if p.role == Role::Lead {
                        p.role = role;
                    }
                }
                self.remark(entry, format!("Projektleitung an {new_name} übertragen: {why}"));
            }
            _ => return Err(integrity("Ein Eintrag steht in der falschen Kette.")),
        }
        self.course_seq = entry.seq;
        self.course_hash = Some(entry.hash.clone());
        Ok(())
    }

    fn apply_lead(&mut self, entry: &Entry) -> Result<()> {
        Self::follows(entry, self.lead_seq, Some(&self.lead_hash))?;
        if entry.author != *self.lead() {
            return Err(forbidden("Dieser Eintrag stammt nicht von der Projektleitung."));
        }
        match entry.body()? {
            Body::MemberAdded { join } => self.add_member(join)?,
            Body::RoleChanged { person, role } => {
                self.other(&person)?;
                let count = self.active().filter(|p| p.role == Role::Documentation && p.id != person).count();
                match role {
                    Role::Lead => return Err(forbidden("Die Projektleitung überträgt nur die Kursleitung.")),
                    Role::Documentation if count >= MAX_DOCUMENTATION => {
                        return Err(conflict(format!("Mehr als {MAX_DOCUMENTATION} Dokumentationen gibt es nicht.")))
                    }
                    _ => self.other(&person)?.role = role,
                }
            }
            Body::MemberRemoved { person } => self.other(&person)?.removed_at = Some(entry.seq),
            Body::FormSaved { step, values } => {
                let found = self.writable(&step)?;
                if !found.form || !values.is_object() || to_canonical(&values)?.len() > MAX_FORM {
                    return Err(invalid(format!("Für „{}“ sind diese Angaben nicht vorgesehen.", found.title)));
                }
                self.forms.insert(step, values);
            }
            Body::PacketAccepted { packet } => self.accept_packet(&packet)?,
            Body::PacketReturned { packet, person, note } => {
                self.person(&person).ok_or_else(|| not_found("Die Person gehört nicht zur Gruppe."))?;
                reason(&note, "Die Rückgabe")?;
                self.undecided(&packet)?;
                self.packets.insert(packet, PacketFate::Returned { note });
            }
            Body::RowCorrected { step, number, reading, to, reason: why } => {
                let title = self.writable(&step)?.title;
                reason(&why, "Die Korrektur")?;
                let rows = self.rows.entry(step).or_default();
                let old =
                    rows.get_mut(&(number, reading)).ok_or_else(|| not_found("Diesen Messwert gibt es nicht."))?;
                let say = |mm: Option<i64>| mm.map_or("Fehlwurf".to_string(), |mm| format!("{mm} mm"));
                let before = say(old.mm);
                let text = match to {
                    Correction::Strike => {
                        rows.remove(&(number, reading));
                        format!("{title}, Nr. {number}: {before} gestrichen: {why}")
                    }
                    _ => {
                        let mm = if let Correction::Value(mm) = to { Some(mm) } else { None };
                        mm.map_or(Ok(()), check_mm)?;
                        old.mm = mm;
                        format!("{title}, Nr. {number}: {before} auf {} geändert: {why}", say(mm))
                    }
                };
                self.remark(entry, text);
            }
            Body::AnalysisRun { step, engine, input, results } => {
                let found = self.writable(&step)?;
                if self.input_hash(&step)? != input {
                    return Err(integrity("Die Auswertung passt nicht zu den Werten im Protokoll."));
                }
                if self.analyses.get(&step).is_some_and(|a| a.input == input && a.engine == engine) {
                    return Err(conflict("Seit der letzten Auswertung hat sich nichts geändert."));
                }
                if found.judged {
                    self.judgements.push(Judgement {
                        id: entry.hash.clone(),
                        step: step.clone(),
                        participants: self.active().map(|p| p.id.clone()).collect(),
                        commits: BTreeMap::new(),
                        skipped: Vec::new(),
                        revealed: false,
                        disclosed: BTreeMap::new(),
                    });
                }
                let analysis = Analysis { id: entry.hash.clone(), engine, input, results, at: entry.at.clone() };
                self.analyses.insert(step, analysis);
            }
            Body::JudgementCommitted { commit } => {
                let Commit { project, judgement, hash } = commit.open()?;
                self.same_project(&project)?;
                self.person(&commit.from).ok_or_else(|| not_found("Die Person gehört nicht zur Gruppe."))?;
                let j = self.open_judgement(&judgement)?;
                if j.revealed || !j.participants.contains(&commit.from) {
                    return Err(conflict("Zu dieser Auswertung nimmt die App kein Urteil dieser Person mehr an."));
                }
                if j.commits.contains_key(&commit.from) {
                    return Err(conflict("Diese Person hat bereits geurteilt."));
                }
                j.commits.insert(commit.from, hash);
            }
            Body::JudgementRevealed { judgement, skipped } => {
                let j = self.open_judgement(&judgement)?.clone();
                if j.revealed || j.commits.is_empty() {
                    return Err(conflict("Hier gibt es nichts aufzudecken."));
                }
                for skip in &skipped {
                    reason(&skip.reason, "Das Überspringen")?;
                }
                let open: BTreeSet<_> = self.outstanding(&j).into_iter().collect();
                let named: BTreeSet<_> = skipped.iter().map(|s| s.person.clone()).collect();
                if open != named {
                    return Err(conflict("Aufdecken geht erst, wenn alle geurteilt haben oder übersprungen sind."));
                }
                let j = self.open_judgement(&judgement)?;
                (j.revealed, j.skipped) = (true, skipped);
            }
            Body::JudgementDisclosed { disclosure } => {
                let d: Disclosure = disclosure.open()?;
                self.same_project(&d.project)?;
                let j = self.any_judgement(&d.judgement)?;
                if !j.revealed || j.disclosed.contains_key(&disclosure.from) {
                    return Err(conflict("Dieses Urteil wird jetzt nicht erwartet."));
                }
                if j.commits.get(&disclosure.from) != Some(&d.hash(&disclosure.from)?) {
                    return Err(integrity("Das Urteil weicht von der Prüfsumme ab, die vorher abgegeben wurde."));
                }
                j.disclosed.insert(disclosure.from, Opinion { choice: d.choice, reason: d.reason });
            }
            Body::StageClosed { stage } => {
                if !matches!(self.status(stage), StageStatus::Open | StageStatus::Recheck) || !self.before_closed(stage)
                {
                    return Err(conflict("Diese Stufe lässt sich jetzt nicht abschließen."));
                }
                let missing = self.missing(stage);
                if !missing.is_empty() {
                    return Err(conflict(format!("Zum Abschließen fehlt noch: {}.", missing.join("; "))));
                }
                self.recheck.remove(&stage);
                self.closed.insert(stage);
            }
            Body::StageReopened { stage, reason: why } => {
                reason(&why, "Das Wiederöffnen")?;
                if !self.closed.remove(&stage) {
                    return Err(conflict("Diese Stufe ist nicht abgeschlossen."));
                }
                for later in self.assignment.template.stages().into_iter().filter(|s| *s > stage) {
                    if self.closed.remove(&later) || self.touched(later) {
                        self.recheck.insert(later);
                    }
                }
                self.remark(entry, format!("{} wieder geöffnet: {why}", stage_title(stage)));
            }
            _ => return Err(integrity("Ein Eintrag steht in der falschen Kette.")),
        }
        self.lead_seq = entry.seq;
        self.lead_hash = entry.hash.clone();
        Ok(())
    }

    fn touched(&self, stage: Stage) -> bool {
        self.assignment.template.steps().iter().filter(|s| s.stage == stage).any(|s| {
            self.forms.contains_key(s.id)
                || self.analyses.contains_key(s.id)
                || self.rows.get(s.id).is_some_and(|r| !r.is_empty())
        })
    }

    fn remark(&mut self, entry: &Entry, text: String) {
        self.remarks.push(Remark { at: entry.at.clone(), text });
    }

    fn same_project(&self, project: &Uuid) -> Result<()> {
        match project == &self.project {
            true => Ok(()),
            false => Err(integrity("Das gehört zu einem anderen Projekt.")),
        }
    }

    /// Eine Person der Gruppe außer der Projektleitung.
    fn other(&mut self, id: &PersonId) -> Result<&mut Person> {
        match self.people.iter_mut().find(|p| &p.id == id && p.removed_at.is_none()) {
            Some(p) if p.role != Role::Lead => Ok(p),
            Some(_) => Err(forbidden("Die Projektleitung überträgt nur die Kursleitung.")),
            None => Err(not_found("Die Person gehört nicht zur Gruppe.")),
        }
    }

    fn add_member(&mut self, join: Signed) -> Result<()> {
        let Join { group, name: person } = join.open()?;
        if group != self.group {
            return Err(integrity("Der Beitritt gilt einer anderen Gruppe."));
        }
        if self.course.is_none() {
            return Err(forbidden("Ein lokales Projekt hat nur eine Person."));
        }
        let person = name(&person, "Der Name")?;
        if self.person(&join.from).is_some() || self.leader() == Some(&join.from) {
            return Err(conflict("Die Person gehört bereits zum Projekt."));
        }
        if self.active().count() >= MAX_PEOPLE {
            return Err(conflict(format!("Mehr als {MAX_PEOPLE} Personen passen nicht in eine Gruppe.")));
        }
        let id = join.from.clone();
        self.people.retain(|p| p.id != id);
        self.people.push(Person { id, name: person, role: Role::Member, removed_at: None, join: Some(join) });
        Ok(())
    }

    fn undecided(&self, packet: &Uuid) -> Result<()> {
        match self.packets.contains_key(packet) {
            true => Err(conflict("Über dieses Paket ist schon entschieden.")),
            false => Ok(()),
        }
    }

    /// Prüft ein Paket und liefert die Werte. Auch für die Anzeige im Eingang, bevor die Projektleitung entscheidet.
    pub fn check_packet(&self, signed: &Signed) -> Result<Packet> {
        let packet: Packet = signed.open()?;
        self.same_project(&packet.project)?;
        self.undecided(&packet.id)?;
        match self.person(&signed.from).map(|p| p.role) {
            Some(Role::Lead | Role::Documentation) => {}
            _ => return Err(forbidden("Messwerte geben nur Dokumentation und Projektleitung ab.")),
        }
        let step = self.writable(&packet.step)?;
        if !step.data {
            return Err(invalid(format!("„{}“ hat keine Messwerte.", step.title)));
        }
        if packet.rows.is_empty() || packet.rows.len() > MAX_ROWS {
            return Err(invalid(format!("Ein Paket hat 1 bis {MAX_ROWS} Werte.")));
        }
        let known = self.rows.get(&packet.step);
        let mut keys = BTreeSet::new();
        let mut taken = Vec::new();
        for row in &packet.rows {
            row.mm.map_or(Ok(()), check_mm)?;
            if row.number == 0 || row.note.chars().count() > 500 {
                return Err(invalid("Wurfnummern beginnen bei 1, Notizen haben höchstens 500 Zeichen."));
            }
            let key = (row.number, row.reading);
            if !keys.insert(key) || known.is_some_and(|k| k.contains_key(&key)) {
                taken.push(row.number.to_string());
            }
        }
        match taken.is_empty() {
            true => Ok(packet),
            false => Err(conflict(format!("Diese Nummern gibt es schon: {}.", taken.join(", ")))),
        }
    }

    fn accept_packet(&mut self, signed: &Signed) -> Result<()> {
        let packet = self.check_packet(signed)?;
        let rows = self.rows.entry(packet.step).or_default();
        for row in packet.rows {
            rows.insert((row.number, row.reading), Measured { mm: row.mm, note: row.note, from: signed.from.clone() });
        }
        self.packets.insert(packet.id, PacketFate::Accepted);
        Ok(())
    }

    fn any_judgement(&mut self, id: &str) -> Result<&mut Judgement> {
        self.judgements.iter_mut().find(|j| j.id == id).ok_or_else(|| not_found("Dieses Urteil gibt es nicht."))
    }

    /// Ein Urteil, dessen Auswertung noch gilt.
    fn open_judgement(&mut self, id: &str) -> Result<&mut Judgement> {
        if !self.analyses.values().any(|a| a.id == id) {
            return Err(conflict("Zu diesem Schritt gibt es inzwischen eine neuere Auswertung."));
        }
        self.any_judgement(id)
    }
}

fn check_mm(mm: i64) -> Result<()> {
    match (1..=MAX_MM).contains(&mm) {
        true => Ok(()),
        false => Err(invalid(format!("Eine Weite liegt zwischen 1 mm und {} m.", MAX_MM / 1000))),
    }
}

pub fn stage_title(stage: Stage) -> &'static str {
    match stage {
        Stage::Define => "Define",
        Stage::Measure => "Measure",
        Stage::Analyze => "Analyze",
        Stage::Improve => "Improve",
        Stage::Control => "Control",
    }
}

/// Die Einträge einer Kette, wie sie im Speicher liegen.
#[derive(Clone, Debug, Default)]
pub(crate) struct Chains {
    pub lead: Vec<Entry>,
    pub course: Vec<Entry>,
}

impl Chains {
    pub fn of(&mut self, chain: Chain) -> &mut Vec<Entry> {
        match chain {
            Chain::Lead => &mut self.lead,
            Chain::Course => &mut self.course,
        }
    }
}
