//! Der ganze Ablauf mit fünf Stufen: am simulierten und am echten Katapult. Alle Zahlen sind erfunden.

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

struct Lone {
    d: Device,
    p: Uuid,
}

impl Lone {
    fn new(simulated: bool) -> Lone {
        let d = device("Ada");
        let p = d.create_local_project(&solo(Template::Full, simulated).unwrap(), "Allein").unwrap();
        Lone { d, p }
    }

    fn view(&self, id: &str) -> StepView {
        step(&self.d, &self.p, id, false).unwrap()
    }

    fn form(&self, id: &str, values: Value) {
        save_form(&self.d, &self.p, id, values).unwrap_or_else(|e| panic!("{id}: {e}"));
    }

    fn form_error(&self, id: &str, values: Value) -> String {
        save_form(&self.d, &self.p, id, values).unwrap_err().to_string()
    }

    /// Alle offenen Werte: vom simulierten Katapult oder aus `measure`.
    fn collect(&self, id: &str, measure: impl Fn(&[f64], u32, u32) -> Option<f64>) {
        loop {
            let c = self.view(id).capture.unwrap();
            let Some((number, reading)) = c.open.first().copied() else { break };
            if c.simulated {
                throw_next(&self.d, &self.p, id, false).unwrap();
            } else {
                let at: Vec<f64> = c.setting.iter().map(|s| s.value).collect();
                let mm = measure(&at, number, reading).map(|cm| (cm * 10.0).round() as i64);
                enter(&self.d, &self.p, id, Draft { number, reading, mm }).unwrap();
            }
        }
        submit(&self.d, &self.p, id).unwrap();
    }

    fn run(&self, id: &str) -> Evaluation {
        run(&self.d, &self.p, id).unwrap_or_else(|e| panic!("{id}: {e}"));
        let a = self.view(id).analysis.unwrap();
        assert!(!a.differs, "{id}");
        a.result.unwrap()
    }

    /// Urteilt, deckt auf und liefert die Einordnung.
    fn judge(&self, id: &str) -> Verdict {
        let j = self.view(id).judgement.unwrap();
        assert!(j.asked && j.verdict.is_none());
        self.d.judge(&self.p, &j.id, j.question.choices[0].id, "").unwrap();
        self.d.reveal(&self.p, &j.id, vec![]).unwrap();
        let j = self.view(id).judgement.unwrap();
        assert_eq!(j.opinions[0].label, Some(j.question.choices[0].label));
        j.verdict.unwrap()
    }

    fn close(&self, stage: Stage) {
        close(&self.d, &self.p, stage).unwrap();
    }
}

fn agreed() -> Value {
    json!({"agreed": true, "tool": "Maßband", "note": ""})
}

fn charter() -> Value {
    json!({"problem": "Trifft nicht", "goal": "Trifft", "scope": "Einstellungen"})
}

fn reflection() -> Value {
    json!({"worked": "Planung", "errors": "Gummi", "change": "Früher messen", "learned": "Versuchsplan"})
}

