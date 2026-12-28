//! Die Kurzübung von Anfang bis Ende: allein und mit vier Rollen und Kursleitung.

use rusqlite::Connection;
use serde_json::{json, Value};
use sta_core::*;
use sta_lab::*;
use uuid::Uuid;

fn device(name: &str) -> Device {
    let d = Device::open(Identity::generate().unwrap(), Connection::open_in_memory().unwrap()).unwrap();
    d.set_my_name(name).unwrap();
    d
}

/// Reicht Umschläge herum, bis nichts mehr kommt.
fn settle(devices: &[&Device]) {
    for _ in 0..50 {
        let mut mail = Vec::new();
        for d in devices {
            let out = d.outbox(1000).unwrap();
            d.sent_off(&out.iter().map(|e| e.id).collect::<Vec<_>>()).unwrap();
            mail.extend(out);
        }
        if mail.is_empty() {
            return;
        }
        for d in devices {
            let mine: Vec<_> = mail.iter().filter(|e| &e.to == d.identity().id()).cloned().map(|e| (1, e)).collect();
            d.receive(&mine).unwrap();
        }
    }
    panic!("Die Geräte kommen nicht zur Ruhe.");
}

fn throw_all(d: &Device, project: &Uuid, step: &str) {
    while sta_lab::step(d, project, step, false).unwrap().capture.unwrap().next.is_some() {
        throw_next(d, project, step, false).unwrap();
    }
    submit(d, project, step).unwrap();
}

fn throws_of(numbers: &[u32]) -> Vec<(u32, u32)> {
    numbers.iter().map(|n| (*n, 0)).collect()
}

/// Rechnet die Effekte aus den gezeigten Würfen, wie es die Gruppe von Hand tut.
fn by_hand(view: &StepView) -> Value {
    let mean = |a: bool, b: bool| {
        let cell = view.by_combination.iter().find(|c| c.high == [a, b]).unwrap();
        assert_eq!(cell.values.len(), 3);
        assert_eq!(cell.mean, 0.0, "der Mittelwert bleibt der Gruppe überlassen");
        cell.values.iter().sum::<f64>() / 3.0
    };
    let (ll, hl, lh, hh) = (mean(false, false), mean(true, false), mean(false, true), mean(true, true));
    let int = |v: f64| (v * 10.0).round() as i64 * 100;
    json!({"a": int((hl + hh - ll - lh) / 2.0), "b": int((lh + hh - ll - hl) / 2.0), "ab": int((hh - lh - hl + ll) / 2.0)})
}

/// Löst nach dem Winkel auf. Liegt das Ziel mit Turm 3 knapp außerhalb, hilft Turm 4.
fn setting(d: &Device, project: &Uuid) -> Value {
    let state = d.state(project).unwrap();
    let at = |tower: f64| solve(&state, &[167.0, tower], 0).unwrap().choices.first().map(|c| (c.0, tower));
    let (angle, tower) = at(3.0).or_else(|| at(4.0)).expect("eine Turmposition trifft das Ziel");
    json!({"a": (angle * 1000.0) as i64, "b": (tower * 1000.0) as i64})
}

