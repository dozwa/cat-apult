use sta_sim::*;
use sta_stats::*;

fn world(scenario: Scenario) -> World {
    World { seed: "Gruppe 3".into(), scenario }
}

fn series(world: &World, name: &str, n: u32, settings: &Settings) -> Vec<f64> {
    (1..=n)
        .map(|number| {
            let throw = Throw { series: name, number, of: n };
            world.measure(throw, world.landing(throw, settings), 0, 0)
        })
        .collect()
}

/// Die Mittelwerte aus dem veröffentlichten Versuch, in Zoll: Turm, Stopp, Abzugswinkel, Weite.
const PUBLISHED: [(f64, f64, f64, f64); 8] = [
    (2.0, 4.0, 160.0, 53.9),
    (2.0, 4.0, 180.0, 79.7),
    (2.0, 5.0, 160.0, 29.0),
    (2.0, 5.0, 180.0, 60.0),
    (3.0, 4.0, 160.0, 64.9),
    (3.0, 4.0, 180.0, 99.4),
    (3.0, 5.0, 160.0, 33.8),
    (3.0, 5.0, 180.0, 80.1),
];

#[test]
fn the_effects_point_where_published_measurements_point() {
    let effect = |of: &dyn Fn(usize) -> f64, high: &dyn Fn(usize) -> bool| {
        (0..8).map(|i| if high(i) { of(i) } else { -of(i) }).sum::<f64>() / 4.0
    };
    let measured = |i: usize| PUBLISHED[i].3 * 2.54;
    let ours = |i: usize| {
        let (tower, stop, pull, _) = PUBLISHED[i];
        mean_distance(&Settings(vec![
            (Factor::TowerPosition, tower),
            (Factor::StopPosition, stop),
            (Factor::PullAngle, pull),
            (Factor::HookPosition, 2.0),
            (Factor::CupPosition, 5.0),
        ]))
    };
    let sides: [&dyn Fn(usize) -> bool; 3] = [&|i| i >= 4, &|i| i % 4 >= 2, &|i| i % 2 == 1];
    for high in sides {
        let ratio = effect(&ours, high) / effect(&measured, high);
        assert!((0.4..1.7).contains(&ratio), "{ratio}");
    }
}

#[test]
fn every_setting_works_as_on_the_real_one() {
    let at = |changes: &[(Factor, f64)]| mean_distance(&Settings(changes.to_vec()));
    for (factor, low, high) in [
        (Factor::PullAngle, 160.0, 180.0),
        (Factor::TowerPosition, 2.0, 4.0),
        (Factor::HookPosition, 2.0, 4.0),
        (Factor::CupPosition, 4.0, 6.0),
    ] {
        assert!(at(&[(factor, high)]) > at(&[(factor, low)]) + 30.0, "{factor:?}");
    }
    // Der Stopp hat sein Maximum innen: zu früh fliegt der Ball zu steil, zu spät zu flach.
    let stops: Vec<f64> = (1..=6).map(|n| at(&[(Factor::StopPosition, f64::from(n))])).collect();
    assert!(stops[2] > stops[0] + 50.0 && stops[2] > stops[5] + 50.0, "{stops:?}");
    // Die Bahn im Vorlesungsraum ist 12 m lang; das Übungskatapult bleibt weit darunter.
    let far = at(&[(Factor::PullAngle, 180.0), (Factor::TowerPosition, 4.0), (Factor::HookPosition, 5.0)]);
    assert!((400.0..800.0).contains(&far), "{far}");
}

#[test]
fn a_throw_is_the_same_on_every_laptop() {
    let (a, b) = (world(Scenario::Normal), world(Scenario::Normal));
    let throw = Throw { series: "versuch", number: 7, of: 24 };
    let one = Settings(vec![(Factor::PullAngle, 160.0), (Factor::TowerPosition, 2.0)]);
    let swapped = Settings(vec![(Factor::TowerPosition, 2.0), (Factor::PullAngle, 160.0)]);
    assert_eq!(a.landing(throw, &one), b.landing(throw, &swapped));
    assert_ne!(a.landing(throw, &one), a.landing(Throw { number: 8, ..throw }, &one));
    assert_ne!(a.landing(throw, &one), a.landing(Throw { series: "basis", ..throw }, &one));
    let other = World { seed: "Gruppe 4".into(), scenario: Scenario::Normal };
    assert_ne!(a.landing(throw, &one), other.landing(throw, &one));
}

