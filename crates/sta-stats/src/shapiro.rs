//! Shapiro-Wilk-Test auf Normalverteilung nach Royston (1995), Algorithmus AS R94, wie in R und SciPy.

use serde::Serialize;

use crate::dist::{normal_quantile, normal_sf};
use crate::{check, invalid, mean, Result};

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct ShapiroWilk {
    pub w: f64,
    pub p: f64,
}

/// `c[0] + c[1]·x + c[2]·x² + …`
fn poly(c: &[f64], x: f64) -> f64 {
    c.iter().rev().fold(0.0, |sum, c| sum * x + c)
}

/// 3 bis 5000 Werte. Unter etwa 8 Werten erkennt der Test kaum etwas; ob das Ergebnis dann gezeigt wird,
/// entscheidet der Aufrufer.
pub fn shapiro_wilk(values: &[f64]) -> Result<ShapiroWilk> {
    check(values, 3)?;
    let n = values.len();
    if n > 5000 {
        return invalid("Der Shapiro-Wilk-Test gilt bis 5000 Werte.");
    }
    let mut x = values.to_vec();
    x.sort_by(f64::total_cmp);
    if x[n - 1] - x[0] <= 1e-12 * x[n - 1].abs().max(1.0) {
        return invalid("Alle Werte sind gleich, der Test ist nicht möglich.");
    }

    let nf = n as f64;
    let half = n / 2;
    let mut a = vec![0.0; half];
    if n == 3 {
        a[0] = 0.5f64.sqrt();
    } else {
        let m: Vec<f64> = (1..=half).map(|i| normal_quantile((i as f64 - 0.375) / (nf + 0.25))).collect();
        let sum = 2.0 * m.iter().map(|v| v * v).sum::<f64>();
        let root = sum.sqrt();
        let rsn = 1.0 / nf.sqrt();
        let a1 = poly(&[0.0, 0.221157, -0.147981, -2.07119, 4.434685, -2.706056], rsn) - m[0] / root;
        let (from, scale) = if n > 5 {
            let a2 = poly(&[0.0, 0.042981, -0.293762, -1.752461, 5.682633, -3.582633], rsn) - m[1] / root;
            a[1] = a2;
            let rest = sum - 2.0 * m[0] * m[0] - 2.0 * m[1] * m[1];
            (2, (rest / (1.0 - 2.0 * a1 * a1 - 2.0 * a2 * a2)).sqrt())
        } else {
            (1, ((sum - 2.0 * m[0] * m[0]) / (1.0 - 2.0 * a1 * a1)).sqrt())
        };
        a[0] = a1;
        for i in from..half {
            a[i] = -m[i] / scale;
        }
    }

    let center = mean(&x);
    let ss: f64 = x.iter().map(|v| (v - center).powi(2)).sum();
    let b: f64 = a.iter().enumerate().map(|(i, a)| a * (x[n - 1 - i] - x[i])).sum();
    let w = (b * b / ss).min(1.0);

    if n == 3 {
        let p = 6.0 / std::f64::consts::PI * (w.sqrt().asin() - 0.75f64.sqrt().asin());
        return Ok(ShapiroWilk { w, p: p.clamp(0.0, 1.0) });
    }
    let y = (1.0 - w).ln();
    let z = if n <= 11 {
        let gamma = poly(&[-2.273, 0.459], nf);
        if y >= gamma {
            return Ok(ShapiroWilk { w, p: 1e-99 });
        }
        let center = poly(&[0.544, -0.39978, 0.025054, -6.714e-4], nf);
        let spread = poly(&[1.3822, -0.77857, 0.062767, -0.0020322], nf).exp();
        (-(gamma - y).ln() - center) / spread
    } else {
        let log = nf.ln();
        let center = poly(&[-1.5861, -0.31082, -0.083751, 0.0038915], log);
        let spread = poly(&[-0.4803, -0.082676, 0.0030302], log).exp();
        (y - center) / spread
    };
    Ok(ShapiroWilk { w, p: normal_sf(z) })
}
