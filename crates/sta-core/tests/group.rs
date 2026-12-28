//! Sechs Geräte und eine Poststelle im Speicher: Kursleitung, Projektleitung, zwei Dokumentationen, ein Mitglied und
//! jemand aus einer anderen Gruppe.

use std::collections::{BTreeMap, HashMap};

use rusqlite::Connection;
use serde_json::{json, Value};
use sta_core::*;
use uuid::Uuid;

/// Hält Umschläge wie der Server: je Empfänger in der Reihenfolge des Eingangs.
#[derive(Default)]
struct Office {
    mail: HashMap<PersonId, Vec<Envelope>>,
}

impl Office {
    fn collect(&mut self, from: &Device) {
        let envelopes = from.outbox(10_000).unwrap();
        from.sent_off(&envelopes.iter().map(|e| e.id).collect::<Vec<_>>()).unwrap();
        for e in envelopes {
            self.mail.entry(e.to.clone()).or_default().push(e);
        }
    }

    fn deliver(&self, to: &Device) -> bool {
        let cursor = to.cursor().unwrap();
        let all = self.mail.get(to.identity().id()).map_or(&[][..], Vec::as_slice);
        let new: Vec<_> =
            all.iter().cloned().enumerate().map(|(i, e)| (i as i64 + 1, e)).skip(cursor as usize).collect();
        to.receive(&new).unwrap();
        !new.is_empty()
    }

    /// Bis nichts mehr unterwegs ist.
    fn sync(&mut self, devices: &[&Device]) {
        for _ in 0..50 {
            devices.iter().for_each(|d| self.collect(d));
            if !devices.iter().map(|d| self.deliver(d)).fold(false, |a, b| a | b) {
                return;
            }
        }
        panic!("Die Geräte kommen nicht zur Ruhe.");
    }
}

fn device() -> Device {
    Device::open(Identity::generate().unwrap(), Connection::open_in_memory().unwrap()).unwrap()
}

struct Class {
    office: Office,
    leader: Device,
    lead: Device,
    doc1: Device,
    doc2: Device,
    member: Device,
    stranger: Device,
    course: Uuid,
    exercise: Uuid,
    project: Uuid,
}

const ALL: Options = Options { hints: true, transfer: true, release: false, scenarios: true };

impl Class {
    fn new(options: Options) -> Class {
        let (leader, lead, stranger) = (device(), device(), device());
        let exercise = Assignment::new("Übung", Template::Short, true, options).unwrap();
        let (code, door) = leader.create_course("QM 2027", "Leitungsname", vec![exercise.clone()]).unwrap();
        for d in [&lead, &stranger] {
            let name = if std::ptr::eq(d, &lead) { "Projektleitungsname" } else { "Fremdname" };
            let joined = d.enter(&code, &code.key().unwrap(), &door.document, name).unwrap();
            assert!(matches!(joined, Joined::Course { .. }));
        }
        let project = lead.create_project(&door.course, &exercise.id, "Gruppe Blau").unwrap();
        stranger.create_project(&door.course, &exercise.id, "Gruppe Rot").unwrap();
        let mut class = Class {
            office: Office::default(),
            leader,
            lead,
            doc1: device(),
            doc2: device(),
            member: device(),
            stranger,
            course: door.course,
            exercise: exercise.id,
            project,
        };
        let (code, door) = class.lead.invite(&project).unwrap();
        let key = code.key().unwrap();
        for (d, name) in [(&class.doc1, "Erste Doku"), (&class.doc2, "Zweite Doku"), (&class.member, "Mitgliedsname")] {
            d.enter(&code, &key, &door.document, name).unwrap();
        }
        class.sync();
        for d in [&class.doc1, &class.doc2] {
            class.lead.set_role(&project, d.identity().id(), Role::Documentation).unwrap();
        }
        class.sync();
        class
    }

