//! Ein Gerät im Kurs: legt Projekte an, schreibt und prüft Einträge, verteilt sie und nimmt Umschläge an.
//!
//! Das Netz kennt dieses Modul nicht. Es füllt einen Ausgang ([`Device::outbox`]) und nimmt an, was ankommt
//! ([`Device::receive`]); ob ein Server oder eine Datei dazwischen liegt, spielt keine Rolle.

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection};
use serde::Serialize;
use serde_json::Value;
use sta_sim::Scenario;
use uuid::Uuid;

use crate::code::{Code, CodeKey};
use crate::course::{name, Assignment, Behind, CourseDoc, Door, Invite};
use crate::error::{conflict, forbidden, integrity, invalid, not_found, Error, Result};
use crate::flow::Stage;
use crate::identity::{random, Identity, PersonId, Signed, Statement};
use crate::log::{Body, Chain, Correction, CourseRef, Entry, Role, Skip};
use crate::message::{Commit, Disclosure, Join, Message, Need, Packet, Row};
use crate::seal::{self, Envelope};
use crate::state::{fold, Chains, Judgement, PacketFate, State};
use crate::store::Store;

/// So lange gilt ein Gruppencode auf dem Server.
pub const INVITE_HOURS: u32 = 24;
pub(crate) const AFTER_HANDOVER: &str = "Nach der Übertragung der Projektleitung geschrieben";
/// So lange nimmt die Projektleitung einen Beitritt damit noch an: Ihr Laptop kann zwischendurch aus sein.
const INVITE_GRACE_SECONDS: i64 = 72 * 3600;

pub struct Device {
    me: Identity,
    store: Store,
}

/// Was hinter einem eingegebenen Code lag.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Joined {
    Course { course: CourseDoc },
    Group { project: Uuid, group_name: String },
}

/// Ein abgegebenes Datenpaket im Eingang.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Pending {
    pub packet: Packet,
    pub from: PersonId,
    pub at: String,
    /// Warum die Projektleitung es so nicht übernehmen kann.
    pub problem: Option<String>,
}

/// Das eigene Paket und was daraus wurde.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct OwnPacket {
    pub packet: Packet,
    pub at: String,
    pub fate: Option<PacketFate>,
}

fn unix_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Worüber die Beitrittsprüfsumme geht: wer womit beitritt.
fn joining(what: &Uuid, person: &PersonId) -> String {
    format!("{what}:{person}")
}

impl Device {
    pub fn open(me: Identity, conn: Connection) -> Result<Device> {
        let store = Store::open(conn)?;
        match store.meta("person")? {
            None => store.set_meta("person", me.id().as_str())?,
            Some(id) if id == me.id().as_str() => {}
            Some(_) => return Err(forbidden("Diese Datei gehört zu einem anderen Schlüssel.")),
        }
        let device = Device { me, store };
        // Nach einem Update kann diese Fassung verstehen, worauf die vorige gewartet hat.
        for project in device.store.projects()? {
            if device.is_waiting(&project)? {
                device.store.atomic(|| device.advance(&project))?;
            }
        }
        Ok(device)
    }

    pub fn identity(&self) -> &Identity {
        &self.me
    }

    // ---------------------------------------------------------------- Kurs

    /// Legt einen Kurs an. Die Tür gehört auf den Server, der Code an die Tafel.
    pub fn create_course(&self, title: &str, leader_name: &str, assignments: Vec<Assignment>) -> Result<(Code, Door)> {
        let doc = CourseDoc {
            id: Uuid::new_v4(),
            version: 1,
            title: name(title, "Der Kursname")?,
            leader: self.me.id().clone(),
            leader_name: name(leader_name, "Der Name")?,
            assignments,
        };
        let code = Code::generate()?;
        let key = code.key()?;
        let signed = Signed::new(&self.me, &doc)?;
        self.store.put_course(&doc.id, &signed, Some(&code.to_string()), Some(key.bytes()))?;
        let door = Door::new(doc.id, &code, &key, &Behind { course: signed, invite: None }, None)?;
        Ok((code, door))
    }

    pub fn courses(&self) -> Result<Vec<CourseDoc>> {
        Ok(self.store.courses()?.into_iter().map(|c| c.doc).collect())
    }

    /// Der Kurscode, damit die Kursleitung ihn wieder zeigen kann.
    pub fn course_code(&self, course: &Uuid) -> Result<Option<String>> {
        Ok(self.store.course(course)?.and_then(|c| c.code))
    }

    /// Fügt ein Oberprojekt hinzu und schickt das neue Kursdokument an alle, die schon dabei sind. Die Tür ersetzt
    /// die bisherige auf dem Server.
    pub fn add_assignment(&self, course: &Uuid, assignment: Assignment) -> Result<Door> {
        let row = self.store.course(course)?.ok_or_else(|| not_found("Diesen Kurs kennt das Gerät nicht."))?;
        if &row.doc.leader != self.me.id() {
            return Err(forbidden("Oberprojekte legt nur die Kursleitung an."));
        }
        let mut doc = row.doc;
        doc.version += 1;
        doc.assignments.push(assignment);
        let signed = Signed::new(&self.me, &doc)?;
        let (code, key) = row.code.zip(row.key).ok_or_else(|| not_found("Der Kurscode fehlt auf diesem Gerät."))?;
        self.store.atomic(|| {
            self.store.put_course(course, &signed, None, None)?;
            let mut people = std::collections::BTreeSet::new();
            for project in self.store.projects()? {
                if let Ok(state) = self.state(&project) {
                    if state.course.as_ref().is_some_and(|c| &c.id == course) {
                        people.extend(state.people.iter().filter(|p| p.active()).map(|p| p.id.clone()));
                    }
                }
            }
            for person in people {
                self.post(&person, &Message::Course { course: signed.clone() })?;
            }
            Ok(())
        })?;
        let key = CodeKey::from_bytes(&key)?;
        Door::new(*course, &Code::parse(&code)?, &key, &Behind { course: signed, invite: None }, None)
    }

