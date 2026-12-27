//! Eigenschaften, die ohne Referenz gelten müssen, und die Stellen, an denen der Kern vom Notebook abweicht.

use sta_stats::*;

fn observations(design: &Design, y: impl Fn(&Run) -> f64) -> Vec<Observation> {
    design.runs.iter().map(|r| Observation { coded: r.coded.clone(), block: r.block, y: y(r) }).collect()
}

fn plan(k: usize, center_points: usize, blocks: bool, fraction: Fraction) -> Design {
    let spec = DesignSpec {
        has_center: vec![true; k],
        fraction,
        replicates: 3,
        center_points,
        blocks,
        seed: "Verhalten".into(),
    };
    generate(&spec).unwrap()
}

/// Kleine feste Störung, damit es eine Reststreuung gibt.
fn wobble(r: &Run) -> f64 {
    [0.4, -0.7, 0.2, 0.9, -0.5][r.number % 5]
}

/// Vier von Hand nachrechenbare Mittelwerte: 255, 285, 305 und 355 cm.
#[test]
fn effects_match_the_hand_calculation() {
    let design = plan(2, 0, false, Fraction::Full);
    let y = |r: &Run| match (r.coded[0] > 0.0, r.coded[1] > 0.0) {
        (false, false) => 255.0,
        (true, false) => 285.0,
        (false, true) => 305.0,
        (true, true) => 355.0,
    };
    let effects = Model::fit(&observations(&design, y), FitOptions::default()).unwrap().effects();
    let named: Vec<(Term, i64)> = effects.iter().map(|e| (e.term, e.effect.round() as i64)).collect();
    assert_eq!(named, [(Term::Factor(1), 60), (Term::Factor(0), 40), (Term::Interaction(0, 1), 10)]);
}

#[test]
fn a_solution_hits_the_target_inside_the_tested_range() {
    let design = plan(3, 4, false, Fraction::Full);
    let y = |r: &Run| {
        let x = &r.coded;
        300.0 + 40.0 * x[0] + 20.0 * x[1] - 10.0 * x[2] + 8.0 * x[0] * x[1] - f64::from(u8::from(!r.center)) * 12.0
            + wobble(r)
    };
    let model = Model::fit(&observations(&design, y), FitOptions::default()).unwrap();
    assert!(model.coefficient(Term::Curvature).is_some());
    let s = model.solve(&[0.0, 0.5, -0.5], 0, 300.0).unwrap();
    let x = s.coded.unwrap();
    assert!((model.value_at(&[x, 0.5, -0.5]) - 300.0).abs() < 1e-8);
    assert!(s.low < 300.0 && 300.0 < s.high);

    let far = model.solve(&[0.0, 0.5, -0.5], 0, 900.0).unwrap();
    assert_eq!(far.coded, None);
    assert!(model.solve(&[0.0, 1.2, 0.0], 0, 300.0).is_err());
    let (low, high) = model.reach();
    for x in [[-1.0, -1.0, 1.0], [1.0, 1.0, -1.0], [0.0; 3], [0.3, -0.9, 0.4]] {
        assert!((low - 1e-9..=high + 1e-9).contains(&model.value_at(&x)));
    }
}

#[test]
fn blocks_take_the_shift_between_morning_and_afternoon() {
    let design = plan(3, 0, true, Fraction::Full);
    let y = |r: &Run| 300.0 + 30.0 * r.coded[0] + if r.block == 2 { 14.0 } else { 0.0 } + wobble(r);
    let model = Model::fit(&observations(&design, y), FitOptions::default()).unwrap();
    assert!((model.coefficient(Term::Block).unwrap().value - 7.0).abs() < 0.5);
    assert!(model.sigma.unwrap() < 1.0);
    let (small, _) = prune(&model, 0.05);
    assert!(small.coefficient(Term::Block).is_some());
}

/// Das Notebook verteilte vermengte Effekte still auf beide Terme.
#[test]
fn a_half_design_names_what_it_cannot_separate() {
    let design = plan(3, 0, false, Fraction::Half);
    let model =
        Model::fit(&observations(&design, |r| 300.0 + 30.0 * r.coded[0] + wobble(r)), FitOptions::default()).unwrap();
    assert_eq!(model.inseparable, [Term::Interaction(0, 1), Term::Interaction(0, 2), Term::Interaction(1, 2)]);
    assert!((model.coefficient(Term::Factor(0)).unwrap().value - 30.0).abs() < 0.5);
}