    fn all(&self) -> [&Device; 6] {
        [&self.leader, &self.lead, &self.doc1, &self.doc2, &self.member, &self.stranger]
    }

    fn sync(&mut self) {
        let Class { office, leader, lead, doc1, doc2, member, stranger, .. } = self;
        office.sync(&[leader, lead, doc1, doc2, member, stranger]);
    }

    /// Alle fünf Beteiligten haben denselben Stand.
    fn assert_equal(&self) -> State {
        let state = self.lead.state(&self.project).unwrap();
        let expected = serde_json::to_value(&state).unwrap();
        for d in [&self.leader, &self.doc1, &self.doc2, &self.member] {
            assert_eq!(serde_json::to_value(d.state(&self.project).unwrap()).unwrap(), expected);
            assert!(!d.is_waiting(&self.project).unwrap());
        }
        assert!(self.stranger.state(&self.project).is_err());
        state
    }

    fn no_problems(&self) {
        for d in self.all() {
            assert_eq!(d.problems().unwrap(), []);
        }
    }
}

fn rows(from: u32, to: u32) -> Vec<Row> {
    (from..=to).map(|n| Row { number: n, reading: 0, mm: Some(3000 + i64::from(n)), note: String::new() }).collect()
}

fn results() -> BTreeMap<String, i64> {
    BTreeMap::from([("mean".to_string(), 300_500)])
}

/// Spielt die Kurzübung bis zum Urteil über die Bestätigungswürfe.
fn up_to_judgement(c: &mut Class) -> String {
    let p = c.project;
    c.doc1.submit_packet(&p, "baseline", rows(1, 5)).unwrap();
    c.sync();
    let id = c.lead.pending(&p).unwrap()[0].packet.id;
    c.lead.accept_packet(&p, &id).unwrap();
    c.lead.run_analysis(&p, "baseline", "0.1.0", results()).unwrap();
    c.lead.close_stage(&p, Stage::Measure).unwrap();
    c.lead.submit_packet(&p, "trials", rows(1, 12)).unwrap();
    c.lead.save_form(&p, "hand_effects", json!({"a": 40, "b": 60})).unwrap();
    c.lead.run_analysis(&p, "model", "0.1.0", results()).unwrap();
    c.lead.close_stage(&p, Stage::Analyze).unwrap();
    c.lead.save_form(&p, "setting", json!({"a": 250})).unwrap();
    c.lead.run_analysis(&p, "forecast", "0.1.0", results()).unwrap();
    c.lead.submit_packet(&p, "confirmation", rows(1, 5)).unwrap();
    c.lead.run_analysis(&p, "confirmation", "0.1.0", results()).unwrap();
    c.sync();
    c.assert_equal().judgement("confirmation").unwrap().id.clone()
}