    /// Öffnet das Dokument, das der Server zu einem Code geliefert hat, und tritt bei.
    pub fn enter(&self, code: &Code, key: &CodeKey, document: &str, my_name: &str) -> Result<Joined> {
        let my_name = name(my_name, "Dein Name")?;
        let behind: Behind = serde_json::from_str(&key.unlock(document)?).map_err(|_| Error::Newer)?;
        let doc: CourseDoc = behind.course.open()?;
        if doc.leader != behind.course.from {
            return Err(integrity("Das Kursdokument stammt nicht von der Kursleitung."));
        }
        self.store.atomic(|| {
            let known = self.store.course(&doc.id)?;
            if known.as_ref().is_some_and(|k| k.doc.leader != doc.leader) {
                return Err(integrity("Das Kursdokument stammt nicht von der bekannten Kursleitung."));
            }
            let group = behind.invite.is_some();
            let (code, bytes) = match group {
                true => (None, None),
                false => (Some(code.to_string()), Some(key.bytes().as_slice())),
            };
            let newest = known.filter(|k| k.doc.version > doc.version).map_or(behind.course, |k| k.signed);
            self.store.put_course(&doc.id, &newest, code.as_deref(), bytes)?;
            self.store.set_meta("name", &my_name)?;
            let Some(invite) = behind.invite else {
                return Ok(Joined::Course { course: doc });
            };
            let (id, first, lead) = (&invite.project, invite.first.as_str(), invite.lead.as_str());
            self.store.put_project(id, Some(first), Some(lead), Some(&doc.id))?;
            let join = Signed::new(&self.me, &Join { group: invite.group, name: my_name })?;
            let proof = key.proof(&joining(&invite.group, self.me.id()));
            self.post(&invite.lead, &Message::Join { join, proof })?;
            Ok(Joined::Group { project: invite.project, group_name: invite.group_name })
        })
    }

    /// Der zuletzt verwendete eigene Name.
    pub fn my_name(&self) -> Result<Option<String>> {
        self.store.meta("name")
    }

    /// Der Name für alles, was dieses Gerät ab jetzt anlegt oder betritt.
    pub fn set_my_name(&self, my_name: &str) -> Result<()> {
        self.store.set_meta("name", &name(my_name, "Dein Name")?)
    }

    /// Die Tür zu einem eigenen Kurs, falls der Server sie noch nicht hat.
    pub fn course_door(&self, course: &Uuid) -> Result<Door> {
        let row = self.store.course(course)?.ok_or_else(|| not_found("Diesen Kurs kennt das Gerät nicht."))?;
        if &row.doc.leader != self.me.id() {
            return Err(forbidden("Das kann nur die Kursleitung."));
        }
        let (code, key) = row.code.zip(row.key).ok_or_else(|| not_found("Der Kurscode fehlt auf diesem Gerät."))?;
        let behind = Behind { course: row.signed, invite: None };
        Door::new(*course, &Code::parse(&code)?, &CodeKey::from_bytes(&key)?, &behind, None)
    }

    /// Merkt sich etwas nur auf diesem Gerät, etwa einen Entwurf. Geht nie an andere.
    pub fn remember(&self, key: &str, value: &str) -> Result<()> {
        self.store.set_meta(&format!("app:{key}"), value)
    }

    pub fn recall(&self, key: &str) -> Result<Option<String>> {
        self.store.meta(&format!("app:{key}"))
    }

    /// Wann zuletzt etwas ins Protokoll kam.
    pub fn last_change(&self, project: &Uuid) -> Result<Option<String>> {
        let chains = self.store.chains(project)?;
        Ok(chains.lead.last().into_iter().chain(chains.course.last()).map(|e| e.at.clone()).max())
    }

    // ---------------------------------------------------------------- Projekt anlegen

    /// Legt das Projekt einer neuen Gruppe an. Wer es anlegt, leitet es.
    pub fn create_project(&self, course: &Uuid, assignment: &Uuid, group_name: &str) -> Result<Uuid> {
        let row = self.store.course(course)?.ok_or_else(|| not_found("Diesen Kurs kennt das Gerät nicht."))?;
        let key = row.key.ok_or_else(|| forbidden("Ein neues Projekt braucht den Kurscode."))?;
        let assignment =
            row.doc.assignment(assignment).ok_or_else(|| not_found("Dieses Oberprojekt gibt es nicht."))?;
        if &row.doc.leader == self.me.id() {
            return Err(forbidden("Die Kursleitung kann kein Gruppenprojekt leiten."));
        }
        self.create(Some(&row.doc), assignment, Uuid::new_v4(), group_name, Some(&CodeKey::from_bytes(&key)?), &[])
    }

    /// Dieselbe Gruppe beginnt ein weiteres Oberprojekt. Wer es anlegt, leitet es; die anderen sind gleich dabei.
    pub fn continue_group(&self, project: &Uuid, assignment: &Uuid) -> Result<Uuid> {
        let state = self.state(project)?;
        let course = state.course.as_ref().ok_or_else(|| forbidden("Ein lokales Projekt hat keine Gruppe."))?;
        let row = self.store.course(&course.id)?.ok_or_else(|| not_found("Diesen Kurs kennt das Gerät nicht."))?;
        let assignment =
            row.doc.assignment(assignment).ok_or_else(|| not_found("Dieses Oberprojekt gibt es nicht."))?;
        if state.person(self.me.id()).is_none() {
            return Err(forbidden("Das kann nur, wer zur Gruppe gehört."));
        }
        for other in self.store.projects()? {
            if self.state(&other).is_ok_and(|s| s.group == state.group && s.assignment.id == assignment.id) {
                return Err(conflict("Die Gruppe hat in diesem Oberprojekt schon ein Projekt."));
            }
        }
        // Wer die Gruppe gegründet hat, ist nie beigetreten und hat deshalb keinen Beleg. Diese Person beginnt.
        let others: Vec<_> = state.people.iter().filter(|p| p.active() && &p.id != self.me.id()).collect();
        let joins: Option<Vec<Signed>> = others.iter().map(|p| p.join.clone()).collect();
        let joins =
            joins.ok_or_else(|| forbidden("Das nächste Projekt legt die Person an, die die Gruppe gegründet hat."))?;
        self.create(Some(&row.doc), assignment, state.group, &state.group_name, None, &joins)
    }