#[test]
fn the_simulated_catapult_goes_through_all_five_stages() {
    let l = Lone::new(true);
    assert_eq!(project(&l.d, &l.p).unwrap().stages.len(), 5);
    assert!(l.form_error("measuring_rule", json!({"tool": "Maßband"})).contains("Messvorschrift"));
    l.form("measuring_rule", agreed());
    let factors = json!({"factors": [
        {"part": "pull_angle", "low": 160_000, "high": 180_000},
        {"part": "tower_position", "low": 2_000, "high": 4_000},
        {"part": "hook_position", "low": 2_000, "high": 4_000},
    ], "fixed": [{"part": "stop_position", "value": 3_000}, {"part": "cup_position", "value": 6_000}]});
    l.form("factors", factors);
    let (low, high) = (json!({"a": 160_000, "b": 2_000, "c": 2_000}), json!({"a": 180_000, "b": 4_000, "c": 4_000}));
    let throws = |at: &Value| -> Vec<i64> {
        let state = l.d.state(&l.p).unwrap();
        (1..=3).map(|n| (try_out(&state, at, "geometry", n).unwrap() * 1000.0) as i64).collect()
    };
    let geometry = json!({"short": low, "long": high, "short_cm": throws(&low), "long_cm": throws(&high)});
    l.form("geometry", geometry);
    l.form("target", json!({"cm": 900_000, "tolerance": 15_000}));
    assert!(l.view("target").notices.iter().any(|n| n.contains("ragt darüber hinaus")));
    l.form("target", json!({"cm": 350_000, "tolerance": 15_000}));
    assert_eq!(l.view("target").notices.len(), 1);
    l.form("start_setting", json!({"a": 176_000, "b": 3_000, "c": 4_000, "throws": 10}));
    l.collect("test_throws", |_, _, _| None);
    l.run("test_throws");
    assert_eq!(l.judge("test_throws").choice, "good");
    // Ab jetzt stehen die Faktoren fest.
    assert!(l
        .form_error(
            "factors",
            json!({"factors": [
                {"part": "pull_angle", "low": 150_000, "high": 180_000},
                {"part": "tower_position", "low": 2_000, "high": 4_000},
                {"part": "hook_position", "low": 2_000, "high": 4_000},
            ]})
        )
        .contains("Testwürfe"));
    l.form("charter", charter());
    l.close(Stage::Define);

    l.form("type1", json!({"reference": 400_000, "persons": ["Ada", "Ben", "Cem"]}));
    l.collect("type1", |_, _, _| None);
    let Evaluation::Type1 { persons, .. } = l.run("type1") else { panic!() };
    assert!(persons.len() == 3 && persons.iter().all(|p| p.bias.abs() < 2.5 && p.repeatability < 2.5));
    l.collect("gage_rr", |_, _, _| None);
    let Evaluation::Gage { grr, rows, .. } = l.run("gage_rr") else { panic!() };
    assert_eq!((rows.len(), rows[0].len(), grr.persons), (10, 3, 3));
    l.judge("gage_rr");
    l.collect("baseline", |_, _, _| None);
    l.run("baseline");
    l.judge("baseline");
    l.close(Stage::Measure);

    let plan = json!({"replicates": 3, "center_points": 4, "fraction": "full", "blocks": false});
    let shown = preview(&l.d.state(&l.p).unwrap(), &plan).unwrap();
    assert_eq!((shown.runs, shown.combinations, shown.center, shown.can_center), (28, 8, 4, true));
    l.form("design", plan);
    l.collect("trials", |_, _, _| None);
    let Evaluation::Model { effects, r2_predicted, residuals, cells, .. } = l.run("model") else { panic!() };
    assert!(r2_predicted.unwrap() > 0.9 && residuals.len() == 28 && cells.len() == 4);
    let kept: Vec<&str> = effects.iter().filter(|e| e.kept).map(|e| e.name.as_str()).collect();
    assert!(["Abzugswinkel", "Turmposition", "Hakenposition"].iter().all(|f| kept.contains(f)), "{kept:?}");
    assert_eq!(l.judge("model").choice, "good");
    l.close(Stage::Analyze);

    let view = l.view("setting");
    assert!(!view.suggestions.is_empty());
    for s in &view.suggestions {
        assert!(view.factors.iter().zip(&s.values).all(|(f, v)| f.is_settable(*v)), "{s:?}");
        assert!((s.cm - 350.0).abs() <= 15.0);
    }
    let best = &view.suggestions[0].values;
    let int = |v: f64| (v * 1000.0).round() as i64;
    l.form("setting", json!({"a": int(best[0]), "b": int(best[1]), "c": int(best[2]), "throws": 10}));
    l.run("forecast");
    l.collect("confirmation", |_, _, _| None);
    l.run("confirmation");
    assert!(l.judge("confirmation").truth.is_none(), "die Auflösung verriete die nächsten Urteile");
    l.close(Stage::Improve);

    l.run("control_chart");
    l.judge("control_chart");
    l.run("capability");
    let truth = l.judge("capability").truth.unwrap();
    assert_eq!(truth.effects.len(), 6);
    let Evaluation::Comparison { before, after, .. } = l.run("comparison") else { panic!() };
    assert!((after.series.summary.mean - 350.0).abs() < (before.series.summary.mean - 350.0).abs());
    l.form("reflection", reflection());
    l.close(Stage::Control);
    assert!(project(&l.d, &l.p).unwrap().finished);
}