#[test]
fn alone_from_start_to_finish() {
    let d = device("Ada");
    let p = d.create_local_project(&solo(Template::Short, true).unwrap(), "Zu Hause").unwrap();
    assert_eq!(project(&d, &p).unwrap().viewer, Viewer::Lead);
    assert_eq!(project(&d, &p).unwrap().next, Some("baseline"));

    // Vor der Zeit geht nichts.
    assert!(throw_next(&d, &p, "trials", false).is_err());
    assert!(run(&d, &p, "baseline").is_err());
    throw_next(&d, &p, "baseline", false).unwrap();
    submit(&d, &p, "baseline").unwrap();
    assert!(run(&d, &p, "baseline").unwrap_err().to_string().contains("4 Werte"));
    assert!(close(&d, &p, Stage::Measure).is_err());
    throw_all(&d, &p, "baseline");
    run(&d, &p, "baseline").unwrap();
    let view = step(&d, &p, "baseline", false).unwrap();
    let analysis = view.analysis.unwrap();
    assert_eq!((analysis.status, analysis.differs), (AnalysisStatus::Current, false));
    let Some(Evaluation::Series { series, .. }) = analysis.result else { panic!("keine Auswertung") };
    assert!((series.summary.mean - 352.7).abs() < 12.0, "{series:?}");
    assert_eq!(project(&d, &p).unwrap().next, Some("baseline"), "erst abschließen, dann weiter");
    close(&d, &p, Stage::Measure).unwrap();
    assert_eq!(project(&d, &p).unwrap().next, Some("trials"));

    throw_all(&d, &p, "trials");
    assert!(run(&d, &p, "model").is_err(), "erst kommen die Effekte von Hand");
    let hand = by_hand(&step(&d, &p, "hand_effects", false).unwrap());
    save_form(&d, &p, "hand_effects", hand).unwrap();
    run(&d, &p, "model").unwrap();
    let Some(Evaluation::Model { effects, .. }) = step(&d, &p, "model", false).unwrap().analysis.unwrap().result else {
        panic!("kein Modell")
    };
    assert!(effects.iter().all(|e| e.check == Some(Check::Right)), "{effects:?}");
    assert!(effects[0].clear && effects[1].clear);
    close(&d, &p, Stage::Analyze).unwrap();

    save_form(&d, &p, "setting", setting(&d, &p)).unwrap();
    run(&d, &p, "forecast").unwrap();
    throw_all(&d, &p, "confirmation");
    let other = json!({"a": 167_000, "b": 3_000});
    assert!(save_form(&d, &p, "setting", other).is_err(), "nach den Würfen steht die Einstellung fest");
    run(&d, &p, "confirmation").unwrap();
    let j = step(&d, &p, "confirmation", false).unwrap().judgement.unwrap();
    assert!(j.asked && j.verdict.is_none() && j.opinions.is_empty());
    d.judge(&p, &j.id, "confirmed", "Passt").unwrap();
    d.reveal(&p, &j.id, vec![]).unwrap();
    let j = step(&d, &p, "confirmation", false).unwrap().judgement.unwrap();
    let verdict = j.verdict.unwrap();
    let truth = verdict.truth.unwrap().effects;
    assert_eq!(truth.len(), 3);
    // Der Abzugswinkel wirkt am Übungskatapult mit rund 83 cm, gefunden wird er bis auf die Streuung genau so.
    assert!((truth[0].1 - 82.6).abs() < 1.0 && (truth[0].2 - truth[0].1).abs() < 15.0, "{truth:?}");
    close(&d, &p, Stage::Improve).unwrap();
    let view = project(&d, &p).unwrap();
    assert!(view.finished && view.next.is_none());
}

#[test]
fn mistakes_by_hand_are_named() {
    let d = device("Ada");
    let p = d.create_local_project(&solo(Template::Short, true).unwrap(), "Zu Hause").unwrap();
    throw_all(&d, &p, "baseline");
    run(&d, &p, "baseline").unwrap();
    close(&d, &p, Stage::Measure).unwrap();
    throw_all(&d, &p, "trials");
    let hand = by_hand(&step(&d, &p, "hand_effects", false).unwrap());
    let a = hand["a"].as_i64().unwrap();
    let wrong = json!({"a": -a, "b": hand["b"].as_i64().unwrap() / 2, "ab": 500_000});
    assert!(save_form(&d, &p, "hand_effects", json!({"a": a})).is_err());
    save_form(&d, &p, "hand_effects", wrong).unwrap();
    run(&d, &p, "model").unwrap();
    let Some(Evaluation::Model { effects, .. }) = step(&d, &p, "model", false).unwrap().analysis.unwrap().result else {
        panic!("kein Modell")
    };
    assert_eq!(effects.iter().map(|e| e.check.unwrap()).collect::<Vec<_>>(), [Check::Sign, Check::Half, Check::Off]);
}

struct Class {
    leader: Device,
    group: Vec<Device>,
    project: Uuid,
}