    /// Ein Projekt nur auf diesem Gerät. Es lässt sich später nicht mit einem Kurs verbinden.
    pub fn create_local_project(&self, assignment: &Assignment, title: &str) -> Result<Uuid> {
        self.create(None, assignment, Uuid::new_v4(), title, None, &[])
    }

    fn create(
        &self,
        doc: Option<&CourseDoc>,
        assignment: &Assignment,
        group: Uuid,
        group_name: &str,
        key: Option<&CodeKey>,
        joins: &[Signed],
    ) -> Result<Uuid> {
        let id = Uuid::new_v4();
        let my_name = match (self.my_name()?, doc) {
            (Some(name), _) => name,
            (None, None) => "Ich".to_string(),
            (None, Some(_)) => return Err(invalid("Dein Name fehlt.")),
        };
        let body = Body::ProjectCreated {
            group,
            group_name: name(group_name, "Der Gruppenname")?,
            name: my_name,
            seed: hex::encode(random::<16>()?),
            course: doc.map(|d| CourseRef { id: d.id, leader: d.leader.clone() }),
            assignment: assignment.clone(),
        };
        self.store.atomic(|| {
            self.store.put_project(&id, None, None, doc.map(|d| &d.id))?;
            let first = Entry::next(&self.me, id, None, 0, &body)?;
            fold(std::slice::from_ref(&first), &[], doc)?;
            self.store.put_entry(&first)?;
            if let (Some(doc), Some(key)) = (doc, key) {
                let proof = Some(key.proof(&joining(&id, self.me.id())));
                self.post(&doc.leader, &Message::Entries { entries: vec![first], proof })?;
                self.store.set_sent(&id, &doc.leader, 1, 0)?;
            }
            for join in joins {
                self.append(&id, &Body::MemberAdded { join: join.clone() })?;
            }
            self.settle(&id)?;
            Ok(id)
        })
    }

    /// Einladung für die Gruppe: neuer Code und die Tür dazu.
    pub fn invite(&self, project: &Uuid) -> Result<(Code, Door)> {
        let state = self.leading(project)?;
        let course = state.course.as_ref().ok_or_else(|| forbidden("Ein lokales Projekt hat keine Gruppe."))?;
        let row = self.store.course(&course.id)?.ok_or_else(|| not_found("Diesen Kurs kennt das Gerät nicht."))?;
        let chains = self.store.chains(project)?;
        let invite = Invite {
            project: *project,
            group: state.group,
            group_name: state.group_name.clone(),
            lead: self.me.id().clone(),
            first: chains.lead[0].hash.clone(),
        };
        let code = Code::generate()?;
        let key = code.key()?;
        self.store.conn.execute(
            "INSERT INTO invites VALUES (?1, ?2, ?3, ?4)",
            params![
                state.group.to_string(),
                project.to_string(),
                key.bytes().as_slice(),
                unix_now() + INVITE_GRACE_SECONDS
            ],
        )?;
        let behind = Behind { course: row.signed, invite: Some(invite) };
        let door = Door::new(course.id, &code, &key, &behind, Some(INVITE_HOURS))?;
        Ok((code, door))
    }

    // ---------------------------------------------------------------- Lesen

    pub fn projects(&self) -> Result<Vec<Uuid>> {
        self.store.projects()
    }

    pub fn state(&self, project: &Uuid) -> Result<State> {
        let chains = self.store.chains(project)?;
        self.fold(&chains)
    }

    fn fold(&self, chains: &Chains) -> Result<State> {
        let first = chains.lead.first().ok_or_else(|| not_found("Das Projekt ist noch nicht angekommen."))?;
        let doc = match first.body()? {
            Body::ProjectCreated { course: Some(course), .. } => self.store.course(&course.id)?.map(|c| c.doc),
            _ => None,
        };
        fold(&chains.lead, &chains.course, doc.as_ref())
    }

    /// Datenpakete, über die noch nicht entschieden ist. Sichtbar für Projektleitung und Kursleitung.
    pub fn pending(&self, project: &Uuid) -> Result<Vec<Pending>> {
        let state = self.state(project)?;
        if state.lead() != self.me.id() && state.leader() != Some(self.me.id()) {
            return Ok(Vec::new());
        }
        let mut pending = Vec::new();
        for (_, signed) in self.store.inbox(project)? {
            let Ok(packet) = signed.open::<Packet>() else { continue };
            if !state.packets.contains_key(&packet.id) {
                let problem = state.check_packet(&signed).err().map(|e| e.to_string());
                pending.push(Pending { packet, from: signed.from, at: signed.at, problem });
            }
        }
        Ok(pending)
    }

    pub fn own_packets(&self, project: &Uuid) -> Result<Vec<OwnPacket>> {
        let state = self.state(project)?;
        let mut own = Vec::new();
        for m in self.store.mine(project, true)?.into_iter().filter(|m| m.kind == Packet::KIND) {
            let packet: Packet = m.signed.open()?;
            let fate = state.packets.get(&packet.id).cloned();
            own.push(OwnPacket { packet, at: m.signed.at, fate });
        }
        Ok(own)
    }

    /// Einträge, die nicht gelten, etwa von einer früheren Projektleitung nach der Übertragung.
    pub fn discarded(&self, project: &Uuid) -> Result<Vec<Entry>> {
        self.store.strays(project, false)
    }

    /// Wartet das Projekt auf fehlende Einträge oder eine neuere App?
    pub fn is_waiting(&self, project: &Uuid) -> Result<bool> {
        Ok(!self.store.strays(project, true)?.is_empty())
    }

