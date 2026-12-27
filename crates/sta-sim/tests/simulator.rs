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

#[test]
fn the_mean_distance_matches_the_python_simulator() {
    #[derive(serde::Deserialize)]
    struct Case {
        settings: Settings,
        distance: f64,
    }
    let cases: Vec<Case> = serde_json::from_str(include_str!("reference.json")).unwrap();
    for case in cases {
        assert!((mean_distance(&case.settings) - case.distance).abs() < 1e-9, "{:?}", case.settings);
    }
}

#[test]
fn a_throw_is_the_same_on_every_laptop() {
    let (a, b) = (world(Scenario::Normal), world(Scenario::Normal));
    let throw = Throw { series: "versuch", number: 7, of: 24 };
    let one = Settings(vec![(Factor::PullAngle, 160.0), (Factor::BandPosition, 10.0)]);
    let swapped = Settings(vec![(Factor::BandPosition, 10.0), (Factor::PullAngle, 160.0)]);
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
    let levels = [(Factor::PullAngle, 140.0, 160.0), (Factor::BandPosition, 10.0, 16.0)];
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
    // 20 von 40 Grad sind die halbe Spanne: 57 cm je kodierter Einheit, also 57 cm Effekt.
    assert!((truth.main[0] - 57.0).abs() < 1e-9 && (truth.main[1] - 60.0).abs() < 1e-9);
    assert!((truth.together[0].2 - 6.0).abs() < 1e-9);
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
    assert!(Settings(vec![(Factor::PullAngle, 171.0)]).check().is_err());
    assert!(Settings(vec![(Factor::PullAngle, 170.0)]).check().is_ok());
}
