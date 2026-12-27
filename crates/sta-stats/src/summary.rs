//! Kennzahlen einer Messreihe.

use serde::Serialize;

use crate::{check, Result};

pub fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len() as f64
}

/// Standardabweichung der Stichprobe (Nenner n − 1). Mit weniger als zwei Werten 0.
pub fn sd(values: &[f64]) -> f64 {
    if values.len() < 2 {
        return 0.0;
    }
    let m = mean(values);
    (values.iter().map(|v| (v - m).powi(2)).sum::<f64>() / (values.len() - 1) as f64).sqrt()
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Summary {
    pub n: usize,
    pub mean: f64,
    pub sd: f64,
    pub min: f64,
    pub max: f64,
    pub range: f64,
    /// Variationskoeffizient in Prozent. Fehlt, wenn der Mittelwert 0 ist.
    pub cv: Option<f64>,
}

pub fn summarize(values: &[f64]) -> Result<Summary> {
    check(values, 1)?;
    let (m, s) = (mean(values), sd(values));
    let min = values.iter().copied().fold(f64::INFINITY, f64::min);
    let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let cv = (m != 0.0).then(|| s / m.abs() * 100.0);
    Ok(Summary { n: values.len(), mean: m, sd: s, min, max, range: max - min, cv })
}
