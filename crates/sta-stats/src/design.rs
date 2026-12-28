//! Versuchspläne mit zwei Stufen: voll, halb und geviertelt, mit Wiederholungen, Mittelpunkten und Blöcken.

use serde::{Deserialize, Serialize};

use crate::rng::Rng;
use crate::{invalid, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fraction {
    Full,
    Half,
    Quarter,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DesignSpec {
    /// Je Faktor: Lässt er sich auf die Mitte stellen? Die Länge ist die Zahl der Faktoren.
    pub has_center: Vec<bool>,
    pub fraction: Fraction,
    pub replicates: usize,
    pub center_points: usize,
    /// Zwei Blöcke, etwa vor und nach der Mittagspause.
    pub blocks: bool,
    /// Bestimmt die ausgeloste Reihenfolge.
    pub seed: String,
}

/// Ein Wurf des Plans. Stufen kodiert: −1 tief, +1 hoch, 0 Mitte.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Run {
    /// Nummer in der ausgelosten Reihenfolge, ab 1.
    pub number: usize,
    pub coded: Vec<f64>,
    /// 1 oder 2; ohne Blöcke immer 1.
    pub block: u8,
    pub center: bool,
}

/// Zwei Effekte, die der Plan nicht trennen kann. Jeder Effekt ist die Menge seiner Faktoren (Nummern ab 0).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Alias {
    pub effect: Vec<usize>,
    pub same_as: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Design {
    pub runs: Vec<Run>,
    /// Zahl der verschiedenen Eckpunkte.
    pub corners: usize,
    /// Vermengte Haupteffekte und Zweifach-Wechselwirkungen.
    pub aliases: Vec<Alias>,
}

pub fn generate(spec: &DesignSpec) -> Result<Design> {
    let k = spec.has_center.len();
    let fewest = match spec.fraction {
        Fraction::Full => 2,
        Fraction::Half => 3,
        // Mit vier Faktoren blieben vier Würfe: zwei Faktoren würden immer gemeinsam verstellt.
        Fraction::Quarter => 5,
    };
    if !(fewest..=6).contains(&k) {
        return invalid(format!("Dieser Plan braucht {fewest} bis 6 Faktoren."));
    }
    if !(1..=10).contains(&spec.replicates) || spec.center_points > 20 {
        return invalid("Möglich sind 1 bis 10 Wiederholungen und höchstens 20 Würfe in der Mitte.");
    }

    let base = match spec.fraction {
        Fraction::Full => k,
        Fraction::Half => k - 1,
        Fraction::Quarter => k - 2,
    };
    let corners: Vec<Vec<f64>> = (0..1usize << base)
        .map(|number| {
            let mut row: Vec<f64> =
                (0..base).map(|i| if number >> (base - 1 - i) & 1 == 1 { 1.0 } else { -1.0 }).collect();
            // Die übrigen Faktoren folgen aus Produkten der ersten.
            let whole: f64 = row.iter().product();
            let part: f64 = row[1..].iter().product();
            match spec.fraction {
                Fraction::Full => {}
                Fraction::Half => row.push(whole),
                Fraction::Quarter => row.extend([whole, part]),
            }
            row
        })
        .collect();
    if spec.blocks && spec.fraction != Fraction::Full && spec.replicates < 2 {
        return invalid("Ein Teilplan ohne Wiederholungen lässt sich nicht in Blöcke teilen.");
    }

    let mut runs = Vec::new();
    for replicate in 0..spec.replicates {
        for row in &corners {
            let block = match (spec.blocks, spec.fraction) {
                (false, _) => 1,
                // Der Block fällt mit der höchsten Wechselwirkung zusammen, nie mit einem Haupteffekt.
                (true, Fraction::Full) => 1 + u8::from(row.iter().product::<f64>() < 0.0),
                (true, _) => 1 + u8::from(2 * replicate >= spec.replicates),
            };
            runs.push(Run { number: 0, coded: row.clone(), block, center: false });
        }
    }
    if spec.center_points > 0 && !spec.has_center.contains(&true) {
        return invalid("Kein Faktor lässt sich auf die Mitte stellen.");
    }
    // Faktoren ohne Mitte stehen reihum auf allen Kombinationen ihrer Stufen. Lägen sie immer tief, wüsste niemand, ob
    // die Krümmung auch auf der hohen Stufe gilt.
    for i in 0..spec.center_points {
        // Im zweiten Block beginnt die Reihe versetzt, damit sich die Stufen auf beide Blöcke verteilen.
        let mut combination = if spec.blocks { i / 2 + i % 2 } else { i };
        let coded = spec
            .has_center
            .iter()
            .map(|ok| {
                if *ok {
                    return 0.0;
                }
                let high = combination & 1 == 1;
                combination >>= 1;
                if high {
                    1.0
                } else {
                    -1.0
                }
            })
            .collect();
        let block = if spec.blocks { 1 + (i % 2) as u8 } else { 1 };
        runs.push(Run { number: 0, coded, block, center: true });
    }

    let mut rng = Rng::new(&format!("Versuchsplan {}", spec.seed));
    let mut ordered = Vec::with_capacity(runs.len());
    for block in [1, 2] {
        let mut part: Vec<Run> = runs.iter().filter(|r| r.block == block).cloned().collect();
        rng.shuffle(&mut part);
        ordered.append(&mut part);
    }
    ordered.iter_mut().enumerate().for_each(|(i, run)| run.number = i + 1);
    Ok(Design { runs: ordered, corners: corners.len(), aliases: aliases(&corners, k) })
}

fn aliases(corners: &[Vec<f64>], k: usize) -> Vec<Alias> {
    let mut effects: Vec<Vec<usize>> = (0..k).map(|i| vec![i]).collect();
    effects.extend((0..k).flat_map(|i| (i + 1..k).map(move |j| vec![i, j])));
    let column =
        |effect: &[usize]| -> Vec<f64> { corners.iter().map(|row| effect.iter().map(|i| row[*i]).product()).collect() };
    let columns: Vec<Vec<f64>> = effects.iter().map(|e| column(e)).collect();
    let mut found = Vec::new();
    for later in 1..effects.len() {
        if let Some(earlier) = (0..later).find(|e| {
            let product: f64 = columns[*e].iter().zip(&columns[later]).map(|(a, b)| a * b).sum();
            product.abs() == corners.len() as f64
        }) {
            found.push(Alias { effect: effects[later].clone(), same_as: effects[earlier].clone() });
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(k: usize, fraction: Fraction) -> DesignSpec {
        DesignSpec {
            has_center: vec![true; k],
            fraction,
            replicates: 3,
            center_points: 0,
            blocks: false,
            seed: "Test".into(),
        }
    }

    fn correlation(design: &Design, a: usize, b: usize) -> f64 {
        design.runs.iter().map(|r| r.coded[a] * r.coded[b]).sum::<f64>() / design.runs.len() as f64
    }

    #[test]
    fn every_design_moves_each_factor_on_its_own() {
        for (k, fraction) in [2, 3, 4, 5, 6]
            .map(|k| (k, Fraction::Full))
            .into_iter()
            .chain([3, 4, 5, 6].map(|k| (k, Fraction::Half)))
            .chain([5, 6].map(|k| (k, Fraction::Quarter)))
        {
            let design = generate(&spec(k, fraction)).unwrap();
            for a in 0..k {
                assert_eq!(design.runs.iter().map(|r| r.coded[a]).sum::<f64>(), 0.0);
                for b in 0..a {
                    assert_eq!(correlation(&design, a, b), 0.0, "{fraction:?} mit {k} Faktoren, Paar {a} und {b}");
                }
            }
        }
        assert!(generate(&spec(4, Fraction::Quarter)).is_err());
        assert!(generate(&spec(2, Fraction::Half)).is_err());
    }

    #[test]
    fn the_order_is_drawn_and_repeatable() {
        let one = generate(&spec(3, Fraction::Full)).unwrap();
        assert_eq!(one, generate(&spec(3, Fraction::Full)).unwrap());
        assert_eq!(one.runs.len(), 24);
        assert_eq!(one.runs.iter().map(|r| r.number).collect::<Vec<_>>(), (1..=24).collect::<Vec<_>>());
        let other = generate(&DesignSpec { seed: "anders".into(), ..spec(3, Fraction::Full) }).unwrap();
        assert_ne!(one.runs, other.runs);
    }

    #[test]
    fn a_full_design_has_no_aliases_and_a_half_one_names_them() {
        assert!(generate(&spec(3, Fraction::Full)).unwrap().aliases.is_empty());
        let half = generate(&spec(3, Fraction::Half)).unwrap().aliases;
        assert_eq!(half.len(), 3);
        assert_eq!(half[0], Alias { effect: vec![0, 1], same_as: vec![2] });
        // Vier Faktoren: Haupteffekte frei, Wechselwirkungen paarweise vermengt.
        let half = generate(&spec(4, Fraction::Half)).unwrap().aliases;
        assert!(half.iter().all(|a| a.effect.len() == 2 && a.same_as.len() == 2));
        assert_eq!(half.len(), 3);
    }

    #[test]
    fn blocks_balance_every_factor() {
        for fraction in [Fraction::Full, Fraction::Half] {
            let design =
                generate(&DesignSpec { blocks: true, replicates: 2, center_points: 4, ..spec(3, fraction) }).unwrap();
            for block in [1, 2] {
                let part: Vec<&Run> = design.runs.iter().filter(|r| r.block == block).collect();
                assert_eq!(part.iter().filter(|r| r.center).count(), 2);
                for factor in 0..3 {
                    assert_eq!(part.iter().map(|r| r.coded[factor]).sum::<f64>(), 0.0);
                }
            }
            // Erst der ganze erste Block, dann der zweite.
            assert!(design.runs.windows(2).all(|w| w[0].block <= w[1].block));
        }
    }

    #[test]
    fn center_runs_visit_every_level_of_a_factor_without_a_middle() {
        for blocks in [false, true] {
            let wanted = DesignSpec {
                has_center: vec![true, false, false],
                center_points: 8,
                blocks,
                ..spec(3, Fraction::Full)
            };
            let design = generate(&wanted).unwrap();
            let center: Vec<&Run> = design.runs.iter().filter(|r| r.center).collect();
            for (b, c) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                assert_eq!(center.iter().filter(|r| r.coded == [0.0, b, c]).count(), 2, "{b} {c}");
            }
        }
    }
}
