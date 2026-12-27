//! Simuliertes Katapult für den Übungsmodus.
//!
//! Die mittlere Weite folgt dem Modell des Python-Pakets `statapult` (Repo PM_QM): Grundweite, Haupteffekte, zwei
//! Krümmungen und sieben Wechselwirkungen, alles in kodierten Einheiten über den ganzen Verstellbereich.
//!
//! Ein Wurf hängt nur von der [`World`], seiner Kennung und der Einstellung ab. Er fällt deshalb auf jedem Laptop einer
//! Gruppe gleich aus, auch wenn zwei Personen dieselbe Nummer simulieren.
//!
//! Das simulierte Katapult hat andere Faktoren als die selbst gebauten. Die App sagt das dazu.

use serde::{Deserialize, Serialize};
use sta_stats::Rng;

/// Streuung von Wurf zu Wurf in cm. Zusammen mit [`MEASURING`] ergibt sich s ≈ 5 cm wie beim Übungskatapult aus den
/// Unterlagen: Bei ±15 cm Toleranz ist der Prozess dann noch nicht fähig, und es bleibt etwas zu verbessern.
const THROWING: f64 = 4.7;
/// Streuung einer einzelnen Messung und Unterschied zwischen den Personen in cm.
const MEASURING: f64 = 1.0;
const PERSONS: f64 = 0.4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Factor {
    PullAngle,
    StopAngle,
    BandPosition,
    CupPosition,
    PivotHeight,
    BallWeight,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct FactorInfo {
    pub factor: Factor,
    pub name: &'static str,
    pub unit: &'static str,
    pub min: f64,
    pub max: f64,
    pub default: f64,
    /// So fein lässt sich der Faktor einstellen.
    pub step: f64,
}

pub const FACTORS: [FactorInfo; 6] = [
    info(Factor::PullAngle, "Abzugswinkel", "Grad", 130.0, 170.0, 150.0, 1.0),
    info(Factor::StopAngle, "Stoppwinkel", "Grad", 70.0, 110.0, 90.0, 1.0),
    info(Factor::BandPosition, "Gummiposition", "cm", 8.0, 18.0, 13.0, 0.5),
    info(Factor::CupPosition, "Becherposition", "cm", 8.0, 22.0, 15.0, 0.5),
    info(Factor::PivotHeight, "Drehpunkthöhe", "cm", 8.0, 18.0, 13.0, 0.5),
    info(Factor::BallWeight, "Ballgewicht", "g", 5.0, 30.0, 10.0, 5.0),
];

const fn info(
    factor: Factor,
    name: &'static str,
    unit: &'static str,
    min: f64,
    max: f64,
    default: f64,
    step: f64,
) -> FactorInfo {
    FactorInfo { factor, name, unit, min, max, default, step }
}

impl Factor {
    pub fn info(self) -> &'static FactorInfo {
        FACTORS.iter().find(|f| f.factor == self).expect("jeder Faktor steht in der Liste")
    }
}

/// Einstellung des Katapults. Was nicht genannt ist, steht auf der Vorgabe.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Settings(pub Vec<(Factor, f64)>);

impl Settings {
    fn get(&self, factor: Factor) -> f64 {
        self.0.iter().find(|(f, _)| *f == factor).map_or(factor.info().default, |(_, v)| *v)
    }

    /// Kodiert über den ganzen Verstellbereich.
    fn coded(&self, factor: Factor) -> f64 {
        let i = factor.info();
        (self.get(factor) - (i.max + i.min) / 2.0) / ((i.max - i.min) / 2.0)
    }

    /// Prüft, ob sich das Katapult so einstellen lässt.
    pub fn check(&self) -> Result<(), String> {
        for (factor, value) in &self.0 {
            let i = factor.info();
            if !(i.min..=i.max).contains(value) {
                return Err(format!("{} geht nur von {} bis {} {}.", i.name, i.min, i.max, i.unit));
            }
        }
        Ok(())
    }
}

const BASE: f64 = 340.0;
const MAIN: [(Factor, f64); 6] = [
    (Factor::PullAngle, 57.0),
    (Factor::StopAngle, 42.0),
    (Factor::BandPosition, 50.0),
    (Factor::CupPosition, 29.0),
    (Factor::PivotHeight, 21.0),
    (Factor::BallWeight, -38.0),
];
const SQUARES: [(Factor, f64); 2] = [(Factor::StopAngle, -17.0), (Factor::CupPosition, -13.0)];
const TOGETHER: [(Factor, Factor, f64); 7] = [
    (Factor::PullAngle, Factor::BandPosition, 10.0),
    (Factor::PullAngle, Factor::StopAngle, 7.0),
    (Factor::StopAngle, Factor::BandPosition, 6.0),
    (Factor::PullAngle, Factor::CupPosition, 5.0),
    (Factor::BandPosition, Factor::CupPosition, 4.0),
    (Factor::StopAngle, Factor::CupPosition, 3.0),
    (Factor::CupPosition, Factor::BallWeight, -4.0),
];

