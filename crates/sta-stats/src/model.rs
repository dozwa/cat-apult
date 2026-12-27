//! Regressionsmodell zu einem zweistufigen Versuchsplan.
//!
//! Gerechnet wird mit kodierten Stufen (−1 tief, +1 hoch). Ein Koeffizient ist deshalb der **halbe** Effekt von tief
//! nach hoch; [`Model::effects`] nennt den ganzen.

use serde::{Deserialize, Serialize};

use crate::dist::{f_sf, t_quantile, t_two_sided};
use crate::lin::Qr;
use crate::{check, invalid, mean, Result};

/// Krümmung und Quadrate bleiben ab dieser Irrtumswahrscheinlichkeit weg.
const ALPHA_CURVATURE: f64 = 0.10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "of")]
pub enum Term {
    Mean,
    /// Unterschied zwischen den Blöcken; bleibt immer im Modell, wenn der Plan Blöcke hat.
    Block,
    Factor(usize),
    Interaction(usize, usize),
    /// Quadrat eines Faktors; nur schätzbar, wenn er als einziger eine Mitte hat.
    Square(usize),
    /// Gemeinsame Krümmung aller Faktoren mit Mitte. Welcher Faktor sie verursacht, lässt dieser Plan offen.
    Curvature,
}

impl Term {
    fn contains(self, factor: usize) -> bool {
        matches!(self, Term::Interaction(a, b) if a == factor || b == factor)
    }
}

/// Ein ausgewerteter Wurf.
#[derive(Debug, Clone, PartialEq)]
pub struct Observation {
    pub coded: Vec<f64>,
    pub block: u8,
    pub y: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FitOptions {
    pub interactions: bool,
    /// Prüft Krümmung, wenn mindestens zwei Würfe in der Mitte liegen.
    pub curvature: bool,
}

impl Default for FitOptions {
    fn default() -> Self {
        FitOptions { interactions: true, curvature: true }
    }
}

/// Standardfehler, t und p fehlen, wenn keine Freiheitsgrade für den Fehler übrig sind.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Coefficient {
    pub term: Term,
    pub value: f64,
    pub se: Option<f64>,
    pub t: Option<f64>,
    pub p: Option<f64>,
}

/// Änderung der Weite, wenn der Faktor von tief nach hoch geht.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Effect {
    pub term: Term,
    pub effect: f64,
    pub p: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct Model {
    factors: usize,
    /// Faktoren mit Mittelstufe in den Daten.
    centered: Vec<usize>,
    data: Vec<Observation>,
    terms: Vec<Term>,
    qr: Qr2,
    pub coefficients: Vec<Coefficient>,
    /// Effekte, die sich in diesen Daten nicht von anderen trennen lassen und deshalb fehlen.
    pub inseparable: Vec<Term>,
    pub fitted: Vec<f64>,
    pub residuals: Vec<f64>,
    pub df_residual: usize,
    /// Reststreuung.
    pub sigma: Option<f64>,
    pub r2: f64,
    pub r2_adjusted: Option<f64>,
    /// p-Wert der Krümmung, wenn sie geprüft wurde.
    pub p_curvature: Option<f64>,
}

/// Geteilt, damit ein Modell sich billig kopieren und zwischen Threads reichen lässt.
type Qr2 = std::sync::Arc<Qr>;

impl std::fmt::Debug for Qr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Qr(Rang {})", self.rank())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Prediction {
    pub value: f64,
    /// 95-%-Bereich für den wahren Mittelwert an dieser Einstellung.
    pub ci_low: f64,
    pub ci_high: f64,
    /// 95-%-Bereich für einen einzelnen neuen Wurf.
    pub pi_low: f64,
    pub pi_high: f64,
    #[serde(skip)]
    t: f64,
    #[serde(skip)]
    sigma: f64,
    #[serde(skip)]
    leverage: f64,
}