#[test]
fn a_group_works_through_the_exercise() {
    let mut c = Class::new(ALL);
    let p = c.project;
    let state = c.assert_equal();
    assert_eq!(state.people.len(), 4);
    assert_eq!(state.people.iter().filter(|q| q.role == Role::Documentation).count(), 2);

    // Zwei Pakete, davon eins mit einer Nummer, die es schon gibt
    let first = c.doc1.submit_packet(&p, "baseline", rows(1, 3)).unwrap();
    let second = c.doc2.submit_packet(&p, "baseline", rows(3, 5)).unwrap();
    c.sync();
    assert_eq!(c.lead.pending(&p).unwrap().len(), 2);
    assert_eq!(c.leader.pending(&p).unwrap().len(), 2, "die Kursleitung sieht Pakete vor der Übernahme");
    assert_eq!(c.member.pending(&p).unwrap(), []);
    c.lead.accept_packet(&p, &first).unwrap();
    assert!(c.lead.accept_packet(&p, &second).unwrap_err().to_string().contains("gibt es schon: 3"));
    assert!(c.lead.pending(&p).unwrap()[0].problem.is_some());
    c.lead.return_packet(&p, &second, "Wurf 3 ist doppelt").unwrap();
    c.sync();
    assert_eq!(
        c.doc2.own_packets(&p).unwrap()[0].fate,
        Some(PacketFate::Returned { note: "Wurf 3 ist doppelt".into() })
    );
    assert_eq!(c.lead.pending(&p).unwrap(), []);
    c.doc2.submit_packet(&p, "baseline", rows(4, 5)).unwrap();
    c.sync();
    let id = c.lead.pending(&p).unwrap()[0].packet.id;
    c.lead.accept_packet(&p, &id).unwrap();

    // Ohne Auswertung kein Abschluss
    assert!(c.lead.close_stage(&p, Stage::Measure).unwrap_err().to_string().contains("Auswertung fehlt"));
    c.lead.run_analysis(&p, "baseline", "0.1.0", results()).unwrap();
    // Eine Korrektur macht die Auswertung ungültig
    c.lead.correct_row(&p, "baseline", (3, 0), Correction::Value(2990), "Zahlendreher").unwrap();
    assert!(c.lead.close_stage(&p, Stage::Measure).is_err());
    c.lead.run_analysis(&p, "baseline", "0.1.0", results()).unwrap();
    c.lead.close_stage(&p, Stage::Measure).unwrap();
    assert!(c.lead.correct_row(&p, "baseline", (3, 0), Correction::Value(1), "zu spät").is_err());
    c.sync();
    let state = c.assert_equal();
    assert_eq!(state.status(Stage::Measure), StageStatus::Closed);
    assert_eq!(state.status(Stage::Analyze), StageStatus::Open);
    assert_eq!(state.status(Stage::Improve), StageStatus::Locked);
    c.no_problems();
}

#[test]
fn judgements_stay_hidden_until_all_have_judged() {
    let mut c = Class::new(ALL);
    let p = c.project;
    let j = up_to_judgement(&mut c);
    c.doc1.judge(&p, &j, "GEHEIMWAHL", "GEHEIMGRUND").unwrap();
    assert!(c.doc1.judge(&p, &j, "anders", "").is_err(), "nur einmal");
    c.lead.judge(&p, &j, "passt", "liegt im Bereich").unwrap();
    c.sync();
    assert!(c.lead.reveal(&p, &j, vec![]).is_err(), "zwei fehlen noch");
    for d in [&c.leader, &c.lead, &c.doc2, &c.member] {
        assert!(!dump(d).contains("GEHEIM"), "das Urteil liegt vor dem Aufdecken auf einem fremden Gerät");
    }
    assert!(dump(&c.doc1).contains("GEHEIMWAHL"));

    c.doc2.judge(&p, &j, "passt nicht", "").unwrap();
    c.sync();
    let skip = Skip { person: c.member.identity().id().clone(), reason: "Laptop defekt".into() };
    c.lead.reveal(&p, &j, vec![skip]).unwrap();
    assert!(c.lead.close_stage(&p, Stage::Improve).is_ok());
    c.sync();
    let state = c.assert_equal();
    let judged = state.judgement("confirmation").unwrap();
    assert_eq!(judged.disclosed.len(), 3);
    assert_eq!(judged.disclosed[c.doc1.identity().id()].choice, "GEHEIMWAHL");
    assert_eq!(judged.skipped[0].reason, "Laptop defekt");
    assert!(c.member.judge(&p, &j, "zu spät", "").is_err());
    c.no_problems();
}

/// Alles, was ein Gerät gespeichert hat, als Text.
fn dump(d: &Device) -> String {
    d.dump_for_tests().unwrap()
}

