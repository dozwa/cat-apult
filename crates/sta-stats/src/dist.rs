//! Verteilungen: Normal, t und F, soweit der Kern sie braucht.
//!
//! Überschreitungswahrscheinlichkeiten werden direkt über die unvollständige Betafunktion gerechnet und nicht als
//! `1 − Verteilungsfunktion`: Sonst wären kleine p-Werte nur Rundungsfehler.

use statrs::function::beta::beta_reg;
use statrs::function::erf::{erfc, erfc_inv};

/// P(Z > z) für die Standardnormalverteilung.
pub fn normal_sf(z: f64) -> f64 {
    0.5 * erfc(z / std::f64::consts::SQRT_2)
}

/// Quantil der Standardnormalverteilung, `0 < p < 1`.
pub fn normal_quantile(p: f64) -> f64 {
    -std::f64::consts::SQRT_2 * erfc_inv(2.0 * p)
}

/// Zweiseitiger p-Wert P(|T| > |t|).
pub(crate) fn t_two_sided(t: f64, df: f64) -> f64 {
    if !t.is_finite() {
        return if t.is_nan() { f64::NAN } else { 0.0 };
    }
    beta_reg(df / 2.0, 0.5, df / (df + t * t))
}

/// P(F > f).
pub(crate) fn f_sf(f: f64, df1: f64, df2: f64) -> f64 {
    if f <= 0.0 {
        return 1.0;
    }
    if f.is_infinite() {
        return 0.0;
    }
    beta_reg(df2 / 2.0, df1 / 2.0, df2 / (df2 + df1 * f))
}

/// Quantil der t-Verteilung für `0,5 ≤ p < 1`, durch Halbieren bis zur Rechengenauigkeit.
pub fn t_quantile(p: f64, df: f64) -> f64 {
    let tail = 2.0 * (1.0 - p);
    let (mut low, mut high) = (0.0, 1.0);
    while t_two_sided(high, df) > tail {
        low = high;
        high *= 2.0;
    }
    for _ in 0..200 {
        let middle = 0.5 * (low + high);
        if middle <= low || middle >= high {
            break;
        }
        if t_two_sided(middle, df) > tail {
            low = middle;
        } else {
            high = middle;
        }
    }
    0.5 * (low + high)
}