fn class(options: Options) -> Class {
    let leader = device("Kim");
    let exercise = Assignment::new("Übung", Template::Short, true, options).unwrap();
    let (code, door) = leader.create_course("Kurs", "Kim", vec![exercise.clone()]).unwrap();
    let group: Vec<Device> = ["Ada", "Ben", "Cem", "Dana"].map(device).into();
    group[0].enter(&code, &code.key().unwrap(), &door.document, "Ada").unwrap();
    let project = group[0].create_project(&door.course, &exercise.id, "Blau").unwrap();
    let (invite, door) = group[0].invite(&project).unwrap();
    for (d, name) in group.iter().zip(["Ada", "Ben", "Cem", "Dana"]).skip(1) {
        d.enter(&invite, &invite.key().unwrap(), &door.document, name).unwrap();
        assert!(projects(d).unwrap()[0].arriving);
    }
    let c = Class { leader, group, project };
    c.settle();
    for i in [1, 2] {
        c.group[0].set_role(&project, c.group[i].identity().id(), Role::Documentation).unwrap();
    }
    c.settle();
    c
}

impl Class {
    fn settle(&self) {
        settle(&self.group.iter().chain([&self.leader]).collect::<Vec<_>>());
    }

    fn view(&self, i: usize, id: &str) -> StepView {
        step(&self.group[i], &self.project, id, false).unwrap()
    }

    /// Beide Dokumentationen werfen ihren Teil, die Projektleitung übernimmt alles.
    fn collect(&self, id: &str) {
        for i in [1, 2] {
            throw_all(&self.group[i], &self.project, id);
        }
        self.settle();
        for packet in self.view(0, id).inbox {
            assert_eq!(packet.problem, None);
            self.group[0].accept_packet(&self.project, &packet.id).unwrap();
        }
        self.settle();
    }
}

#[test]
fn a_group_shares_the_work() {
    let c = class(Options { release: true, scenarios: true, ..Options::default() });
    let (p, lead) = (&c.project, &c.group[0]);
    c.leader.assign_scenario(p, Scenario::BiasedPerson).unwrap();
    c.settle();
    assert_eq!(project(&c.leader, p).unwrap().scenario, Some(Scenario::BiasedPerson));
    assert_eq!(project(lead, p).unwrap().scenario, None, "die Gruppe erfährt das Szenario nicht");

    // Abwechselnd verteilt; Projektleitung und Mitglied werfen nicht, die Projektleitung kann aber einspringen.
    assert_eq!(c.view(1, "baseline").capture.unwrap().open, throws_of(&[1, 3, 5]));
    assert_eq!(c.view(2, "baseline").capture.unwrap().open, throws_of(&[2, 4]));
    assert!(c.view(0, "baseline").capture.unwrap().open.is_empty());
    assert_eq!(step(lead, p, "baseline", true).unwrap().capture.unwrap().open, throws_of(&[1, 2, 3, 4, 5]));
    assert!(throw_next(&c.group[3], p, "baseline", true).is_err());

    // Ein Paket geht zurück, die Nummern werden wieder frei.
    throw_all(&c.group[1], p, "baseline");
    c.settle();
    let packet = c.view(0, "baseline").inbox.remove(0);
    assert!(c.view(3, "baseline").inbox.is_empty(), "das Mitglied sieht keine offenen Pakete");
    assert_eq!(c.view(1, "baseline").capture.unwrap().waiting, [1, 3, 5]);
    lead.return_packet(p, &packet.id, "Bitte noch einmal messen").unwrap();
    c.settle();
    let back = c.view(1, "baseline");
    assert_eq!((back.returned.len(), back.capture.unwrap().open), (1, throws_of(&[1, 3, 5])));
    c.collect("baseline");
    assert!(c.view(1, "baseline").returned.is_empty());

    assert!(run(&c.group[1], p, "baseline").is_err());
    run(lead, p, "baseline").unwrap();
    close(lead, p, Stage::Measure).unwrap();
    c.settle();
    for i in 0..4 {
        let a = c.view(i, "baseline").analysis.unwrap();
        assert!(a.result.is_some() && !a.differs);
    }
    // Die nächste Stufe wartet auf die Kursleitung.
    assert!(c.view(1, "trials").blocked.unwrap().contains("freigegeben"));
    c.leader.release_stage(p, Stage::Analyze).unwrap();
    c.leader.release_stage(p, Stage::Improve).unwrap();
    c.settle();
    c.collect("trials");
    save_form(lead, p, "hand_effects", by_hand(&c.view(0, "hand_effects"))).unwrap();
    run(lead, p, "model").unwrap();
    close(lead, p, Stage::Analyze).unwrap();
    save_form(lead, p, "setting", setting(lead, p)).unwrap();
    run(lead, p, "forecast").unwrap();
    c.settle();
    c.collect("confirmation");
    run(lead, p, "confirmation").unwrap();
    c.settle();
    let id = c.view(0, "confirmation").judgement.unwrap().id;
    for d in c.group.iter().take(3) {
        d.judge(p, &id, "refuted", "").unwrap();
    }
    c.settle();
    let j = c.view(0, "confirmation").judgement.unwrap();
    assert_eq!((j.count, j.of, j.waiting[0].name.as_str(), j.verdict.is_none()), (3, 4, "Dana", true));
    let dana = Skip { person: j.waiting[0].id.clone(), reason: "nicht da".into() };
    lead.reveal(p, &id, vec![dana]).unwrap();
    c.settle();
    for d in c.group.iter().chain([&c.leader]) {
        let j = step(d, p, "confirmation", false).unwrap().judgement.unwrap();
        assert_eq!(j.opinions.len(), 4);
        assert!(j.verdict.unwrap().truth.unwrap().scenario.contains("zweite messende Person"));
    }
}