#[test]
fn values_are_private_until_the_lead_accepts_them() {
    let mut c = Class::new(ALL);
    let p = c.project;
    let row = Row { number: 1, reading: 0, mm: Some(4321), note: "NOTIZTEXT".into() };
    let id = c.doc1.submit_packet(&p, "baseline", vec![row]).unwrap();
    c.office.collect(&c.doc1);
    let on_the_way = serde_json::to_string(&c.office.mail.values().collect::<Vec<_>>()).unwrap();
    assert!(!on_the_way.contains("NOTIZTEXT") && !on_the_way.contains("Doku"));
    c.sync();
    assert!(dump(&c.lead).contains("NOTIZTEXT") && dump(&c.leader).contains("NOTIZTEXT"));
    assert!(!dump(&c.member).contains("NOTIZTEXT") && !dump(&c.doc2).contains("NOTIZTEXT"));
    c.lead.accept_packet(&p, &id).unwrap();
    c.sync();
    assert_eq!(c.member.state(&p).unwrap().rows["baseline"][&(1, 0)].mm, Some(4321));
    assert!(!dump(&c.stranger).contains("NOTIZTEXT"));
}

#[test]
fn the_order_of_arrival_does_not_matter() {
    let mut c = Class::new(ALL);
    let p = c.project;
    let person = c.member.identity().clone();
    c.leader.send_hint(&p, None, "Blick auf die Einheiten").unwrap();
    c.sync();
    let j = up_to_judgement(&mut c);
    c.leader.send_hint(&p, Some("trials"), "Reihenfolge einhalten").unwrap();
    c.sync();
    c.lead.reopen_stage(&p, Stage::Measure, "Messfehler gefunden").unwrap();
    c.sync();
    let state = c.assert_equal();
    assert_eq!(state.status(Stage::Measure), StageStatus::Open);
    assert_eq!(state.status(Stage::Analyze), StageStatus::Recheck);
    assert_eq!(state.status(Stage::Improve), StageStatus::Recheck);
    assert!(state.judgement("confirmation").is_some_and(|x| x.id == j));
    let expected = serde_json::to_value(&state).unwrap();

    // Dieselben Umschläge noch einmal an ein leeres Gerät mit demselben Schlüssel: gemischt und doppelt
    let mail = &c.office.mail[person.id()];
    let mut rng = sta_stats::Rng::new("Reihenfolge");
    for _ in 0..6 {
        let fresh = Device::open(person.clone(), Connection::open_in_memory().unwrap()).unwrap();
        fresh.copy_joining_for_tests(&c.member, &p).unwrap();
        let mut order: Vec<Envelope> = mail.iter().chain(mail.iter()).cloned().collect();
        rng.shuffle(&mut order);
        fresh.receive(&order.into_iter().enumerate().map(|(i, e)| (i as i64 + 1, e)).collect::<Vec<_>>()).unwrap();
        assert_eq!(serde_json::to_value(fresh.state(&p).unwrap()).unwrap(), expected);
        assert!(!fresh.is_waiting(&p).unwrap());
    }
}

#[test]
fn a_missing_envelope_is_asked_for() {
    let mut c = Class::new(ALL);
    let p = c.project;
    c.lead.submit_packet(&p, "baseline", rows(1, 3)).unwrap();
    c.office.collect(&c.lead);
    c.office.mail.get_mut(c.member.identity().id()).unwrap().pop().unwrap();
    c.lead.submit_packet(&p, "baseline", rows(4, 5)).unwrap();
    c.sync();
    c.assert_equal();
}