    pub fn problems(&self) -> Result<Vec<(String, String)>> {
        let mut statement = self.store.conn.prepare("SELECT at, text FROM problems ORDER BY n DESC LIMIT 200")?;
        let rows = statement.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Vermerkt etwas, das beim Abgleich auffiel.
    pub fn note(&self, text: &str) -> Result<()> {
        self.store.problem(None, text)
    }

    // ---------------------------------------------------------------- Projektleitung

    fn leading(&self, project: &Uuid) -> Result<State> {
        let state = self.state(project)?;
        match state.lead() == self.me.id() {
            true => Ok(state),
            false => Err(forbidden("Das kann nur die Projektleitung.")),
        }
    }

    /// Schreibt einen Eintrag in die eigene Kette. Er muss auf dem jetzigen Stand gültig sein.
    fn append(&self, project: &Uuid, body: &Body) -> Result<State> {
        let mut chains = self.store.chains(project)?;
        let seen = match body.chain() {
            Chain::Lead => chains.course.len() as u32,
            Chain::Course => 0,
        };
        let entry = Entry::next(&self.me, *project, chains.of(body.chain()).last(), seen, body)?;
        chains.of(body.chain()).push(entry.clone());
        let state = self.fold(&chains)?;
        self.store.put_entry(&entry)?;
        Ok(state)
    }

    fn write(&self, project: &Uuid, body: Body) -> Result<()> {
        self.store.atomic(|| {
            self.append(project, &body)?;
            self.settle(project)
        })
    }

    pub fn set_role(&self, project: &Uuid, person: &PersonId, role: Role) -> Result<()> {
        self.write(project, Body::RoleChanged { person: person.clone(), role })
    }

    pub fn remove_member(&self, project: &Uuid, person: &PersonId) -> Result<()> {
        self.write(project, Body::MemberRemoved { person: person.clone() })
    }

    pub fn save_form(&self, project: &Uuid, step: &str, values: Value) -> Result<()> {
        self.write(project, Body::FormSaved { step: step.into(), values })
    }

    pub fn accept_packet(&self, project: &Uuid, packet: &Uuid) -> Result<()> {
        let signed = self.find_packet(project, packet)?;
        self.write(project, Body::PacketAccepted { packet: signed })
    }

    pub fn return_packet(&self, project: &Uuid, packet: &Uuid, note: &str) -> Result<()> {
        let person = self.find_packet(project, packet)?.from;
        self.write(project, Body::PacketReturned { packet: *packet, person, note: note.trim().into() })
    }

    fn find_packet(&self, project: &Uuid, packet: &Uuid) -> Result<Signed> {
        let id = packet.to_string();
        let found = self.store.inbox(project)?.into_iter().find(|(key, _)| key.split(':').next_back() == Some(&id));
        found.map(|(_, signed)| signed).ok_or_else(|| not_found("Dieses Paket liegt nicht im Eingang."))
    }

    pub fn correct_row(
        &self,
        project: &Uuid,
        step: &str,
        (number, reading): (u32, u32),
        to: Correction,
        reason: &str,
    ) -> Result<()> {
        self.write(project, Body::RowCorrected { step: step.into(), number, reading, to, reason: reason.into() })
    }

    /// Hält eine Auswertung fest. Ab jetzt sehen sie alle; ist der Schritt mit Urteil, beginnt die Runde.
    pub fn run_analysis(&self, project: &Uuid, step: &str, engine: &str, results: BTreeMap<String, i64>) -> Result<()> {
        let input = self.state(project)?.input_hash(step)?;
        self.write(project, Body::AnalysisRun { step: step.into(), engine: engine.into(), input, results })
    }

    pub fn reveal(&self, project: &Uuid, judgement: &str, skipped: Vec<Skip>) -> Result<()> {
        self.write(project, Body::JudgementRevealed { judgement: judgement.into(), skipped })
    }

    pub fn close_stage(&self, project: &Uuid, stage: Stage) -> Result<()> {
        self.write(project, Body::StageClosed { stage })
    }

    pub fn reopen_stage(&self, project: &Uuid, stage: Stage, reason: &str) -> Result<()> {
        self.write(project, Body::StageReopened { stage, reason: reason.into() })
    }

    // ---------------------------------------------------------------- Alle in der Gruppe

    /// Gibt Messwerte ab. Bei der Projektleitung gelten sie sofort, sonst nach der Übernahme.
    pub fn submit_packet(&self, project: &Uuid, step: &str, rows: Vec<Row>) -> Result<Uuid> {
        let packet = Packet { id: Uuid::new_v4(), project: *project, step: step.into(), rows };
        let signed = Signed::new(&self.me, &packet)?;
        self.state(project)?.check_packet(&signed)?;
        self.store.atomic(|| {
            self.store.put_mine(&packet.id.to_string(), project, &signed, None)?;
            self.settle(project)
        })?;
        Ok(packet.id)
    }

    /// Urteilt verdeckt. An die Gruppe geht nur eine Prüfsumme; der Inhalt folgt nach dem Aufdecken von selbst.
    pub fn judge(&self, project: &Uuid, judgement: &str, choice: &str, reason: &str) -> Result<()> {
        let (choice, reason) = (choice.trim(), reason.trim());
        if choice.is_empty() || choice.chars().count() > 80 || reason.chars().count() > 2000 {
            return Err(invalid("Das Urteil braucht eine Auswahl, die Begründung hat höchstens 2000 Zeichen."));
        }
        let state = self.state(project)?;
        let open = |j: &&Judgement| j.id == judgement && !j.revealed && j.participants.contains(self.me.id());
        let j = state.judgements.iter().find(open);
        j.filter(|j| state.analyses.get(&j.step).is_some_and(|a| a.id == j.id))
            .ok_or_else(|| conflict("Hier gibt es für dich nichts zu beurteilen."))?;
        let secret = Disclosure {
            project: *project,
            judgement: judgement.into(),
            choice: choice.into(),
            reason: reason.into(),
            nonce: hex::encode(random::<32>()?),
        };
        let commit = Commit { project: *project, judgement: judgement.into(), hash: secret.hash(self.me.id())? };
        let signed = Signed::new(&self.me, &commit)?;
        self.store.atomic(|| {
            let id = format!("commit:{judgement}");
            if !self.store.put_mine(&id, project, &signed, Some(&serde_json::to_string(&secret)?))? {
                return Err(conflict("Du hast hier schon geurteilt."));
            }
            self.settle(project)
        })
    }

    /// Das eigene Urteil, auch solange es verdeckt ist.
    pub fn own_judgement(&self, project: &Uuid, judgement: &str) -> Result<Option<(String, String)>> {
        let id = format!("commit:{judgement}");
        let mine = self.store.mine(project, true)?.into_iter().find(|m| m.id == id);
        let Some(secret) = mine.and_then(|m| m.secret) else { return Ok(None) };
        let secret: Disclosure = serde_json::from_str(&secret)?;
        Ok(Some((secret.choice, secret.reason)))
    }

    // ---------------------------------------------------------------- Kursleitung

    pub fn release_stage(&self, project: &Uuid, stage: Stage) -> Result<()> {
        self.write(project, Body::StageReleased { stage })
    }

    pub fn send_hint(&self, project: &Uuid, step: Option<&str>, text: &str) -> Result<()> {
        self.write(project, Body::HintSent { step: step.map(Into::into), text: text.trim().into() })
    }

    pub fn assign_scenario(&self, project: &Uuid, scenario: Scenario) -> Result<()> {
        self.write(project, Body::ScenarioAssigned { scenario })
    }

    /// Überträgt die Projektleitung. Die neue Leitung beginnt mit dem Stand, den dieses Gerät jetzt hat.
    pub fn transfer_lead(&self, project: &Uuid, to: &PersonId, reason: &str) -> Result<()> {
        let state = self.state(project)?;
        let body = Body::LeadTransferred {
            to: to.clone(),
            base_seq: state.lead_seq,
            base_hash: state.lead_hash.clone(),
            reason: reason.trim().into(),
        };
        self.store.atomic(|| {
            self.append(project, &body)?;
            self.store.restart(project)?;
            self.settle(project)
        })
    }

    // ---------------------------------------------------------------- Abgleich

    fn post(&self, to: &PersonId, message: &Message) -> Result<()> {
        self.store.put_outbox(&seal::seal(to, message)?)
    }

    pub fn outbox(&self, limit: u32) -> Result<Vec<Envelope>> {
        self.store.outbox(limit)
    }

    /// Wie viele Umschläge noch nicht beim Server sind.
    pub fn unsent(&self) -> Result<u32> {
        Ok(self.store.conn.query_row("SELECT count(*) FROM outbox", [], |r| r.get(0))?)
    }

    pub fn sent_off(&self, ids: &[Uuid]) -> Result<()> {
        self.store.atomic(|| self.store.sent_off(ids))
    }

    /// Bis zu welcher Nummer das Gerät die Umschläge des Servers kennt.
    pub fn cursor(&self) -> Result<i64> {
        Ok(self.store.meta("cursor")?.and_then(|t| t.parse().ok()).unwrap_or(0))
    }

    /// Merkt sich den Server. `true`: Es ist ein anderer als bisher, und das Abholen beginnt von vorn.
    pub fn meet_server(&self, server: &str) -> Result<bool> {
        if self.store.meta("server")?.as_deref() == Some(server) {
            return Ok(false);
        }
        self.store.atomic(|| {
            let changed = self.cursor()? > 0;
            self.store.set_meta("server", server)?;
            self.store.set_meta("cursor", "0")?;
            Ok(changed)
        })
    }

    /// Merkt sich, welche Kurse der Server zu diesem Gerät kennt. `true`: Es hat sich etwas geändert.
    pub fn set_registered(&self, courses: &[Uuid]) -> Result<bool> {
        let now = serde_json::to_string(courses)?;
        if self.store.meta("registered")?.as_deref() == Some(now.as_str()) {
            return Ok(false);
        }
        self.store.set_meta("registered", &now)?;
        Ok(true)
    }

    /// Kennt der Server den Kurs? `None`, solange das Gerät ihn noch nie gefragt hat.
    pub fn is_registered(&self, course: &Uuid) -> Result<Option<bool>> {
        let Some(text) = self.store.meta("registered")? else { return Ok(None) };
        Ok(Some(serde_json::from_str::<Vec<Uuid>>(&text)?.contains(course)))
    }

    /// Alles, was noch nicht verschickt ist, als Datei. Die Umschläge bleiben im Ausgang; doppelt ankommen dürfen sie.
    pub fn export_file(&self) -> Result<String> {
        let envelopes = self.outbox(10_000)?;
        match envelopes.is_empty() {
            true => Err(conflict("Es gibt nichts weiterzugeben.")),
            false => seal::to_file(envelopes),
        }
    }

    /// Liest eine Datei von einem anderen Gerät. Liefert, wie viele Umschläge für dieses Gerät dabei waren.
    pub fn import_file(&self, text: &str) -> Result<usize> {
        let mine: Vec<_> = seal::from_file(text)?.into_iter().filter(|e| &e.to == self.me.id()).collect();
        if mine.is_empty() {
            return Err(invalid("In der Datei ist nichts für dieses Gerät."));
        }
        for envelope in &mine {
            self.take(envelope)?;
        }
        Ok(mine.len())
    }

    /// Nimmt Umschläge vom Server an, in ihrer Reihenfolge und mit ihrer Nummer.
    pub fn receive(&self, envelopes: &[(i64, Envelope)]) -> Result<()> {
        for (n, envelope) in envelopes {
            self.store.atomic(|| {
                self.take(envelope)?;
                self.store.set_meta("cursor", &n.to_string())
            })?;
        }
        Ok(())
    }

    /// Ein fehlerhafter Umschlag wird vermerkt und hält die folgenden nicht auf. Nur Fehler der Datei brechen ab.
    fn take(&self, envelope: &Envelope) -> Result<()> {
        let handled = seal::open(&self.me, envelope).and_then(|m| self.store.atomic(|| self.handle(m)));
        match handled {
            Err(Error::Db(e)) => Err(Error::Db(e)),
            Err(e) => self.store.problem(None, &e.to_string()),
            Ok(()) => Ok(()),
        }
    }

    fn handle(&self, message: Message) -> Result<()> {
        match message {
            Message::Entries { entries, proof } => self.take_entries(entries, proof.as_deref()),
            Message::Join { join, proof } => self.take_join(join, &proof),
            Message::Submission { project, submission } => self.take_submission(&project, submission),
            Message::Need { need } => self.answer(&need),
            Message::Course { course } => {
                let doc: CourseDoc = course.open()?;
                let known = self.store.course(&doc.id)?.ok_or_else(|| forbidden("Ein fremdes Kursdokument kam an."))?;
                if known.doc.leader != course.from || doc.leader != course.from {
                    return Err(integrity("Ein Kursdokument stammt nicht von der Kursleitung."));
                }
                if doc.version > known.doc.version {
                    self.store.put_course(&doc.id, &course, None, None)?;
                    for project in self.store.projects()? {
                        self.advance(&project)?;
                    }
                }
                Ok(())
            }
        }
    }

    fn take_entries(&self, entries: Vec<Entry>, proof: Option<&str>) -> Result<()> {
        let Some(project) = entries.first().map(|e| e.project) else { return Ok(()) };
        for entry in &entries {
            if entry.project != project {
                return Err(integrity("Ein Umschlag mischt mehrere Projekte."));
            }
            entry.verify()?;
        }
        if self.store.project(&project)?.is_none() {
            self.admit(&project, &entries, proof)?;
        }
        for entry in &entries {
            self.store.put_stray(entry, true, "")?;
        }
        self.advance(&project)
    }

    /// Nimmt ein unbekanntes Projekt nur an, wenn klar ist, woher es kommt: Die Kursleitung prüft den Kurscode, eine
    /// Gruppe erkennt die Person, die es angelegt hat.
    fn admit(&self, project: &Uuid, entries: &[Entry], proof: Option<&str>) -> Result<()> {
        let first = entries
            .iter()
            .find(|e| e.chain == Chain::Lead && e.seq == 1)
            .ok_or_else(|| forbidden("Einträge zu einem unbekannten Projekt kamen an."))?;
        let Body::ProjectCreated { group, course: Some(course), .. } = first.body()? else {
            return Err(forbidden("Ein unbekanntes Projekt ohne Kurs kam an."));
        };
        let row =
            self.store.course(&course.id)?.ok_or_else(|| forbidden("Ein Projekt aus einem fremden Kurs kam an."))?;
        let by_code = match (proof, &row.key) {
            (Some(proof), Some(key)) if &row.doc.leader == self.me.id() => {
                CodeKey::from_bytes(key)?.check_proof(&joining(project, &first.author), proof)
            }
            _ => false,
        };
        let mut by_group = false;
        for known in self.store.projects()? {
            let same =
                |s: State| s.group == group && s.course.as_ref() == Some(&course) && s.person(&first.author).is_some();
            by_group |= self.state(&known).is_ok_and(same);
        }
        match by_code || by_group {
            true => self.store.put_project(project, None, None, Some(&course.id)),
            false => Err(forbidden("Ein Projekt ohne gültigen Kurscode kam an.")),
        }
    }

    /// Hängt wartende Einträge an, soweit sie jetzt passen, und fragt nach, wenn eine Lücke bleibt.
    fn advance(&self, project: &Uuid) -> Result<()> {
        let mut chains = self.store.chains(project)?;
        let (pinned, inviter) = self.store.project(project)?.unwrap_or_default();
        let mut changed = false;
        'again: loop {
            // Ab hier gilt die alte Projektleitung nicht mehr.
            let handover = chains.course.iter().rev().find_map(|e| match e.body() {
                Ok(Body::LeadTransferred { base_seq, .. }) => Some((e.seq, base_seq)),
                _ => None,
            });
            for entry in self.store.strays(project, true)? {
                if entry.chain == Chain::Lead && handover.is_some_and(|(at, base)| entry.seen < at && entry.seq > base)
                {
                    self.store.put_stray(&entry, false, AFTER_HANDOVER)?;
                    continue;
                }
                let have = chains.of(entry.chain).len() as u32;
                if entry.chain == Chain::Lead && entry.seen > chains.course.len() as u32 || entry.seq > have + 1 {
                    continue;
                }
                if entry.chain == Chain::Course && chains.lead.is_empty() {
                    continue;
                }
                if entry.seq <= have {
                    match entry.seq > 0 && chains.of(entry.chain)[entry.seq as usize - 1].hash == entry.hash {
                        true => self.store.drop_stray(&entry.hash)?,
                        false => {
                            self.store.put_stray(&entry, false, "An dieser Stelle steht schon ein anderer Eintrag")?
                        }
                    }
                    continue;
                }
                if entry.chain == Chain::Lead && entry.seq == 1 && pinned.as_ref().is_some_and(|p| p != &entry.hash) {
                    self.store.put_stray(&entry, false, "Gehört nicht zu dem Projekt, zu dem eingeladen wurde")?;
                    continue;
                }
                let mut next = chains.clone();
                let mut cut = Vec::new();
                if let Ok(Body::LeadTransferred { base_seq, base_hash, .. }) = entry.body() {
                    let base = base_seq as usize;
                    if next.lead.len() < base {
                        continue;
                    }
                    if base == 0 || next.lead[base - 1].hash != base_hash {
                        self.store
                            .problem(Some(project), "Die Projektleitung hat verschiedene Fassungen verschickt.")?;
                        self.store.put_stray(&entry, false, "Schließt nicht an den hiesigen Stand an")?;
                        continue;
                    }
                    cut = next.lead.split_off(base);
                }
                next.of(entry.chain).push(entry.clone());
                match self.fold(&next) {
                    Ok(_) => {
                        if matches!(entry.body(), Ok(Body::LeadTransferred { .. })) {
                            self.store.cut_lead(project, &cut)?;
                            self.store.restart(project)?;
                        }
                        self.store.put_entry(&entry)?;
                        self.store.drop_stray(&entry.hash)?;
                        chains = next;
                        changed = true;
                        continue 'again;
                    }
                    Err(Error::Db(e)) => return Err(Error::Db(e)),
                    Err(Error::Waiting(_) | Error::Newer) => {}
                    Err(e) => {
                        let text = e.to_string();
                        self.store.problem(Some(project), &format!("Ein Eintrag wurde abgewiesen: {text}"))?;
                        self.store.put_stray(&entry, false, &text)?;
                    }
                }
            }
            break;
        }
        if changed {
            self.settle(project)?;
        }
        let (lead, course) = (chains.lead.len() as u32, chains.course.len() as u32);
        let gap = self.store.strays(project, true)?.iter().any(|e| {
            let have = if e.chain == Chain::Lead { lead } else { course };
            let base = match e.body() {
                Ok(Body::LeadTransferred { base_seq, .. }) => base_seq > lead,
                _ => false,
            };
            e.seen > course || e.seq > have + 1 || base || lead == 0
        });
        if gap && self.store.ask_once(project, lead, course)? {
            let need = Signed::new(&self.me, &Need { project: *project, lead_seq: lead, course_seq: course })?;
            let mut whom: Vec<PersonId> = Vec::new();
            match self.fold(&chains) {
                Ok(state) => whom.extend([Some(state.lead().clone()), state.leader().cloned()].into_iter().flatten()),
                Err(_) => whom.extend(inviter.and_then(|i| PersonId::parse(&i).ok())),
            }
            for person in whom.iter().filter(|p| *p != self.me.id()) {
                self.post(person, &Message::Need { need: need.clone() })?;
            }
        }
        Ok(())
    }