fn real_factors() -> Value {
    json!({"factors": [
        {"name": "Winkel", "unit": "Grad", "low": 30_000, "high": 50_000, "step": 1_000},
        {"name": "Gummis", "unit": "", "low": 1_000, "high": 3_000, "step": 1_000},
        {"name": "Anschlag", "unit": "Loch", "low": 1_000, "high": 2_000, "step": 1_000},
    ]})
}

/// Ein erfundenes Katapult: Bei wenig Gummi und flachem Winkel fällt der Ball vor die Füße.
fn catapult(at: &[f64], number: u32) -> Option<f64> {
    let (w, g, a) = ((at[0] - 40.0) / 10.0, at[1] - 2.0, (at[2] - 1.5) * 2.0);
    if (w, g, a) == (-1.0, -1.0, -1.0) {
        return None;
    }
    let noise = [2.0, -3.0, 1.0, 4.0, -2.0, -1.0, 3.0, -4.0][number as usize % 8];
    Some(300.0 + 60.0 * g + 30.0 * w + 20.0 * a + 10.0 * w * g + noise)
}

#[test]
fn a_real_catapult_with_fixed_levels_and_failed_throws() {
    let l = Lone::new(false);
    let throw = |at: &[f64], n: u32, _: u32| catapult(at, n);
    l.form("measuring_rule", agreed());
    let wrong = |change: fn(&mut Value)| {
        let mut f = real_factors();
        change(&mut f["factors"][0]);
        l.form_error("factors", f)
    };
    assert!(wrong(|f| f["step"] = json!(7_000)).contains("nicht in Schritten von 7"));
    assert!(wrong(|f| f["low"] = json!(60_000)).contains("unter der hohen"));
    assert!(wrong(|f| f["name"] = json!("gummis")).contains("zweimal"));
    l.form("factors", real_factors());
    let f = l.view("factors");
    assert_eq!(f.factors.iter().map(|f| f.has_center()).collect::<Vec<_>>(), [true, true, false]);
    assert!(f.notices[0].starts_with("Anschlag"));
    let (low, high) = (json!({"a": 30_000, "b": 2_000, "c": 1_000}), json!({"a": 50_000, "b": 3_000, "c": 2_000}));
    l.form("geometry", json!({"short": low, "long": high, "short_cm": [250_000, 251_000, 249_000], "long_cm": [420_000, 421_000, 419_000]}));
    l.form("target", json!({"cm": 330_000, "tolerance": 15_000}));
    assert!(l
        .form_error("start_setting", json!({"a": 40_000, "b": 2_500, "c": 1_000, "throws": 10}))
        .contains("nicht auf 2,5"));
    l.form("start_setting", json!({"a": 40_000, "b": 2_000, "c": 1_000, "throws": 10}));

    // Eintragen, ändern, zurücknehmen; am echten Katapult wirft die App nicht.
    assert!(throw_next(&l.d, &l.p, "test_throws", false).is_err());
    let put = |mm| enter(&l.d, &l.p, "test_throws", Draft { number: 1, reading: 0, mm });
    assert!(put(Some(0)).unwrap_err().to_string().contains("Fehlwurf"));
    put(Some(2800)).unwrap();
    put(Some(2810)).unwrap();
    assert_eq!(l.view("test_throws").capture.unwrap().draft, [Draft { number: 1, reading: 0, mm: Some(2810) }]);
    withdraw(&l.d, &l.p, "test_throws", 1, 0).unwrap();
    l.collect("test_throws", throw);
    l.run("test_throws");
    l.judge("test_throws");
    l.form("charter", charter());
    l.close(Stage::Define);

    l.form("type1", json!({"reference": 400_000, "persons": ["Ada", "Ben"]}));
    l.collect("type1", |_, n, person| Some(400.0 + f64::from(person) + f64::from(n % 3) * 0.5));
    let Evaluation::Type1 { persons, .. } = l.run("type1") else { panic!() };
    assert!((persons[1].bias - persons[0].bias - 1.0).abs() < 1e-9);
    l.collect("gage_rr", |_, n, person| Some(280.0 + 9.0 * f64::from(n) + f64::from((n + person) % 2)));
    l.run("gage_rr");
    assert_eq!(l.judge("gage_rr").choice, "good");
    l.collect("baseline", throw);
    l.run("baseline");
    assert_eq!(l.judge("baseline").choice, "location");
    l.close(Stage::Measure);

    l.form("design", json!({"replicates": 2, "center_points": 4, "fraction": "full", "blocks": false}));
    l.collect("trials", throw);
    let c = l.view("trials");
    assert_eq!(c.rows.iter().filter(|r| r.cm.is_none()).count(), 2, "zwei Fehlwürfe stehen im Protokoll");
    // Mittelpunkte stehen auf beiden Stufen des Anschlags, der keine Mitte hat.
    let center = |hole: f64| c.rows.iter().filter(|r| r.setting[0].value == 40.0 && r.setting[2].value == hole).count();
    assert_eq!((center(1.0), center(2.0)), (2, 2));
    let Evaluation::Model { notes, residuals, .. } = l.run("model") else { panic!() };
    assert_eq!(residuals.len(), 18);
    assert!(
        notes.iter().any(|n| n.contains("2 Fehlwürfe")) && notes.iter().any(|n| n.contains("Vermutung")),
        "{notes:?}"
    );
    l.judge("model");
    l.close(Stage::Analyze);

    // Vorschläge kennen nur 1, 2 oder 3 Gummis und Loch 1 oder 2.
    let s = l.view("setting").suggestions;
    assert!(
        !s.is_empty()
            && s.iter().all(|s| s.values[1].fract() == 0.0 && s.values[2].fract() == 0.0 && s.values[0].fract() == 0.0)
    );
    let state = l.d.state(&l.p).unwrap();
    let bands = solve(&state, &[40.0, 2.0, 2.0], 1).unwrap();
    assert!(bands.exact.unwrap().fract() != 0.0 && bands.choices.iter().all(|(v, _)| v.fract() == 0.0), "{bands:?}");
    let int = |v: f64| (v * 1000.0).round() as i64;
    let v = &s[0].values;
    l.form("setting", json!({"a": int(v[0]), "b": int(v[1]), "c": int(v[2]), "throws": 10}));
    l.run("forecast");
    // Ein Fehlwurf bei der Bestätigung zählt nicht als Null.
    l.collect("confirmation", |at, n, _| if n == 4 { None } else { catapult(at, n) });
    let Evaluation::Confirmation { series, mean_range, .. } = l.run("confirmation") else { panic!() };
    assert_eq!((series.misses.clone(), series.values.len()), (vec![4], 9));
    assert!(series.summary.min > 300.0);
    // Auch ein richtiges Modell wird in etwa 5 von 100 Fällen nicht bestätigt. Das Urteil folgt den Zahlen.
    let inside = (mean_range.0..=mean_range.1).contains(&series.summary.mean);
    assert_eq!(l.judge("confirmation").choice == "confirmed", inside);
    l.close(Stage::Improve);
    for id in ["control_chart", "capability"] {
        l.run(id);
        assert!(l.judge(id).truth.is_none(), "ein echtes Katapult kennt niemand ganz");
    }
    l.run("comparison");
    l.form("reflection", reflection());
    l.close(Stage::Control);

    let files = export(&l.d, &l.p).unwrap();
    let get = |name: &str| {
        files.iter().find(|(n, _)| n == name).map(|(_, t)| t.as_str()).unwrap_or_else(|| panic!("{name} fehlt"))
    };
    let all = get("zusammenfassung.txt");
    for part in [
        "DEFINE",
        "CONTROL",
        "Weite in cm = ",
        "%GRR",
        "Cpk = ",
        "330 ± 15 cm",
        "Fehlerquellen: Gummi",
        "Einordnung der App",
    ] {
        assert!(all.contains(part), "{part} fehlt in:\n{all}");
    }
    assert!(!all.contains("SIMULIERT"));
    let trials = get("daten/12_trials.csv");
    assert!(trials.starts_with('\u{feff}') && trials.lines().count() == 21, "{trials}");
    assert_eq!(trials.lines().filter(|l| l.ends_with(';')).count(), 2, "ein Fehlwurf hat keine Weite");
    for table in [
        "13_model_effekte",
        "13_model_koeffizienten",
        "13_model_abweichungen",
        "09_gage_rr_auswertung",
        "17_control_chart_auswertung",
        "19_comparison_auswertung",
        "urteile",
    ] {
        let text = get(&format!("daten/{table}.csv"));
        let width = |l: &str| l.matches(';').count();
        assert!(
            text.lines().count() > 1 && text.lines().all(|l| width(l) == width(text.lines().next().unwrap())),
            "{table}"
        );
    }
}