/// Mittlere Weite in cm, ohne Streuung.
pub fn mean_distance(settings: &Settings) -> f64 {
    let x = |f| settings.coded(f);
    let main: f64 = MAIN.iter().map(|(f, a)| a * x(*f)).sum();
    let squares: f64 = SQUARES.iter().map(|(f, q)| q * x(*f).powi(2)).sum();
    let together: f64 = TOGETHER.iter().map(|(f, g, b)| b * x(*f) * x(*g)).sum();
    (BASE + main + squares + together).max(0.0)
}

/// Was in der Übung passiert. Die Kursleitung teilt es zu; die Gruppe erfährt es erst beim Aufdecken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scenario {
    #[default]
    Normal,
    /// Das Gummi lässt nach: Die Weite sinkt mit jedem Wurf einer Reihe.
    FadingRubber,
    /// Nach der halben Reihe wird das Gummi gewechselt: Ab da geht es weiter.
    RubberChange,
    /// Die zweite Person misst systematisch zu weit.
    BiasedPerson,
}

const FADING: f64 = -0.6;
const NEW_RUBBER: f64 = 15.0;
const BIAS: f64 = 5.0;

/// Eine Übung: Vorgabe für den Zufall und Szenario.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct World {
    pub seed: String,
    pub scenario: Scenario,
}

/// Der wievielte Wurf welcher Reihe, etwa Nummer 7 von 24 der Reihe „versuch“.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Throw<'a> {
    pub series: &'a str,
    pub number: u32,
    pub of: u32,
}

impl World {
    fn rng(&self, throw: Throw, purpose: &str) -> Rng {
        Rng::new(&format!("{}\u{1f}{}\u{1f}{}\u{1f}{purpose}", self.seed, throw.series, throw.number))
    }

    /// Wo der Ball wirklich aufkommt, in cm.
    pub fn landing(&self, throw: Throw, settings: &Settings) -> f64 {
        let text = |(f, v): &(Factor, f64)| format!("{f:?}={v:.4};");
        let mut named: Vec<(Factor, f64)> = FACTORS.iter().map(|i| (i.factor, settings.get(i.factor))).collect();
        named.sort_by_key(|(f, _)| *f as u8);
        let mut rng = self.rng(throw, &named.iter().map(text).collect::<String>());
        let shift = match self.scenario {
            Scenario::FadingRubber => FADING * f64::from(throw.number.saturating_sub(1)),
            Scenario::RubberChange if throw.of >= 4 && throw.number > throw.of / 2 => NEW_RUBBER,
            _ => 0.0,
        };
        (mean_distance(settings) + shift + rng.normal(0.0, THROWING)).max(0.0)
    }

    /// Was Person `person` (ab 0) abliest, wenn der Ball bei `landing` aufkam. `reading` zählt Wiederholungen.
    pub fn measure(&self, throw: Throw, landing: f64, person: u32, reading: u32) -> f64 {
        let own = Rng::new(&format!("{}\u{1f}Person {person}", self.seed)).normal(0.0, PERSONS);
        let bias = if self.scenario == Scenario::BiasedPerson && person == 1 { BIAS } else { 0.0 };
        let error = self.rng(throw, &format!("Messung {person}.{reading}")).normal(0.0, MEASURING);
        ((landing + own + bias + error) * 10.0).round() / 10.0
    }
}

/// Die wahren Effekte zwischen zwei Stufen je Faktor, wie sie ein vollständiger Versuch ohne Streuung fände.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Truth {
    pub main: Vec<f64>,
    /// Faktoren (Nummern in der Reihenfolge der Eingabe) und Wechselwirkung, gerechnet wie ein Effekt.
    pub together: Vec<(usize, usize, f64)>,
}

pub fn truth(levels: &[(Factor, f64, f64)], fixed: &Settings) -> Truth {
    let k = levels.len();
    assert!((1..=6).contains(&k), "1 bis 6 Faktoren");
    let corners: Vec<(Vec<f64>, f64)> = (0..1usize << k)
        .map(|c| {
            let signs: Vec<f64> = (0..k).map(|i| if c >> i & 1 == 1 { 1.0 } else { -1.0 }).collect();
            let mut settings: Vec<(Factor, f64)> = levels
                .iter()
                .zip(&signs)
                .map(|((f, low, high), s)| (*f, if *s > 0.0 { *high } else { *low }))
                .collect();
            settings.extend(fixed.0.iter().filter(|(f, _)| levels.iter().all(|(l, ..)| l != f)));
            (signs, mean_distance(&Settings(settings)))
        })
        .collect();
    let half = corners.len() as f64 / 2.0;
    let contrast = |sign: &dyn Fn(&[f64]) -> f64| corners.iter().map(|(s, y)| sign(s) * y).sum::<f64>() / half;
    Truth {
        main: (0..k).map(|i| contrast(&|s| s[i])).collect(),
        together: (0..k)
            .flat_map(|i| (i + 1..k).map(move |j| (i, j)))
            .map(|(i, j)| (i, j, contrast(&|s| s[i] * s[j])))
            .collect(),
    }
}