impl Prediction {
    /// 95-%-Bereich für den Mittelwert aus `n` neuen Würfen. Er liegt zwischen den beiden anderen: Auch der
    /// Mittelwert einiger Würfe streut noch um den wahren.
    pub fn interval_for_mean_of(&self, n: usize) -> (f64, f64) {
        let half = self.t * self.sigma * (self.leverage + 1.0 / n.max(1) as f64).sqrt();
        (self.value - half, self.value + half)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Press {
    pub press: f64,
    /// Wie gut das Modell Würfe vorhersagt, die es nicht kennt.
    pub r2_predicted: f64,
    /// Würfe, die das Modell zwangsläufig genau trifft und die deshalb nicht zählen.
    pub skipped: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LackOfFit {
    pub ss_pure: f64,
    pub df_pure: usize,
    pub ss_lack: f64,
    pub df_lack: usize,
    pub f: f64,
    pub p: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case", tag = "step")]
pub enum PruneStep {
    Removed {
        term: Term,
        p: f64,
    },
    /// Bleibt, weil eine bedeutsame Wechselwirkung den Faktor enthält.
    Protected {
        term: Term,
        p: f64,
        by: Term,
    },
}

/// Einstellung eines Faktors, mit der das Modell die Zielweite trifft.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Solution {
    /// Kodierte Stufe im getesteten Bereich; fehlt, wenn das Ziel so nicht erreichbar ist.
    pub coded: Option<f64>,
    /// Weiten, die sich mit diesem Faktor allein erreichen lassen.
    pub low: f64,
    pub high: f64,
}

impl Model {
    pub fn fit(data: &[Observation], options: FitOptions) -> Result<Model> {
        let y: Vec<f64> = data.iter().map(|o| o.y).collect();
        check(&y, 3)?;
        let factors = data[0].coded.len();
        if factors == 0 || data.iter().any(|o| o.coded.len() != factors) {
            return invalid("Jeder Wurf braucht für jeden Faktor eine Einstellung.");
        }
        if data.iter().flat_map(|o| &o.coded).any(|x| !x.is_finite()) {
            return invalid("Eine Einstellung ist keine Zahl.");
        }
        let centered: Vec<usize> = (0..factors).filter(|i| data.iter().any(|o| o.coded[*i].abs() < 0.5)).collect();
        let in_center = |o: &Observation| !centered.is_empty() && centered.iter().all(|i| o.coded[*i].abs() < 0.5);

        let mut terms = vec![Term::Mean];
        if data.iter().any(|o| o.block != data[0].block) {
            terms.push(Term::Block);
        }
        terms.extend((0..factors).map(Term::Factor));
        let interactions: Vec<Term> = if options.interactions {
            (0..factors).flat_map(|i| (i + 1..factors).map(move |j| Term::Interaction(i, j))).collect()
        } else {
            Vec::new()
        };
        let linear: Vec<Term> = terms.iter().chain(&interactions).copied().collect();
        let mut model = Model::with_terms(data.to_vec(), &centered, linear);

        if options.curvature && data.iter().filter(|o| in_center(o)).count() >= 2 {
            // Alle Quadrate haben dieselbe Spalte (Ecke 1, Mitte 0): Mit mehreren Faktoren mit Mitte ist nur eine
            // gemeinsame Krümmung schätzbar.
            let term = if let [only] = centered[..] { Term::Square(only) } else { Term::Curvature };
            terms.push(term);
            terms.extend(interactions);
            let curved = Model::with_terms(data.to_vec(), &centered, terms);
            let p = curved.coefficient(term).and_then(|c| c.p);
            if p.is_some_and(|p| p < ALPHA_CURVATURE) {
                model = curved;
            }
            model.p_curvature = p;
        }
        Ok(model)
    }

    fn with_terms(data: Vec<Observation>, centered: &[usize], wanted: Vec<Term>) -> Model {
        let columns: Vec<Vec<f64>> = wanted
            .iter()
            .map(|term| data.iter().map(|o| cell(*term, &o.coded, block_code(o.block), centered)).collect())
            .collect();
        let y: Vec<f64> = data.iter().map(|o| o.y).collect();
        let qr = Qr::new(&columns);
        let terms: Vec<Term> = qr.kept.iter().map(|i| wanted[*i]).collect();
        let inseparable = wanted.iter().filter(|t| !terms.contains(t)).copied().collect();
        let beta = qr.solve(&y);
        let residuals = qr.residuals(&y);
        let fitted: Vec<f64> = y.iter().zip(&residuals).map(|(y, r)| y - r).collect();

        let n = y.len();
        let df_residual = n - qr.rank();
        let ss_residual: f64 = residuals.iter().map(|r| r * r).sum();
        let center = mean(&y);
        let ss_total: f64 = y.iter().map(|v| (v - center).powi(2)).sum();
        let sigma = (df_residual > 0).then(|| (ss_residual / df_residual as f64).sqrt());
        let r2 = if ss_total > 0.0 { 1.0 - ss_residual / ss_total } else { 0.0 };
        let r2_adjusted = (df_residual > 0).then_some(1.0 - (1.0 - r2) * (n as f64 - 1.0) / df_residual as f64);
        let coefficients = terms
            .iter()
            .enumerate()
            .map(|(i, term)| {
                let mut unit = vec![0.0; terms.len()];
                unit[i] = 1.0;
                let se = sigma.map(|s| s * qr.quadratic(&unit).sqrt());
                let t = se.filter(|se| *se > 0.0).map(|se| beta[i] / se);
                Coefficient { term: *term, value: beta[i], se, t, p: t.map(|t| t_two_sided(t, df_residual as f64)) }
            })
            .collect();
        Model {
            factors: data[0].coded.len(),
            centered: centered.to_vec(),
            data,
            terms,
            qr: Qr2::new(qr),
            coefficients,
            inseparable,
            fitted,
            residuals,
            df_residual,
            sigma,
            r2,
            r2_adjusted,
            p_curvature: None,
        }
    }

    pub fn coefficient(&self, term: Term) -> Option<&Coefficient> {
        self.coefficients.iter().find(|c| c.term == term)
    }

    pub fn factors(&self) -> usize {
        self.factors
    }

    /// Effekte von tief nach hoch, der größte zuerst.
    pub fn effects(&self) -> Vec<Effect> {
        let mut effects: Vec<Effect> = self
            .coefficients
            .iter()
            .filter(|c| matches!(c.term, Term::Factor(_) | Term::Interaction(..)))
            .map(|c| Effect { term: c.term, effect: 2.0 * c.value, p: c.p })
            .collect();
        effects.sort_by(|a, b| b.effect.abs().total_cmp(&a.effect.abs()));
        effects
    }

    /// Mittlere Weite laut Modell, im Mittel über die Blöcke.
    pub fn value_at(&self, coded: &[f64]) -> f64 {
        assert_eq!(coded.len(), self.factors, "eine Stufe je Faktor");
        self.coefficients.iter().map(|c| c.value * cell(c.term, coded, 0.0, &self.centered)).sum()
    }

    /// Vorhersage mit Bereichen. Ohne Freiheitsgrade für den Fehler gibt es keine.
    pub fn predict(&self, coded: &[f64]) -> Result<Prediction> {
        if coded.len() != self.factors || coded.iter().any(|x| !x.is_finite()) {
            return invalid("Die Vorhersage braucht für jeden Faktor eine Einstellung.");
        }
        let Some(sigma) = self.sigma else {
            return invalid("Für eine Vorhersage mit Bereich fehlen Wiederholungen.");
        };
        let row: Vec<f64> = self.terms.iter().map(|t| cell(*t, coded, 0.0, &self.centered)).collect();
        let leverage = self.qr.quadratic(&row);
        let t = t_quantile(0.975, self.df_residual as f64);
        let value = self.value_at(coded);
        let (ci, pi) = (t * sigma * leverage.sqrt(), t * sigma * (1.0 + leverage).sqrt());
        Ok(Prediction {
            value,
            ci_low: value - ci,
            ci_high: value + ci,
            pi_low: value - pi,
            pi_high: value + pi,
            t,
            sigma,
            leverage,
        })
    }

    /// R² für unbekannte Würfe: Jeder Wurf wird aus allen anderen vorhergesagt.
    pub fn press(&self) -> Option<Press> {
        let leverage = self.qr.leverage();
        let used: Vec<usize> = (0..self.data.len()).filter(|i| leverage[*i] < 0.9999).collect();
        if used.len() < 2 {
            return None;
        }
        let y: Vec<f64> = used.iter().map(|i| self.data[*i].y).collect();
        let press: f64 = used.iter().map(|i| (self.residuals[*i] / (1.0 - leverage[*i])).powi(2)).sum();
        let center = mean(&y);
        let total: f64 = y.iter().map(|v| (v - center).powi(2)).sum();
        (total > 0.0).then(|| Press { press, r2_predicted: 1.0 - press / total, skipped: self.data.len() - used.len() })
    }

    /// Ob die Abweichungen vom Modell größer sind als die Streuung zwischen gleichen Würfen. Braucht Wiederholungen.
    pub fn lack_of_fit(&self) -> Option<LackOfFit> {
        let mut groups: Vec<(&Observation, Vec<f64>)> = Vec::new();
        for o in &self.data {
            let same =
                |a: &Observation| a.block == o.block && a.coded.iter().zip(&o.coded).all(|(x, y)| (x - y).abs() < 1e-6);
            match groups.iter_mut().find(|(first, _)| same(first)) {
                Some((_, values)) => values.push(o.y),
                None => groups.push((o, vec![o.y])),
            }
        }
        let ss_pure: f64 = groups
            .iter()
            .map(|(_, values)| {
                let m = mean(values);
                values.iter().map(|v| (v - m).powi(2)).sum::<f64>()
            })
            .sum();
        let df_pure = self.data.len() - groups.len();
        let df_lack = self.df_residual.checked_sub(df_pure)?;
        if df_pure == 0 || df_lack == 0 || ss_pure <= 0.0 {
            return None;
        }
        let ss_lack = (self.residuals.iter().map(|r| r * r).sum::<f64>() - ss_pure).max(0.0);
        let f = (ss_lack / df_lack as f64) / (ss_pure / df_pure as f64);
        Some(LackOfFit { ss_pure, df_pure, ss_lack, df_lack, f, p: f_sf(f, df_lack as f64, df_pure as f64) })
    }

    /// Wie stark sich die Schätzungen der Faktoren gegenseitig stören; 1 heißt gar nicht.
    pub fn vif(&self) -> Vec<f64> {
        (0..self.factors)
            .map(|i| {
                let others: Vec<Vec<f64>> = std::iter::once(vec![1.0; self.data.len()])
                    .chain(
                        (0..self.factors).filter(|j| *j != i).map(|j| self.data.iter().map(|o| o.coded[j]).collect()),
                    )
                    .collect();
                let x: Vec<f64> = self.data.iter().map(|o| o.coded[i]).collect();
                let center = mean(&x);
                let total: f64 = x.iter().map(|v| (v - center).powi(2)).sum();
                let (left, _) = crate::lin::rss(&others, &x);
                if left > 1e-12 * total {
                    total / left
                } else {
                    f64::INFINITY
                }
            })
            .collect()
    }

    /// Erwartete Streuung eines Wurfs, wenn sich jeder Faktor nur auf `setting` (kodiert) genau einstellen lässt.
    pub fn spread_at(&self, coded: &[f64], setting: f64) -> Option<f64> {
        let sigma = self.sigma?;
        let from_settings: f64 = (0..self.factors)
            .map(|i| {
                let [_, slope, _] = self.along(coded, i);
                (slope * setting).powi(2)
            })
            .sum();
        Some((from_settings + sigma * sigma).sqrt())
    }

    /// Weite längs eines Faktors um die Stelle `coded`: Wert, Steigung und halbe Krümmung. Das Modell ist je Faktor
    /// höchstens quadratisch, drei Stellen legen es genau fest.
    fn along(&self, coded: &[f64], factor: usize) -> [f64; 3] {
        let at = |step: f64| {
            let mut x = coded.to_vec();
            x[factor] += step;
            self.value_at(&x)
        };
        let (below, here, above) = (at(-1.0), at(0.0), at(1.0));
        [here, (above - below) / 2.0, (above + below) / 2.0 - here]
    }

    /// Sucht für `free` die Stufe, mit der das Modell `target` trifft; die übrigen Faktoren stehen wie in `coded`.
    /// Gesucht wird nur im getesteten Bereich. Gibt es zwei Lösungen, gilt die näher an der Mitte.
    pub fn solve(&self, coded: &[f64], free: usize, target: f64) -> Result<Solution> {
        if coded.len() != self.factors || free >= self.factors {
            return invalid("Diesen Faktor gibt es nicht.");
        }
        if coded.iter().enumerate().any(|(i, x)| i != free && !(-1.0 - 1e-9..=1.0 + 1e-9).contains(x)) {
            return invalid("Eine Einstellung liegt außerhalb des getesteten Bereichs.");
        }
        let mut origin = coded.to_vec();
        origin[free] = 0.0;
        let [c, b, a] = self.along(&origin, free);
        let at = |x: f64| c + b * x + a * x * x;
        let mut ends = vec![at(-1.0), at(1.0)];
        let flat = a.abs() <= 1e-9 * (b.abs() + c.abs()).max(1e-9);
        if !flat && (b / (2.0 * a)).abs() < 1.0 {
            ends.push(at(-b / (2.0 * a)));
        }
        let candidates = if flat {
            if b.abs() < 1e-9 {
                vec![]
            } else {
                vec![(target - c) / b]
            }
        } else {
            let inside = b * b - 4.0 * a * (c - target);
            if inside < 0.0 {
                vec![]
            } else {
                // Ohne Auslöschung, wenn die Krümmung klein gegen die Steigung ist.
                let q = -0.5 * (b + b.signum() * inside.sqrt());
                let mut roots = vec![q / a];
                if q != 0.0 {
                    roots.push((c - target) / q);
                }
                roots
            }
        };
        let coded = candidates
            .into_iter()
            .filter(|x| x.abs() <= 1.0 + 1e-9)
            .min_by(|x, y| x.abs().total_cmp(&y.abs()))
            .map(|x| x.clamp(-1.0, 1.0));
        Ok(Solution {
            coded,
            low: ends.iter().copied().fold(f64::INFINITY, f64::min),
            high: ends.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        })
    }

    /// Kleinste und größte Weite, die das Modell im getesteten Bereich vorhersagt.
    pub fn reach(&self) -> (f64, f64) {
        let extreme = |sign: f64| {
            let mut best = f64::NEG_INFINITY;
            for corner in 0..1usize << self.factors {
                let mut x: Vec<f64> =
                    (0..self.factors).map(|i| if corner >> i & 1 == 1 { 1.0 } else { -1.0 }).collect();
                let mut value = sign * self.value_at(&x);
                // Von jeder Ecke aus Faktor für Faktor verbessern, bis nichts mehr geht.
                for _ in 0..50 {
                    let before = value;
                    for i in 0..self.factors {
                        let mut origin = x.clone();
                        origin[i] = 0.0;
                        let [_, b, a] = self.along(&origin, i);
                        let mut stops = vec![-1.0, 1.0];
                        if a.abs() > 1e-12 && (b / (2.0 * a)).abs() < 1.0 {
                            stops.push(-b / (2.0 * a));
                        }
                        for stop in stops {
                            origin[i] = stop;
                            let now = sign * self.value_at(&origin);
                            if now > value {
                                value = now;
                                x = origin.clone();
                            }
                        }
                    }
                    if value - before <= 1e-9 {
                        break;
                    }
                }
                best = best.max(value);
            }
            sign * best
        };
        (extreme(-1.0), extreme(1.0))
    }

    fn without(&self, term: Term) -> Model {
        let terms = self.terms.iter().filter(|t| **t != term).copied().collect();
        let mut model = Model::with_terms(self.data.clone(), &self.centered, terms);
        model.p_curvature = self.p_curvature;
        model.inseparable = self.inseparable.clone();
        model
    }
}

/// Block 1 zählt −1, Block 2 zählt +1; die Vorhersage nimmt mit 0 die Mitte.
fn block_code(block: u8) -> f64 {
    if block <= 1 {
        -1.0
    } else {
        1.0
    }
}

fn cell(term: Term, coded: &[f64], block: f64, centered: &[usize]) -> f64 {
    match term {
        Term::Mean => 1.0,
        Term::Block => block,
        Term::Factor(i) => coded[i],
        Term::Interaction(i, j) => coded[i] * coded[j],
        Term::Square(i) => coded[i] * coded[i],
        Term::Curvature => centered.iter().map(|i| coded[*i] * coded[*i]).sum::<f64>() / centered.len() as f64,
    }
}

/// Entfernt schrittweise den unbedeutendsten Term, bis alle übrigen unter `alpha` liegen. Ein Faktor bleibt, solange
/// eine bedeutsame Wechselwirkung ihn enthält.
pub fn prune(model: &Model, alpha: f64) -> (Model, Vec<PruneStep>) {
    let mut model = model.clone();
    let mut steps = Vec::new();
    loop {
        let mut weak: Vec<(Term, f64)> = model
            .coefficients
            .iter()
            .filter(|c| !matches!(c.term, Term::Mean | Term::Block))
            .filter_map(|c| c.p.filter(|p| *p > alpha).map(|p| (c.term, p)))
            .collect();
        weak.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut removed = None;
        for (term, p) in weak {
            let protector = match term {
                Term::Factor(i) | Term::Square(i) => model
                    .coefficients
                    .iter()
                    .find(|c| c.term.contains(i) && c.p.is_some_and(|p| p <= alpha))
                    .map(|c| c.term),
                _ => None,
            };
            match protector {
                Some(by) => {
                    let known = |s: &PruneStep| matches!(s, PruneStep::Protected { term: t, .. } if *t == term);
                    if !steps.iter().any(known) {
                        steps.push(PruneStep::Protected { term, p, by });
                    }
                }
                None => {
                    removed = Some((term, p));
                    break;
                }
            }
        }
        let Some((term, p)) = removed else { break };
        steps.push(PruneStep::Removed { term, p });
        model = model.without(term);
    }
    (model, steps)
}