#[test]
fn an_export_shows_no_hidden_judgement_and_runs_no_formula() {
    let l = Lone::new(true);
    l.form("measuring_rule", json!({"agreed": true, "tool": "=HYPERLINK(1)", "note": ""}));
    let factors = json!({"factors": [
        {"part": "pull_angle", "low": 160_000, "high": 180_000},
        {"part": "tower_position", "low": 2_000, "high": 4_000},
    ]});
    l.form("factors", factors);
    let at = json!({"a": 170_000, "b": 3_000});
    l.form("geometry", json!({"short": at, "long": at, "short_cm": [300_000, 300_000, 300_000], "long_cm": [400_000, 400_000, 400_000]}));
    l.form("target", json!({"cm": 350_000, "tolerance": 15_000}));
    l.form("start_setting", json!({"a": 170_000, "b": 3_000, "throws": 10}));
    l.collect("test_throws", |_, _, _| None);
    l.run("test_throws");
    let j = l.view("test_throws").judgement.unwrap();
    l.d.judge(&l.p, &j.id, "bad", "=1+1 GEHEIMGRUND").unwrap();
    let text = |files: Vec<File>| files.into_iter().map(|(n, t)| n + &t).collect::<String>();
    let before = text(export(&l.d, &l.p).unwrap());
    assert!(!before.contains("GEHEIMGRUND") && before.contains("SIMULIERTE DATEN"));
    l.d.reveal(&l.p, &j.id, vec![]).unwrap();
    assert!(text(export(&l.d, &l.p).unwrap()).contains("\"'=1+1 GEHEIMGRUND\""));
}

