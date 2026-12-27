//! Kleinste Quadrate über eine QR-Zerlegung (Gram-Schmidt mit zweitem Durchgang).
//!
//! Spalten, die sich aus früheren ergeben, fallen weg und werden gemeldet. Bei Teilplänen sind das die Wechselwirkungen,
//! die sich nicht von anderen Effekten trennen lassen.

/// Unter diesem Anteil der ursprünglichen Länge gilt eine Spalte als abhängig.
const DEPENDENT: f64 = 1e-9;

pub(crate) struct Qr {
    q: Vec<Vec<f64>>,
    /// `r[i][j]` für `i ≤ j`, beide zählen die behaltenen Spalten.
    r: Vec<Vec<f64>>,
    /// Nummern der behaltenen Spalten.
    pub kept: Vec<usize>,
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

impl Qr {
    pub fn new(columns: &[Vec<f64>]) -> Qr {
        let mut q: Vec<Vec<f64>> = Vec::new();
        let mut by_column: Vec<Vec<f64>> = Vec::new();
        let mut kept = Vec::new();
        for (index, column) in columns.iter().enumerate() {
            let length = dot(column, column).sqrt();
            let mut rest = column.clone();
            let mut coefficients = vec![0.0; q.len()];
            for _ in 0..2 {
                for (c, basis) in coefficients.iter_mut().zip(&q) {
                    let part = dot(basis, &rest);
                    *c += part;
                    rest.iter_mut().zip(basis).for_each(|(x, b)| *x -= part * b);
                }
            }
            let left = dot(&rest, &rest).sqrt();
            if length == 0.0 || left <= DEPENDENT * length {
                continue;
            }
            rest.iter_mut().for_each(|x| *x /= left);
            coefficients.push(left);
            q.push(rest);
            by_column.push(coefficients);
            kept.push(index);
        }
        let n = kept.len();
        let r = (0..n).map(|i| (0..n).map(|j| if i <= j { by_column[j][i] } else { 0.0 }).collect()).collect();
        Qr { q, r, kept }
    }

    pub fn rank(&self) -> usize {
        self.kept.len()
    }

    /// Koeffizienten der behaltenen Spalten.
    pub fn solve(&self, y: &[f64]) -> Vec<f64> {
        let mut rest = y.to_vec();
        let mut target = vec![0.0; self.rank()];
        for _ in 0..2 {
            for (t, basis) in target.iter_mut().zip(&self.q) {
                let part = dot(basis, &rest);
                *t += part;
                rest.iter_mut().zip(basis).for_each(|(x, b)| *x -= part * b);
            }
        }
        for i in (0..self.rank()).rev() {
            for j in i + 1..self.rank() {
                target[i] -= self.r[i][j] * target[j];
            }
            target[i] /= self.r[i][i];
        }
        target
    }

    /// Was von `y` übrig bleibt, wenn der Raum der Spalten abgezogen ist.
    pub fn residuals(&self, y: &[f64]) -> Vec<f64> {
        let mut rest = y.to_vec();
        for _ in 0..2 {
            for basis in &self.q {
                let part = dot(basis, &rest);
                rest.iter_mut().zip(basis).for_each(|(x, b)| *x -= part * b);
            }
        }
        rest
    }

    /// Diagonale der Hut-Matrix: wie stark jeder Punkt seine eigene Vorhersage bestimmt.
    pub fn leverage(&self) -> Vec<f64> {
        let n = self.q.first().map_or(0, Vec::len);
        (0..n).map(|i| self.q.iter().map(|basis| basis[i] * basis[i]).sum()).collect()
    }

    /// `x · (XᵀX)⁻¹ · x` für eine Zeile über die behaltenen Spalten: |R⁻ᵀx|².
    pub fn quadratic(&self, x: &[f64]) -> f64 {
        let mut z = vec![0.0; self.rank()];
        for i in 0..self.rank() {
            let known: f64 = (0..i).map(|j| self.r[j][i] * z[j]).sum();
            z[i] = (x[i] - known) / self.r[i][i];
        }
        dot(&z, &z)
    }
}

/// Quadratsumme der Reste nach Anpassung an die Spalten, dazu ihr Rang.
pub(crate) fn rss(columns: &[Vec<f64>], y: &[f64]) -> (f64, usize) {
    let qr = Qr::new(columns);
    let rest = qr.residuals(y);
    (dot(&rest, &rest), qr.rank())
}