#[test]
fn without_repeats_there_are_effects_but_no_p_values() {
    let data: Vec<Observation> = [(-1.0, -1.0, 255.0), (1.0, -1.0, 285.0), (-1.0, 1.0, 305.0), (1.0, 1.0, 355.0)]
        .map(|(a, b, y)| Observation { coded: vec![a, b], block: 1, y })
        .to_vec();
    let model = Model::fit(&data, FitOptions::default()).unwrap();
    assert_eq!(model.df_residual, 0);
    assert!(model.effects().iter().all(|e| e.p.is_none()));
    assert!(model.predict(&[0.0, 0.0]).is_err());
    assert!(model.press().is_none());
    assert_eq!(prune(&model, 0.05).1, []);
}

/// Bei richtigem Modell darf der Vergleich nur in etwa 5 % der Fälle Alarm schlagen. Das Notebook verglich den
/// Mittelwert der Würfe mit dem Bereich für den wahren Mittelwert und kam auf rund 23 %.
#[test]
fn a_right_model_is_rarely_called_wrong() {
    let design = plan(3, 0, false, Fraction::Full);
    let mut rng = Rng::new("Fehlalarm");
    let (mut alarms, trials) = (0, 1500);
    for _ in 0..trials {
        let data: Vec<Observation> = design
            .runs
            .iter()
            .map(|r| Observation { coded: r.coded.clone(), block: 1, y: rng.normal(300.0 + 30.0 * r.coded[0], 5.0) })
            .collect();
        let model = Model::fit(&data, FitOptions { interactions: false, curvature: false }).unwrap();
        let p = model.predict(&[0.4, -0.3, 0.2]).unwrap();
        let throws: Vec<f64> = (0..10).map(|_| rng.normal(312.0, 5.0)).collect();
        alarms += u32::from(!confirmation(&throws, &p, 312.0, 15.0).unwrap().mean_fits);
    }
    let share = f64::from(alarms) / f64::from(trials);
    assert!((0.03..0.075).contains(&share), "{share}");
}

/// Ohne Unterschied zwischen den Personen findet die Analyse im Mittel auch keinen.
#[test]
fn equal_persons_show_no_difference() {
    let mut rng = Rng::new("Gleiche Personen");
    let mut found: Vec<f64> = (0..400)
        .map(|_| {
            let throws: Vec<f64> = (0..10).map(|_| rng.normal(300.0, 5.0)).collect();
            let readings: Vec<Reading> = (0..30)
                .map(|i| Reading { part: i / 3, person: i % 3, value: rng.normal(throws[i / 3], 1.0) })
                .collect();
            gage_rr(&readings).unwrap().var_reproducibility
        })
        .collect();
    assert!(mean(&found) < 0.06);
    found.sort_by(f64::total_cmp);
    assert_eq!(found[200], 0.0);
}

#[test]
fn a_chart_sees_a_jump_and_a_long_run() {
    let mut x = vec![300.0, 303.0, 298.0, 301.0, 299.0, 302.0, 297.0, 300.0, 303.0, 299.0];
    assert!(control_chart(&x, None).unwrap().stable);
    x.push(340.0);
    let chart = control_chart(&x, Some(10)).unwrap();
    assert_eq!(chart.outside, [10]);
    assert!(!chart.stable);

    let run: Vec<f64> = [299.0, 298.0, 299.5].into_iter().chain((0..8).map(|i| 301.0 + 0.1 * f64::from(i))).collect();
    let mut wide = run.clone();
    wide.splice(0..0, [297.0, 299.0, 298.0, 299.0, 297.5]);
    assert_eq!(control_chart(&wide, None).unwrap().runs.last(), Some(&(wide.len() - 1)));
}

#[test]
fn bad_input_is_refused_with_a_reason() {
    assert_eq!(summarize(&[]), Err(Error::TooFew { needed: 1, found: 0 }));
    assert!(summarize(&[1.0, f64::NAN]).is_err());
    assert!(shapiro_wilk(&[5.0; 10]).is_err());
    assert!(capability(&[1.0, 2.0], 3.0, 1.0).is_err());
    let one_person: Vec<Reading> = (0..6).map(|i| Reading { part: i, person: 0, value: i as f64 }).collect();
    assert!(gage_rr(&one_person).is_err());
}