#[test]
fn the_lead_can_be_handed_over_while_the_old_one_is_offline() {
    let mut c = Class::new(ALL);
    let p = c.project;
    let accepted = c.doc1.submit_packet(&p, "baseline", rows(1, 2)).unwrap();
    c.sync();
    c.lead.accept_packet(&p, &accepted).unwrap();
    c.sync();
    // Ein Paket liegt bei der alten Leitung. Sie übernimmt es noch und schreibt selbst Werte, aber ihr Netz ist weg.
    let waiting = c.doc1.submit_packet(&p, "baseline", rows(3, 4)).unwrap();
    c.sync();
    c.lead.accept_packet(&p, &waiting).unwrap();
    c.lead.submit_packet(&p, "baseline", rows(5, 5)).unwrap();

    let new = c.doc2.identity().id().clone();
    c.leader.transfer_lead(&p, &new, "Laptop ausgefallen").unwrap();
    let Class { office, leader, lead, doc1, doc2, member, .. } = &mut c;
    office.sync(&[leader, doc1, doc2, member]);
    assert_eq!(doc2.state(&p).unwrap().lead(), &new);
    // Das Paket ist von selbst bei der neuen Leitung gelandet
    assert_eq!(doc2.pending(&p).unwrap().iter().map(|x| x.packet.id).collect::<Vec<_>>(), [waiting]);
    doc2.accept_packet(&p, &waiting).unwrap();
    office.sync(&[leader, doc1, doc2, member]);
    assert!(lead.set_role(&p, doc1.identity().id(), Role::Member).is_ok(), "weiß noch von nichts");

    // Die alte Leitung kommt zurück: Ihre späten Einträge gelten nicht, ihre Werte kommen als Paket an
    c.sync();
    let state = c.assert_equal();
    assert_eq!(state.person(c.lead.identity().id()).unwrap().role, Role::Documentation);
    assert_eq!(state.rows["baseline"].len(), 4);
    assert_eq!(c.lead.discarded(&p).unwrap().len(), 3);
    assert!(c.lead.close_stage(&p, Stage::Measure).is_err());
    let pending = c.doc2.pending(&p).unwrap();
    assert_eq!((pending.len(), pending[0].packet.rows[0].number), (1, 5));
    c.doc2.accept_packet(&p, &pending[0].packet.id).unwrap();
    c.doc2.run_analysis(&p, "baseline", "0.1.0", results()).unwrap();
    c.doc2.close_stage(&p, Stage::Measure).unwrap();
    c.leader.transfer_lead(&p, c.lead.identity().id(), "wieder da").unwrap();
    // Beides ohne Abgleich dazwischen: Der Abschluss fällt weg, weil die Kursleitung ihn noch nicht kannte
    c.sync();
    let state = c.assert_equal();
    assert_eq!(state.lead(), c.lead.identity().id());
    assert_eq!(state.status(Stage::Measure), StageStatus::Open);
    assert_eq!(state.remarks.len(), 2);
}

#[test]
fn a_handover_during_a_round_keeps_the_judgements() {
    let mut c = Class::new(ALL);
    let p = c.project;
    let j = up_to_judgement(&mut c);
    c.doc1.judge(&p, &j, "passt", "").unwrap();
    c.member.judge(&p, &j, "passt nicht", "").unwrap();
    // Die alte Leitung hat beide Prüfsummen, konnte sie aber nicht mehr verteilen
    c.office.collect(&c.doc1);
    c.office.collect(&c.member);
    c.office.deliver(&c.lead);
    c.leader.transfer_lead(&p, c.doc2.identity().id(), "Wechsel").unwrap();
    c.sync();
    let state = c.assert_equal();
    assert_eq!(state.judgement("confirmation").unwrap().commits.len(), 2);
    c.doc2.judge(&p, &j, "passt", "").unwrap();
    c.lead.judge(&p, &j, "passt", "").unwrap();
    c.sync();
    c.doc2.reveal(&p, &j, vec![]).unwrap();
    c.sync();
    assert_eq!(c.assert_equal().judgement("confirmation").unwrap().disclosed.len(), 4);
}