#[test]
fn changed_factors_invalidate_what_was_built_on_them() {
    let l = Lone::new(false);
    l.form("measuring_rule", agreed());
    l.form("factors", real_factors());
    let at = json!({"a": 30_000, "b": 1_000, "c": 1_000});
    l.form("geometry", json!({"short": at, "long": at, "short_cm": [250_000, 251_000, 249_000], "long_cm": [420_000, 421_000, 419_000]}));
    l.form("target", json!({"cm": 330_000, "tolerance": 15_000}));
    let mut changed = real_factors();
    changed["factors"][0]["low"] = json!(35_000);
    l.form("factors", changed);
    let view = project(&l.d, &l.p).unwrap();
    assert_eq!(view.next, Some("geometry"), "die Vermessung lag außerhalb der neuen Stufen");
    assert!(view.stages[0].missing.iter().any(|m| m.contains("passen nicht mehr")));
}

#[test]
fn two_people_share_one_real_catapult() {
    let (lead, doc1, doc2) = (device("Ada"), device("Ben"), device("Cem"));
    let leader = device("Kim");
    let work = Assignment::new("Versuch", Template::Full, false, Options::default()).unwrap();
    let (code, door) = leader.create_course("Kurs", "Kim", vec![work.clone()]).unwrap();
    lead.enter(&code, &code.key().unwrap(), &door.document, "Ada").unwrap();
    let p = lead.create_project(&door.course, &work.id, "Blau").unwrap();
    let (invite, door) = lead.invite(&p).unwrap();
    for (d, name) in [(&doc1, "Ben"), (&doc2, "Cem")] {
        d.enter(&invite, &invite.key().unwrap(), &door.document, name).unwrap();
    }
    let sync = || {
        for _ in 0..20 {
            let all = [&lead, &doc1, &doc2, &leader];
            let mail: Vec<_> = all
                .iter()
                .flat_map(|d| {
                    let out = d.outbox(1000).unwrap();
                    d.sent_off(&out.iter().map(|e| e.id).collect::<Vec<_>>()).unwrap();
                    out
                })
                .collect();
            for d in all {
                d.receive(
                    &mail.iter().filter(|e| &e.to == d.identity().id()).cloned().map(|e| (1, e)).collect::<Vec<_>>(),
                )
                .unwrap();
            }
        }
    };
    sync();
    for d in [&doc1, &doc2] {
        lead.set_role(&p, d.identity().id(), Role::Documentation).unwrap();
    }
    save_form(&lead, &p, "measuring_rule", agreed()).unwrap();
    save_form(&lead, &p, "factors", real_factors()).unwrap();
    let at = json!({"a": 40_000, "b": 2_000, "c": 1_000});
    save_form(
        &lead,
        &p,
        "geometry",
        json!({"short": at, "long": at, "short_cm": [1000, 1000, 1000], "long_cm": [500_000, 500_000, 500_000]}),
    )
    .unwrap();
    save_form(&lead, &p, "target", json!({"cm": 330_000, "tolerance": 15_000})).unwrap();
    save_form(&lead, &p, "start_setting", json!({"a": 40_000, "b": 2_000, "c": 1_000, "throws": 10})).unwrap();
    sync();
    let open = |d: &Device, all: bool| step(d, &p, "test_throws", all).unwrap().capture.unwrap().open.len();
    // Eine Person trägt ein, die andere kann einspringen.
    let mut each = [open(&doc1, false), open(&doc2, false)];
    each.sort();
    assert_eq!((each, open(&doc1, true), open(&doc2, true), open(&lead, false)), ([0, 5], 5, 5, 0));
}

