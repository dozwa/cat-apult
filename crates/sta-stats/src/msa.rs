//! Messsystemanalyse: Type-1-Studie und Gage R&R nach der ANOVA-Methode.

use serde::Serialize;

use crate::dist::f_sf;
use crate::lin::rss;
use crate::{check, invalid, mean, sd, Result};

/// Eine Person misst mehrmals denselben Punkt, dessen wahre Lage bekannt ist.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Type1 {
    pub n: usize,
    pub mean: f64,
    /// Mittlere Abweichung vom Bezugswert.
    pub bias: f64,
    /// Streuung der Wiederholungen.
    pub repeatability: f64,
}

pub fn type1(values: &[f64], reference: f64) -> Result<Type1> {
    check(values, 2)?;
    check(&[reference], 1)?;
    let m = mean(values);
    Ok(Type1 { n: values.len(), mean: m, bias: m - reference, repeatability: sd(values) })
}

/// Eine Messung: welcher Wurf, welche Person (Nummern ab 0), welcher Wert.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reading {
    pub part: usize,
    pub person: usize,
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GageRr {
    pub n: usize,
    pub parts: usize,
    pub persons: usize,
    /// Ob Person und Wurf in Wechselwirkung stehen können. Mit einer Messung je Person und Wurf lässt sich das nicht
    /// vom Messfehler trennen; es steckt dann in der Wiederholbarkeit.
    pub with_interaction: bool,
    /// Unterschiede zwischen den Würfen.
    pub var_part: f64,
    /// Wiederholbarkeit: dieselbe Person, derselbe Wurf.
    pub var_repeatability: f64,
    /// Reproduzierbarkeit: verschiedene Personen, derselbe Wurf.
    pub var_reproducibility: f64,
    pub var_interaction: f64,
    pub var_grr: f64,
    pub var_total: f64,
    /// Anteil der Messstreuung an der gesamten Streuung in Prozent, als Verhältnis der Standardabweichungen.
    pub percent_grr: f64,
    /// Zahl der unterscheidbaren Klassen, 1,41 · σ(Teile) / σ(GRR), abgerundet. Fehlt ohne Messstreuung.
    pub distinct_categories: Option<u32>,
    pub p_person: Option<f64>,
}

fn dummies(readings: &[Reading], groups: usize, group: impl Fn(&Reading) -> usize) -> Vec<Vec<f64>> {
    (0..groups).map(|g| readings.iter().map(|r| f64::from(u8::from(group(r) == g))).collect()).collect()
}

/// Alle Personen messen dieselben Würfe, je einmal oder mehrmals. Einzelne fehlende Werte sind erlaubt.
pub fn gage_rr(readings: &[Reading]) -> Result<GageRr> {
    let y: Vec<f64> = readings.iter().map(|r| r.value).collect();
    check(&y, 4)?;
    let count = |numbers: Vec<usize>| {
        let mut numbers = numbers;
        numbers.sort_unstable();
        numbers.dedup();
        numbers
    };
    let part_ids = count(readings.iter().map(|r| r.part).collect());
    let person_ids = count(readings.iter().map(|r| r.person).collect());
    let (parts, persons) = (part_ids.len(), person_ids.len());
    if persons < 2 || parts < 2 {
        return invalid("Für die Analyse müssen mindestens zwei Personen mindestens zwei Würfe messen.");
    }
    let index = |ids: &[usize], id: usize| ids.binary_search(&id).expect("Nummer stammt aus derselben Liste");
    let by_part = dummies(readings, parts, |r| index(&part_ids, r.part));
    let by_person = dummies(readings, persons, |r| index(&person_ids, r.person));
    let cells =
        dummies(readings, parts * persons, |r| index(&part_ids, r.part) * persons + index(&person_ids, r.person));

    let n = y.len();
    let repeats = (n / (parts * persons)).max(1);
    let with_interaction = repeats > 1;

    // Quadratsummen vom Typ II: jeder Einfluss, nachdem der andere berücksichtigt ist.
    let additive: Vec<Vec<f64>> = by_part.iter().chain(&by_person).cloned().collect();
    let (rss_additive, rank_additive) = rss(&additive, &y);
    let (rss_part, rank_part) = rss(&by_part, &y);
    let (rss_person, rank_person) = rss(&by_person, &y);
    let (rss_full, rank_full) = if with_interaction { rss(&cells, &y) } else { (rss_additive, rank_additive) };
    if n <= rank_full {
        return invalid("Zu wenige Messungen, um den Messfehler zu schätzen.");
    }
    let mean_square = |ss: f64, df: usize| if df > 0 { ss.max(0.0) / df as f64 } else { 0.0 };
    let df_residual = n - rank_full;
    let ms_residual = mean_square(rss_full, df_residual);
    let df_person = rank_additive - rank_part;
    let ms_person = mean_square(rss_part - rss_additive, df_person);
    let ms_part = mean_square(rss_person - rss_additive, rank_additive - rank_person);
    let df_interaction = rank_full - rank_additive;
    let ms_interaction = mean_square(rss_additive - rss_full, df_interaction);

    // Die Mittelquadrate von Person und Wurf enthalten diesen Fehleranteil; er wird abgezogen.
    let (ms_error, df_error) =
        if with_interaction { (ms_interaction, df_interaction) } else { (ms_residual, df_residual) };
    let (partsf, personsf, repeatsf) = (parts as f64, persons as f64, repeats as f64);
    let var_repeatability = ms_residual;
    let var_interaction = if with_interaction { ((ms_interaction - ms_residual) / repeatsf).max(0.0) } else { 0.0 };
    let var_reproducibility = ((ms_person - ms_error) / (partsf * repeatsf)).max(0.0);
    let var_part = ((ms_part - ms_error) / (personsf * repeatsf)).max(0.0);
    let var_grr = var_repeatability + var_reproducibility + var_interaction;
    let var_total = var_part + var_grr;
    Ok(GageRr {
        n,
        parts,
        persons,
        with_interaction,
        var_part,
        var_repeatability,
        var_reproducibility,
        var_interaction,
        var_grr,
        var_total,
        percent_grr: if var_total > 0.0 { (var_grr / var_total).sqrt() * 100.0 } else { 0.0 },
        distinct_categories: (var_grr > 0.0).then(|| (2.0 * var_part / var_grr).sqrt().floor().min(1e6) as u32),
        p_person: (ms_error > 0.0 && df_error > 0)
            .then(|| f_sf(ms_person / ms_error, df_person as f64, df_error as f64)),
    })
}
