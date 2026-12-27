//! Vergleich mit den Referenzwerten aus Python (`tools/reference.py`).

use serde_json::Value;
use sta_stats::*;

fn reference(part: &str) -> Vec<(String, Value)> {
    let all: Value = serde_json::from_str(include_str!("fixtures/reference.json")).unwrap();
    let cases: Vec<_> = all[part].as_object().unwrap().iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    assert!(!cases.is_empty());
    cases
}

fn floats(v: &Value) -> Vec<f64> {
    v.as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect()
}

/// Relative Abweichung, bei Werten nahe 0 absolut gegen `floor`.
#[track_caller]
fn close(what: &str, ours: f64, theirs: &Value, relative: f64, floor: f64) {
    let theirs = theirs.as_f64().unwrap_or_else(|| panic!("{what}: kein Referenzwert"));
    let error = (ours - theirs).abs() / theirs.abs().max(floor);
    assert!(error <= relative, "{what}: {ours} statt {theirs}, Abweichung {error:.1e}");
}

#[test]
fn series() {
    for (name, case) in reference("series") {
        let x = floats(&case["x"]);
        let at = |what: &str| format!("{name}, {what}");
        close(&at("Mittelwert"), mean(&x), &case["mean"], 1e-12, 1.0);
        close(&at("s"), sd(&x), &case["sd"], 1e-10, 1e-3);

        let test = shapiro_wilk(&x).unwrap();
        close(&at("W"), test.w, &case["w"], 1e-7, 1.0);
        close(&at("p"), test.p, &case["p"], 1e-5, 1e-9);

        let chart = control_chart(&x, None).unwrap();
        close(&at("mittlere Spannweite"), chart.mean_range, &case["mr_bar"], 1e-10, 1e-3);
        close(&at("obere Grenze"), chart.upper, &case["ucl"], 1e-10, 1.0);
        close(&at("untere Grenze"), chart.lower, &case["lcl"], 1e-10, 1.0);
        close(&at("Grenze der Spannweite"), chart.range_upper, &case["ucl_mr"], 1e-10, 1e-3);
        assert_eq!(chart.outside.len() as u64, case["outside"].as_u64().unwrap(), "{name}");
        assert_eq!(chart.ranges_outside.len() as u64, case["ranges_outside"].as_u64().unwrap(), "{name}");

        let able = capability(&x, 285.0, 315.0).unwrap();
        close(&at("Cp"), able.cp, &case["cp"], 1e-10, 1e-3);
        close(&at("Cpk"), able.cpk, &case["cpk"], 1e-9, 1e-3);

        let plot = probability_plot(&x).unwrap();
        for (point, theirs) in plot.points.iter().zip(case["osm"].as_array().unwrap()) {
            close(&at("Quantil"), point.0, theirs, 1e-8, 1.0);
        }
        close(&at("Steigung"), plot.slope, &case["slope"], 1e-8, 1e-3);
        close(&at("Achsenabschnitt"), plot.intercept, &case["intercept"], 1e-8, 1.0);
    }
}

#[test]
fn gage() {
    for (name, case) in reference("gage_rr") {
        let readings: Vec<Reading> = case["readings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| Reading {
                part: r[0].as_u64().unwrap() as usize,
                person: r[1].as_u64().unwrap() as usize,
                value: r[2].as_f64().unwrap(),
            })
            .collect();
        let g = gage_rr(&readings).unwrap();
        for (key, ours) in [
            ("var_part", g.var_part),
            ("var_repeatability", g.var_repeatability),
            ("var_reproducibility", g.var_reproducibility),
            ("var_interaction", g.var_interaction),
            ("var_total", g.var_total),
            ("percent_grr", g.percent_grr),
        ] {
            close(&format!("{name}, {key}"), ours, &case[key], 1e-8, 1e-2);
        }
    }
}

fn term(name: &str) -> Term {
    match name {
        "mean" => Term::Mean,
        "curvature" => Term::Curvature,
        _ => match name.strip_prefix("sq") {
            Some(i) => Term::Square(i.parse().unwrap()),
            None => match name.split_once('x') {
                Some((a, b)) => Term::Interaction(a.parse().unwrap(), b.parse().unwrap()),
                None => Term::Factor(name.parse().unwrap()),
            },
        },
    }
}

fn compare(name: &str, model: &Model, case: &Value) {
    let params = case["params"].as_object().unwrap();
    assert_eq!(model.coefficients.len(), params.len(), "{name}: andere Terme, {:?}", model.coefficients);
    for (key, value) in params {
        let c = model.coefficient(term(key)).unwrap_or_else(|| panic!("{name}: {key} fehlt"));
        close(&format!("{name}, {key}"), c.value, value, 1e-8, 1.0);
        close(&format!("{name}, se {key}"), c.se.unwrap(), &case["se"][key], 1e-8, 1e-3);
        // p-Werte nahe 0 schwanken schon durch die letzte Stelle von t.
        close(&format!("{name}, p {key}"), c.p.unwrap(), &case["p"][key], 1e-8, 1e-9);
    }
    close(&format!("{name}, R²"), model.r2, &case["r2"], 1e-8, 1.0);
    close(&format!("{name}, R² angepasst"), model.r2_adjusted.unwrap(), &case["r2_adj"], 1e-8, 1.0);
    close(&format!("{name}, Reststreuung"), model.sigma.unwrap(), &case["sigma"], 1e-8, 1e-3);
    close(&format!("{name}, R² Vorhersage"), model.press().unwrap().r2_predicted, &case["r2_pred"], 1e-8, 1.0);
    assert_eq!(model.df_residual as u64, case["df"].as_u64().unwrap());
}

#[test]
fn models() {
    for (name, case) in reference("models") {
        let y = floats(&case["y"]);
        let data: Vec<Observation> = case["coded"]
            .as_array()
            .unwrap()
            .iter()
            .zip(&y)
            .map(|(row, y)| Observation { coded: floats(row), block: 1, y: *y })
            .collect();
        let model = Model::fit(&data, FitOptions::default()).unwrap();
        compare(&format!("{name}, voll"), &model, &case["full"]);
        let (small, _) = prune(&model, 0.05);
        if case["pruned"].is_null() {
            let terms: Vec<Term> = small.coefficients.iter().map(|c| c.term).collect();
            assert_eq!(terms, [Term::Mean], "{name}");
            continue;
        }
        compare(&format!("{name}, ausgedünnt"), &small, &case["pruned"]);

        let x0 = floats(&case["x0"]);
        let p = small.predict(&x0).unwrap();
        let theirs = &case["prediction"];
        for (key, ours) in [
            ("vorhersage", p.value),
            ("ci_low", p.ci_low),
            ("ci_high", p.ci_high),
            ("pi_low", p.pi_low),
            ("pi_high", p.pi_high),
            ("sigma", small.spread_at(&x0, 0.1).unwrap()),
        ] {
            close(&format!("{name}, {key}"), ours, &theirs[key], 1e-8, 1.0);
        }
        match small.lack_of_fit() {
            Some(l) => {
                let theirs = &case["lack_of_fit"];
                for (key, ours) in [("ss_pure", l.ss_pure), ("ss_lof", l.ss_lack), ("f_stat", l.f), ("p_value", l.p)] {
                    close(&format!("{name}, {key}"), ours, &theirs[key], 1e-7, 1e-3);
                }
            }
            None => assert!(case["lack_of_fit"].is_null(), "{name}: Referenz hat einen Lack-of-Fit-Test"),
        }
    }
}