#[test]
fn the_process_is_not_yet_capable() {
    let x = series(&world(Scenario::Normal), "lang", 3000, &Settings::default());
    assert!((4.5..5.2).contains(&sd(&x)), "{}", sd(&x));
    let m = mean(&x);
    let able = capability(&x, m - 15.0, m + 15.0).unwrap();
    assert!((0.95..1.1).contains(&able.cp), "{}", able.cp);
}

/// Der Weg der Kurzübung: 2²-Plan mit drei Wiederholungen. Die Effekte liegen nahe an den wahren.
#[test]
fn an_experiment_finds_the_true_effects() {
    let levels = [(Factor::PullAngle, 160.0, 180.0), (Factor::TowerPosition, 2.0, 4.0)];
    let design = generate(&DesignSpec {
        has_center: vec![true; 2],
        fraction: Fraction::Full,
        replicates: 3,
        center_points: 0,
        blocks: false,
        seed: "Gruppe 3".into(),
    })
    .unwrap();
    let world = world(Scenario::Normal);
    let data: Vec<Observation> = design
        .runs
        .iter()
        .map(|run| {
            let set = |i: usize| if run.coded[i] > 0.0 { levels[i].2 } else { levels[i].1 };
            let settings = Settings(vec![(levels[0].0, set(0)), (levels[1].0, set(1))]);
            let throw = Throw { series: "versuch", number: run.number as u32, of: 12 };
            Observation {
                coded: run.coded.clone(),
                block: 1,
                y: world.measure(throw, world.landing(throw, &settings), 0, 0),
            }
        })
        .collect();
    let model = Model::fit(&data, FitOptions::default()).unwrap();
    let truth = truth(&levels, &Settings::default());
    let at = |pull, tower| mean_distance(&Settings(vec![(Factor::PullAngle, pull), (Factor::TowerPosition, tower)]));
    let by_hand = (at(180.0, 2.0) + at(180.0, 4.0) - at(160.0, 2.0) - at(160.0, 4.0)) / 2.0;
    assert!((truth.main[0] - by_hand).abs() < 1e-9 && truth.main[1] > 50.0 && truth.together[0].2 > 5.0);
    let found = |term| 2.0 * model.coefficient(term).unwrap().value;
    // Standardfehler eines Effekts aus 12 Würfen: 2·s/√12 ≈ 2,8 cm.
    assert!((found(Term::Factor(0)) - truth.main[0]).abs() < 9.0);
    assert!((found(Term::Factor(1)) - truth.main[1]).abs() < 9.0);
}

#[test]
fn every_scenario_leaves_its_trace() {
    let settings = Settings::default();
    let mut seen = [0, 0, 0];
    let trials = 40;
    for i in 0..trials {
        let world = |scenario| World { seed: format!("Gruppe {i}"), scenario };
        let signal = |scenario| !control_chart(&series(&world(scenario), "basis", 25, &settings), None).unwrap().stable;
        seen[0] += u32::from(signal(Scenario::Normal));
        seen[1] += u32::from(signal(Scenario::RubberChange));
        seen[2] += u32::from(signal(Scenario::FadingRubber));
    }
    assert!(seen[0] <= trials / 4, "Fehlalarme im Normalfall: {}", seen[0]);
    assert!(seen[1] >= trials * 9 / 10, "Gummiwechsel erkannt: {}", seen[1]);
    assert!(seen[2] >= trials * 6 / 10, "Nachlassendes Gummi erkannt: {}", seen[2]);

    let share = |scenario| {
        let world = world(scenario);
        let readings: Vec<Reading> = (1..=10)
            .flat_map(|number| {
                let throw = Throw { series: "msa", number, of: 10 };
                let landing = world.landing(throw, &Settings::default());
                (0..3).map(move |person| (throw, landing, person))
            })
            .map(|(throw, landing, person)| Reading {
                part: throw.number as usize,
                person: person as usize,
                value: world.measure(throw, landing, person, 0),
            })
            .collect();
        gage_rr(&readings).unwrap().percent_grr
    };
    assert!(share(Scenario::Normal) < 30.0, "{}", share(Scenario::Normal));
    assert!(share(Scenario::BiasedPerson) > 40.0, "{}", share(Scenario::BiasedPerson));
}

#[test]
fn settings_outside_the_range_are_refused() {
    assert!(Settings(vec![(Factor::PullAngle, 181.0)]).check().is_err());
    assert!(Settings(vec![(Factor::PullAngle, 180.0)]).check().is_ok());
    assert!(Settings(vec![(Factor::CupPosition, 3.0)]).check().is_err(), "dort hängt der Haken");
}