    fn answer(&self, signed: &Signed) -> Result<()> {
        let need: Need = signed.open()?;
        let state = self.state(&need.project)?;
        if state.person(&signed.from).is_none() && state.leader() != Some(&signed.from) {
            return Err(forbidden("Jemand außerhalb der Gruppe fragt nach Einträgen."));
        }
        let chains = self.store.chains(&need.project)?;
        let mut entries: Vec<Entry> = chains.course.into_iter().filter(|e| e.seq > need.course_seq).collect();
        entries.extend(chains.lead.into_iter().filter(|e| e.seq > need.lead_seq));
        match entries.is_empty() {
            true => Ok(()),
            false => self.post(&signed.from, &Message::Entries { entries, proof: None }),
        }
    }

    fn take_join(&self, join: Signed, proof: &str) -> Result<()> {
        let Join { group, .. } = join.open()?;
        let mut statement =
            self.store.conn.prepare("SELECT project, key FROM invites WHERE grp = ?1 AND expires > ?2")?;
        let invites = statement
            .query_map(params![group.to_string(), unix_now()], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let text = joining(&group, &join.from);
        for (project, key) in invites {
            if CodeKey::from_bytes(&key)?.check_proof(&text, proof) {
                let project = Uuid::parse_str(&project).map_err(|_| integrity("Eine Einladung ist beschädigt."))?;
                if self.leading(&project)?.person(&join.from).is_some() {
                    return Ok(());
                }
                self.append(&project, &Body::MemberAdded { join })?;
                return self.settle(&project);
            }
        }
        Err(forbidden("Ein Beitritt ohne gültigen Gruppencode kam an."))
    }

    fn take_submission(&self, project: &Uuid, submission: Signed) -> Result<()> {
        let id = match submission.kind.as_str() {
            Packet::KIND => submission.open::<Packet>()?.id.to_string(),
            Commit::KIND => format!("commit:{}", submission.open::<Commit>()?.judgement),
            Disclosure::KIND => format!("disclosure:{}", submission.open::<Disclosure>()?.judgement),
            _ => return Err(Error::Newer),
        };
        if self.store.project(project)?.is_none() {
            return Err(forbidden("Eine Abgabe zu einem unbekannten Projekt kam an."));
        }
        // Die Kennung der Person gehört dazu, sonst könnte jemand die Abgabe einer anderen verdrängen.
        self.store.put_inbox(&format!("{}:{id}", submission.from), project, &submission)?;
        match self.store.chains(project)?.lead.is_empty() {
            true => Ok(()),
            false => self.settle(project),
        }
    }

    /// Alles, was ein Gerät von selbst tut, nachdem sich ein Projekt geändert hat.
    fn settle(&self, project: &Uuid) -> Result<()> {
        loop {
            let state = self.state(project)?;
            let acted = match state.lead() == self.me.id() {
                true => self.enter_submissions(&state)?,
                false => false,
            };
            if !acted && !self.follow_up(&state)? {
                return self.distribute(&state);
            }
        }
    }

    /// Projektleitung: Urteile aus dem Eingang ins Protokoll übernehmen. Pakete warten auf eine Entscheidung.
    fn enter_submissions(&self, state: &State) -> Result<bool> {
        for (id, signed) in self.store.inbox(&state.project)? {
            let body = match signed.kind.as_str() {
                Commit::KIND => Body::JudgementCommitted { commit: signed },
                Disclosure::KIND => Body::JudgementDisclosed { disclosure: signed },
                _ => {
                    let packet: Packet = signed.open()?;
                    let own = &signed.from == self.me.id();
                    if state.packets.contains_key(&packet.id) {
                        self.store.inbox_done(&id)?;
                    } else if own && state.check_packet(&signed).is_ok() {
                        self.append(&state.project, &Body::PacketAccepted { packet: signed })?;
                        self.store.inbox_done(&id)?;
                        return Ok(true);
                    }
                    continue;
                }
            };
            let entered = self.append(&state.project, &body);
            self.store.inbox_done(&id)?;
            match entered {
                Ok(_) => return Ok(true),
                Err(Error::Db(e)) => return Err(Error::Db(e)),
                // Doppelt oder zu spät, etwa nach einer neueren Auswertung.
                Err(Error::Conflict(_)) => {}
                Err(e) => self.store.problem(Some(&state.project), &e.to_string())?,
            }
        }
        Ok(false)
    }

    /// Eigene Abgaben zur jetzigen Projektleitung bringen und das eigene Urteil nach dem Aufdecken nachreichen.
    fn follow_up(&self, state: &State) -> Result<bool> {
        let me = self.me.id();
        for m in self.store.mine(&state.project, false)? {
            let done = match m.kind.as_str() {
                Packet::KIND => state.packets.contains_key(&m.signed.open::<Packet>()?.id),
                Commit::KIND => {
                    let id = m.signed.open::<Commit>()?.judgement;
                    let j = state.judgements.iter().find(|j| j.id == id);
                    let known = j.is_some_and(|j| j.commits.contains_key(me));
                    if let (true, Some(j), Some(secret)) = (known, j, &m.secret) {
                        if j.revealed && !j.disclosed.contains_key(me) {
                            let signed = Signed::new(&self.me, &serde_json::from_str::<Disclosure>(secret)?)?;
                            if self.store.put_mine(&format!("disclosure:{id}"), &state.project, &signed, None)? {
                                return Ok(true);
                            }
                        }
                    }
                    // Erst nach dem Aufdecken ist ein Urteil erledigt. Verschickt wird es bis dahin nur einmal.
                    if known && j.is_some_and(|j| !j.revealed) {
                        self.store.mine_sent_to(&m.id, state.lead())?;
                        continue;
                    }
                    known || j.is_some_and(|j| j.revealed)
                }
                _ => {
                    let id = m.signed.open::<Disclosure>()?.judgement;
                    state.judgements.iter().any(|j| j.id == id && j.disclosed.contains_key(me))
                }
            };
            if done {
                self.store.mine_done(&m.id)?;
                continue;
            }
            if m.sent_to.as_deref() == Some(state.lead().as_str()) {
                continue;
            }
            self.store.mine_sent_to(&m.id, state.lead())?;
            if state.lead() == me {
                self.store.put_inbox(&format!("{me}:{}", m.id), &state.project, &m.signed)?;
                return Ok(true);
            }
            let message = Message::Submission { project: state.project, submission: m.signed };
            self.post(state.lead(), &message)?;
            if let (Packet::KIND, Some(leader)) = (m.kind.as_str(), state.leader()) {
                self.post(leader, &message)?;
            }
        }
        Ok(false)
    }

    /// Schickt neue Einträge an alle, die sie sehen dürfen. Nur wer eine Kette schreibt, verteilt sie.
    fn distribute(&self, state: &State) -> Result<()> {
        let me = self.me.id();
        let (is_lead, is_leader) = (state.lead() == me, state.leader() == Some(me));
        if !is_lead && !is_leader {
            return Ok(());
        }
        let chains = self.store.chains(&state.project)?;
        let everyone = state.people.iter().map(|p| (&p.id, p.removed_at));
        let leader = state.leader().into_iter().map(|l| (l, None));
        for (person, removed_at) in everyone.chain(leader).filter(|(p, _)| *p != me) {
            let sent = self.store.sent(&state.project, person)?;
            // Wer ausgeschieden ist, erfährt das noch, danach nichts mehr.
            let lead_to = removed_at.unwrap_or(state.lead_seq);
            if removed_at.is_some() && (sent.is_none() || is_leader) {
                continue;
            }
            let (lead_from, course_from) = sent.unwrap_or((0, 0));
            let news = if is_lead { lead_to > lead_from } else { state.course_seq > course_from };
            if !news {
                continue;
            }
            // Wer von diesem Gerät noch nichts hat, bekommt beide Ketten ganz. Doppeltes schadet nicht.
            let mut entries = Vec::new();
            if is_leader || sent.is_none() {
                entries.extend(chains.course.iter().filter(|e| e.seq > course_from).cloned());
            }
            if is_lead || sent.is_none() {
                entries.extend(chains.lead.iter().filter(|e| e.seq > lead_from && e.seq <= lead_to).cloned());
            }
            self.post(person, &Message::Entries { entries, proof: None })?;
            self.store.set_sent(&state.project, person, lead_to.max(lead_from), state.course_seq)?;
        }
        Ok(())
    }
}

/// Nur für Tests: Blick in die Datei und ein zweites Gerät mit denselben Beitrittsdaten.
#[doc(hidden)]
impl Device {
    pub fn dump_for_tests(&self) -> Result<String> {
        let mut out = String::new();
        for table in ["meta", "courses", "projects", "entries", "strays", "mine", "inbox", "outbox", "problems"] {
            let mut statement = self.store.conn.prepare(&format!("SELECT * FROM {table}"))?;
            let columns = statement.column_count();
            let mut rows = statement.query([])?;
            while let Some(row) = rows.next()? {
                for i in 0..columns {
                    out.push_str(&format!("{:?}|", row.get_ref(i)?.as_str().unwrap_or_default()));
                }
                out.push('\n');
            }
        }
        Ok(out)
    }

    pub fn copy_joining_for_tests(&self, from: &Device, project: &Uuid) -> Result<()> {
        for c in from.store.courses()? {
            self.store.put_course(&c.doc.id, &c.signed, None, None)?;
        }
        let (first, lead) = from.store.project(project)?.unwrap_or_default();
        self.store.put_project(project, first.as_deref(), lead.as_deref(), None)
    }
}