#[test]
fn a_correction_outdates_the_evaluation() {
    let c = class(Options::default());
    let (p, lead) = (&c.project, &c.group[0]);
    c.collect("baseline");
    run(lead, p, "baseline").unwrap();
    lead.correct_row(p, "baseline", (2, 0), Correction::Value(3333), "Zahlendreher").unwrap();
    c.settle();
    let a = c.view(3, "baseline").analysis.unwrap();
    assert!(a.status == AnalysisStatus::Outdated && a.result.is_none());
    lead.correct_row(p, "baseline", (2, 0), Correction::Strike, "Ball rutschte").unwrap();
    c.settle();
    assert_eq!(c.view(2, "baseline").capture.unwrap().open, throws_of(&[2]), "ein gestrichener Wurf wird wiederholt");
    assert!(missing(&lead.state(p).unwrap(), Stage::Measure).iter().any(|m| m.contains("4 von 5")));
}

/// Mit der Zielweite muss jede Gruppe eine Lösung finden, egal wie der Zufall fällt, und das Modell muss meistens stimmen.
#[test]
fn every_group_can_reach_the_target() {
    let (mut reachable, mut fits) = (0, 0);
    for _ in 0..40 {
        let d = device("Ada");
        let p = d.create_local_project(&solo(Template::Short, true).unwrap(), "Zufall").unwrap();
        throw_all(&d, &p, "baseline");
        run(&d, &p, "baseline").unwrap();
        close(&d, &p, Stage::Measure).unwrap();
        throw_all(&d, &p, "trials");
        save_form(&d, &p, "hand_effects", by_hand(&step(&d, &p, "hand_effects", false).unwrap())).unwrap();
        run(&d, &p, "model").unwrap();
        close(&d, &p, Stage::Analyze).unwrap();
        let state = d.state(&p).unwrap();
        let solvable = |tower: f64| !solve(&state, &[167.0, tower], 0).unwrap().choices.is_empty();
        reachable += (solvable(3.0) || solvable(4.0)) as u32;
        save_form(&d, &p, "setting", setting(&d, &p)).unwrap();
        run(&d, &p, "forecast").unwrap();
        throw_all(&d, &p, "confirmation");
        run(&d, &p, "confirmation").unwrap();
        let Some(Evaluation::Confirmation { series, mean_range, .. }) =
            step(&d, &p, "confirmation", false).unwrap().analysis.unwrap().result
        else {
            panic!("keine Auswertung")
        };
        fits += (mean_range.0..=mean_range.1).contains(&series.summary.mean) as u32;
    }
    assert_eq!(reachable, 40);
    assert!(fits >= 33, "nur {fits} von 40 bestätigt, erwartet sind etwa 38");
}