#[test]
fn each_role_can_do_only_its_part() {
    let mut c = Class::new(ALL);
    let p = c.project;
    let lead = c.lead.identity().id().clone();
    let member = c.member.identity().id().clone();
    assert!(c.member.submit_packet(&p, "baseline", rows(1, 1)).is_err());
    for d in [&c.leader, &c.doc1, &c.member] {
        assert!(d.close_stage(&p, Stage::Measure).is_err());
        assert!(d.save_form(&p, "setting", json!({})).is_err());
        assert!(d.invite(&p).is_err());
    }
    assert!(c.lead.release_stage(&p, Stage::Analyze).is_err());
    assert!(c.lead.transfer_lead(&p, &member, "selbst").is_err());
    assert!(c.lead.set_role(&p, &member, Role::Lead).is_err());
    assert!(c.lead.set_role(&p, &member, Role::Documentation).is_err(), "höchstens zwei Dokumentationen");
    assert!(c.lead.remove_member(&p, &lead).is_err());
    assert!(c.leader.transfer_lead(&p, c.stranger.identity().id(), "fremd").is_err());
    assert!(c.lead.save_form(&p, "setting", json!({"a": 0.5})).is_err());
    assert!(c
        .doc1
        .submit_packet(&p, "baseline", vec![Row { number: 1, reading: 0, mm: Some(0), note: String::new() }])
        .is_err());
    let twice = [rows(1, 1), rows(1, 1)].concat();
    assert!(c.doc1.submit_packet(&p, "baseline", twice).is_err());
    assert!(c.doc1.submit_packet(&p, "trials", rows(1, 1)).is_err(), "die Stufe ist noch nicht offen");

    c.lead.remove_member(&p, &member).unwrap();
    c.sync();
    let state = c.member.state(&p).unwrap();
    assert!(state.person(&member).is_none(), "erfährt, dass es vorbei ist");
    c.lead.submit_packet(&p, "baseline", rows(1, 1)).unwrap();
    c.sync();
    assert!(c.member.state(&p).unwrap().rows.is_empty(), "bekommt danach nichts mehr");
    assert!(!c.leader.state(&p).unwrap().rows.is_empty());
}

#[test]
fn options_are_binding() {
    let mut c = Class::new(Options { release: true, ..Options::default() });
    let p = c.project;
    assert!(c.leader.send_hint(&p, None, "Hallo").is_err());
    assert!(c.leader.assign_scenario(&p, Scenario::FadingRubber).is_err());
    assert!(c.leader.transfer_lead(&p, c.doc1.identity().id(), "Wechsel").is_err());
    c.lead.submit_packet(&p, "baseline", rows(1, 5)).unwrap();
    c.lead.run_analysis(&p, "baseline", "0.1.0", results()).unwrap();
    c.lead.close_stage(&p, Stage::Measure).unwrap();
    assert!(c.lead.submit_packet(&p, "trials", rows(1, 1)).is_err(), "wartet auf die Freigabe");
    c.sync();
    c.leader.release_stage(&p, Stage::Analyze).unwrap();
    c.sync();
    c.lead.submit_packet(&p, "trials", rows(1, 1)).unwrap();
    c.sync();
    c.assert_equal();
    c.no_problems();
    assert!(Assignment::new("Echt", Template::Full, false, ALL).is_err(), "Szenarien nur simuliert");
}

#[test]
fn a_group_goes_on_to_the_next_assignment() {
    let mut c = Class::new(ALL);
    let trial = Assignment::new("Katapult-Versuch", Template::Full, false, Options::default()).unwrap();
    assert!(c.lead.add_assignment(&c.course, trial.clone()).is_err());
    c.leader.add_assignment(&c.course, trial.clone()).unwrap();
    c.sync();
    assert!(c.doc1.continue_group(&c.project, &trial.id).is_err(), "das macht, wer die Gruppe gegründet hat");
    let next = c.lead.continue_group(&c.project, &trial.id).unwrap();
    assert!(c.lead.continue_group(&c.project, &trial.id).is_err());
    assert!(c.lead.continue_group(&c.project, &c.exercise).is_err());
    c.sync();
    for d in [&c.leader, &c.doc1, &c.doc2, &c.member] {
        assert_eq!(d.state(&next).unwrap().people.len(), 4);
        assert_eq!(d.state(&next).unwrap().assignment.title, "Katapult-Versuch");
    }
    assert!(c.stranger.state(&next).is_err());
    c.no_problems();
}

