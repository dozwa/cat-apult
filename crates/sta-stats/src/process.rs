//! Regelkarte, Prozessfähigkeit, Wahrscheinlichkeitsnetz und Bestätigung.

use serde::Serialize;

use crate::dist::normal_quantile;
use crate::model::Prediction;
use crate::{check, invalid, mean, sd, Result};

/// I-MR-Karte: Einzelwerte und gleitende Spannweiten in der Reihenfolge der Würfe.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ControlChart {
    pub center: f64,
    pub moving_ranges: Vec<f64>,
    pub mean_range: f64,
    pub upper: f64,
    pub lower: f64,
    pub range_upper: f64,
    /// Nummern (ab 0) der Werte außerhalb der Eingriffsgrenzen.
    pub outside: Vec<usize>,
    /// Nummern der Spannweiten über ihrer Grenze; Nummer i steht zwischen Wert i und i + 1.
    pub ranges_outside: Vec<usize>,
    /// Nummern der Werte, mit denen mindestens acht in Folge auf einer Seite der Mitte liegen.
    pub runs: Vec<usize>,
    pub stable: bool,
}

/// 3 / d₂ und D₄ für Spannweiten aus zwei Werten, gerundet wie in den Lehrunterlagen.
const LIMIT: f64 = 2.66;
const RANGE_LIMIT: f64 = 3.267;
const RUN: usize = 8;

/// Grenzen aus den ersten `base` Werten (alle, wenn `None`); geprüft werden alle Werte.
pub fn control_chart(values: &[f64], base: Option<usize>) -> Result<ControlChart> {
    check(values, 2)?;
    let base = base.unwrap_or(values.len());
    if base < 2 || base > values.len() {
        return invalid("Die Grenzen brauchen mindestens zwei Werte aus der Reihe.");
    }
    let moving_ranges: Vec<f64> = values.windows(2).map(|w| (w[1] - w[0]).abs()).collect();
    let center = mean(&values[..base]);
    let mean_range = mean(&moving_ranges[..base - 1]);
    let (upper, lower) = (center + LIMIT * mean_range, center - LIMIT * mean_range);
    let range_upper = RANGE_LIMIT * mean_range;
    let numbers = |test: &dyn Fn(f64) -> bool, of: &[f64]| -> Vec<usize> {
        of.iter().enumerate().filter(|(_, v)| test(**v)).map(|(i, _)| i).collect()
    };
    let outside = numbers(&|v| v > upper || v < lower, values);
    let ranges_outside = numbers(&|v| v > range_upper, &moving_ranges);

    let mut runs = Vec::new();
    let (mut side, mut length) = (0i8, 0usize);
    for (i, v) in values.iter().enumerate() {
        let now = if *v > center { 1 } else { -i8::from(*v < center) };
        length = if now != 0 && now == side { length + 1 } else { usize::from(now != 0) };
        side = now;
        if length >= RUN {
            runs.push(i);
        }
    }
    let stable = outside.is_empty() && ranges_outside.is_empty() && runs.is_empty();
    Ok(ControlChart {
        center,
        moving_ranges,
        mean_range,
        upper,
        lower,
        range_upper,
        outside,
        ranges_outside,
        runs,
        stable,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Capability {
    pub n: usize,
    pub mean: f64,
    pub sd: f64,
    pub lower: f64,
    pub upper: f64,
    pub cp: f64,
    pub cpk: f64,
    /// Würfe innerhalb der Toleranz.
    pub inside: usize,
}

pub fn capability(values: &[f64], lower: f64, upper: f64) -> Result<Capability> {
    check(values, 2)?;
    check(&[lower, upper], 2)?;
    if lower >= upper {
        return invalid("Die untere Toleranzgrenze muss unter der oberen liegen.");
    }
    let (m, s) = (mean(values), sd(values));
    if s == 0.0 {
        return invalid("Alle Werte sind gleich, die Fähigkeit lässt sich nicht berechnen.");
    }
    Ok(Capability {
        n: values.len(),
        mean: m,
        sd: s,
        lower,
        upper,
        cp: (upper - lower) / (6.0 * s),
        cpk: (upper - m).min(m - lower) / (3.0 * s),
        inside: values.iter().filter(|v| (lower..=upper).contains(*v)).count(),
    })
}

/// Punkte des Wahrscheinlichkeitsnetzes (Q-Q-Plot) mit Ausgleichsgerade.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProbabilityPlot {
    /// Quantil der Normalverteilung und Wert, aufsteigend.
    pub points: Vec<(f64, f64)>,
    pub slope: f64,
    pub intercept: f64,
}

pub fn probability_plot(values: &[f64]) -> Result<ProbabilityPlot> {
    check(values, 3)?;
    let n = values.len() as f64;
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let last = 0.5f64.powf(1.0 / n);
    let points: Vec<(f64, f64)> = sorted
        .iter()
        .enumerate()
        .map(|(i, v)| {
            // Mediane der Ränge nach Filliben.
            let p = match i {
                0 => 1.0 - last,
                i if i + 1 == sorted.len() => last,
                i => (i as f64 + 1.0 - 0.3175) / (n + 0.365),
            };
            (normal_quantile(p), *v)
        })
        .collect();
    let (mx, my) = (points.iter().map(|p| p.0).sum::<f64>() / n, mean(&sorted));
    let sxx: f64 = points.iter().map(|p| (p.0 - mx).powi(2)).sum();
    let sxy: f64 = points.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
    let slope = sxy / sxx;
    Ok(ProbabilityPlot { points, slope, intercept: my - slope * mx })
}

/// Bestätigungswürfe gegen die Vorhersage des Modells.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Confirmation {
    pub n: usize,
    pub mean: f64,
    pub sd: f64,
    /// In diesem Bereich liegt der Mittelwert der Würfe bei richtigem Modell in 95 % der Fälle.
    pub mean_low: f64,
    pub mean_high: f64,
    pub mean_fits: bool,
    /// Würfe im Bereich, den das Modell für einzelne Würfe vorhersagt.
    pub inside_prediction: usize,
    pub inside_tolerance: usize,
}

pub fn confirmation(values: &[f64], prediction: &Prediction, target: f64, tolerance: f64) -> Result<Confirmation> {
    check(values, 1)?;
    let m = mean(values);
    let (mean_low, mean_high) = prediction.interval_for_mean_of(values.len());
    Ok(Confirmation {
        n: values.len(),
        mean: m,
        sd: sd(values),
        mean_low,
        mean_high,
        mean_fits: (mean_low..=mean_high).contains(&m),
        inside_prediction: values.iter().filter(|v| (prediction.pi_low..=prediction.pi_high).contains(*v)).count(),
        inside_tolerance: values.iter().filter(|v| (*v - target).abs() <= tolerance + 1e-9).count(),
    })
}