#[test]
fn the_classic_catapult_keeps_hook_and_cup_apart() {
    for simulated in [true, false] {
        let l = Lone::new(simulated);
        l.form("measuring_rule", agreed());
        let form = |cup: i64, stop: Value| {
            json!({"factors": [
                {"part": "pull_angle", "low": 160_000, "high": 180_000},
                {"part": "hook_position", "low": 2_000, "high": 4_000},
            ], "fixed": [{"part": "cup_position", "value": cup}, stop]})
        };
        let stop = |v: i64| json!({"part": "stop_position", "value": v});
        assert!(l.form_error("factors", form(4_000, stop(3_000))).contains("weiter außen"));
        assert!(l.form_error("factors", form(6_000, stop(7_000))).contains("Stoppposition geht nur von 1 bis 6."));
        assert!(l.form_error("factors", form(6_000, stop(2_500))).contains("ganze Zahlen"));
        let twice = json!({"part": "hook_position", "value": 3_000});
        assert!(l.form_error("factors", form(6_000, twice)).contains("zweimal"));
        l.form("factors", form(5_000, stop(2_000)));
        let v = l.view("factors");
        assert_eq!((v.factors[1].step, v.factors[1].levels(), v.factors[1].has_center()), (1.0, 3, true));
        let fixed: Vec<(&str, f64)> = v.fixed.iter().map(|s| (s.name.as_str(), s.value)).collect();
        // Am echten Katapult hat die Gruppe den Turm nicht angegeben.
        let expected = [("Stoppposition", 2.0), ("Turmposition", 3.0), ("Becherposition", 5.0)];
        let expected: Vec<_> = expected.into_iter().filter(|(n, _)| simulated || *n != "Turmposition").collect();
        assert_eq!(fixed, expected);
    }
}