#[test]
fn packets_travel_by_file_when_there_is_no_net() {
    let mut c = Class::new(ALL);
    let p = c.project;
    let id = c.doc1.submit_packet(&p, "baseline", rows(1, 5)).unwrap();
    let file = c.doc1.export_file().unwrap();
    assert!(c.member.import_file(&file).is_err(), "nichts für dieses Gerät");
    assert_eq!(c.lead.import_file(&file).unwrap(), 1);
    c.lead.accept_packet(&p, &id).unwrap();
    // Später kommt dasselbe noch einmal über den Server
    c.sync();
    assert_eq!(c.lead.pending(&p).unwrap(), []);
    assert_eq!(c.assert_equal().rows["baseline"].len(), 5);
    assert!(c.lead.import_file("{}").is_err());
    c.no_problems();
}

#[test]
fn strangers_get_nowhere() {
    let mut c = Class::new(ALL);
    let p = c.project;
    let (code, door) = c.lead.invite(&p).unwrap();
    let wrong = Code::generate().unwrap();
    assert!(c.stranger.enter(&wrong, &wrong.key().unwrap(), &door.document, "Fremd").is_err());

    // Jemand kennt die Einladung nicht, aber Kennungen: Die Leitung nimmt den Beitritt nicht an
    let outsider = device();
    outsider.enter(&code, &code.key().unwrap(), &door.document, "Fremdname").unwrap();
    let forged = outsider.outbox(10).unwrap();
    let mut broken = forged[0].clone();
    broken.sealed.replace_range(100..101, if &broken.sealed[100..101] == "A" { "B" } else { "A" });
    c.lead.receive(&[(c.lead.cursor().unwrap(), broken)]).unwrap();
    assert_eq!(c.lead.state(&p).unwrap().people.len(), 4);
    assert_eq!(c.lead.problems().unwrap().len(), 1);

    // Das fremde Projekt kennt nur die Kursleitung
    let foreign = c.stranger.projects().unwrap()[0];
    assert!(c.leader.state(&foreign).is_ok());
    assert!(c.lead.state(&foreign).is_err());
    assert!(c.leader.create_project(&c.course, &c.exercise, "Leitung").is_err());
    c.sync();
    c.assert_equal();
}

#[test]
fn a_local_project_needs_nobody_else() {
    let me = device();
    let exercise = Assignment::new("Übung", Template::Short, true, Options::default()).unwrap();
    let p = me.create_local_project(&exercise, "Zu Hause").unwrap();
    me.submit_packet(&p, "baseline", rows(1, 5)).unwrap();
    me.run_analysis(&p, "baseline", "0.1.0", results()).unwrap();
    me.close_stage(&p, Stage::Measure).unwrap();
    me.submit_packet(&p, "trials", rows(1, 12)).unwrap();
    me.save_form(&p, "hand_effects", json!({})).unwrap();
    me.run_analysis(&p, "model", "0.1.0", results()).unwrap();
    me.close_stage(&p, Stage::Analyze).unwrap();
    me.save_form(&p, "setting", Value::Object(Default::default())).unwrap();
    me.run_analysis(&p, "forecast", "0.1.0", results()).unwrap();
    me.submit_packet(&p, "confirmation", rows(1, 5)).unwrap();
    me.run_analysis(&p, "confirmation", "0.1.0", results()).unwrap();
    let j = me.state(&p).unwrap().judgement("confirmation").unwrap().id.clone();
    me.judge(&p, &j, "passt", "").unwrap();
    me.reveal(&p, &j, vec![]).unwrap();
    me.close_stage(&p, Stage::Improve).unwrap();
    assert_eq!(me.state(&p).unwrap().judgement("confirmation").unwrap().disclosed.len(), 1);
    assert!(me.outbox(10).unwrap().is_empty(), "nichts verlässt das Gerät");
    assert!(me.invite(&p).is_err());
}
