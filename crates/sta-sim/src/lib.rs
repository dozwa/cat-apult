//! Simuliertes Katapult für den Übungsmodus: das klassische Six-Sigma-Katapult mit seinen fünf Einstellungen.
//!
//! Gerechnet wird die Mechanik: Das Gummi beschleunigt den Arm vom Abzugswinkel bis zum Stoppstift, danach fliegt der
//! Ball mit Luftwiderstand. Die Lage der Bohrungen folgt der üblichen Bauform; Härte des Gummis und Trägheit des Arms
//! sind an veröffentlichten Messwerten eines solchen Katapults angepasst (S. Gordon, Georgia Tech, NDIA 2005: 2³-Plan
//! mit Turmposition 2/3, Stoppposition 4/5 und Abzugswinkel 160/180). Alle Effekte zeigen in dieselbe Richtung und haben
//! dieselbe Größenordnung; der Abzugswinkel wirkt hier nur etwa halb so stark, einzelne Weiten weichen im Mittel um rund
//! 25 cm ab. Ein gebautes Katapult wirft also anders weit.
//!
//! Ein Wurf hängt nur von der [`World`], seiner Kennung und der Einstellung ab. Er fällt deshalb auf jedem Laptop einer
//! Gruppe gleich aus, auch wenn zwei Personen dieselbe Nummer simulieren.

use serde::{Deserialize, Serialize};
use sta_stats::Rng;

/// Streuung von Wurf zu Wurf in cm. Zusammen mit [`MEASURING`] ergibt sich s ≈ 5 cm wie beim Übungskatapult aus den
/// Unterlagen: Bei ±15 cm Toleranz ist der Prozess dann noch nicht fähig, und es bleibt etwas zu verbessern.
const THROWING: f64 = 4.7;
/// Streuung einer einzelnen Messung und Unterschied zwischen den Personen in cm.
const MEASURING: f64 = 1.0;
const PERSONS: f64 = 0.4;

/// Die fünf Einstellungen des Katapults. Positionen sind nummerierte Bohrungen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Factor {
    /// Wie weit der Arm zurückgezogen wird; bei 180 Grad liegt er waagerecht.
    PullAngle,
    /// Welche Bohrung den Arm stoppt. 1 stoppt früh und steil, 6 spät und flach.
    StopPosition,
    /// Über welche Bohrung des Turms das Gummi läuft. 1 ist unten.
    TowerPosition,
    /// Wo das Gummi am Arm hängt. 1 liegt am Drehpunkt.
    HookPosition,
    /// Wo der Becher am Arm sitzt. Haken und Becher teilen sich die sechs Bohrungen.
    CupPosition,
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

pub const FACTORS: [FactorInfo; 5] = [
    info(Factor::PullAngle, "Abzugswinkel", "Grad", 150.0, 180.0, 170.0),
    info(Factor::StopPosition, "Stoppposition", "", 1.0, 6.0, 3.0),
    info(Factor::TowerPosition, "Turmposition", "", 1.0, 4.0, 3.0),
    info(Factor::HookPosition, "Hakenposition", "", 1.0, 5.0, 3.0),
    info(Factor::CupPosition, "Becherposition", "", 2.0, 6.0, 6.0),
];

const fn info(factor: Factor, name: &'static str, unit: &'static str, min: f64, max: f64, default: f64) -> FactorInfo {
    FactorInfo { factor, name, unit, min, max, default, step: 1.0 }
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
    pub fn get(&self, factor: Factor) -> f64 {
        self.0.iter().find(|(f, _)| *f == factor).map_or(factor.info().default, |(_, v)| *v)
    }

    /// Prüft jede Einstellung für sich.
    pub fn check_range(&self) -> Result<(), String> {
        for (factor, value) in &self.0 {
            let i = factor.info();
            if !(i.min..=i.max).contains(value) {
                return Err(format!("{} geht nur von {} bis {} {}.", i.name, i.min, i.max, i.unit).replace(" .", "."));
            }
        }
        Ok(())
    }

    /// Prüft, ob sich das Katapult so einstellen lässt.
    pub fn check(&self) -> Result<(), String> {
        self.check_range()?;
        match self.get(Factor::CupPosition) > self.get(Factor::HookPosition) {
            true => Ok(()),
            false => Err("Der Becher muss weiter außen am Arm sitzen als der Haken.".into()),
        }
    }
}

// Maße in Metern vom Drehpunkt aus, Winkel in Grad wie auf der Skala.
const FIRST_HOLE: f64 = 0.15;
const HOLE_SPACING: f64 = 0.04;
const TOWER: f64 = 0.135;
const FIRST_PIN: f64 = 0.14;
const PIN_SPACING: f64 = 0.03;
/// Knopf am Fuß des Turms, an dem das Gummi endet: waagerecht, senkrecht.
const KNOB: (f64, f64) = (0.18, 0.0);
const FIRST_STOP: f64 = 146.0;
const STOP_SPACING: f64 = 13.0;
/// Vorderste Kante des Bodenbretts; ab hier wird gemessen.
const FRONT: f64 = 0.30;
/// Höhe des Balls über dem Boden, wenn der Arm waagerecht liegt.
const HEIGHT: f64 = 0.06;

/// Gummi (N/m, entspannte Länge in m), Arm (kg·m², Moment des Gewichts in N·m) und Tischtennisball (kg, Widerstand in 1/m).
const STIFFNESS: f64 = 305.2;
const SLACK: f64 = 0.34;
const INERTIA: f64 = 0.040;
const WEIGHT: f64 = 0.25 * GRAVITY * 0.17;
const BALL: f64 = 0.0027;
const DRAG: f64 = 0.1257;
const GRAVITY: f64 = 9.81;

/// Mittlere Weite in cm ab der Vorderkante, ohne Streuung.
pub fn mean_distance(settings: &Settings) -> f64 {
    let pull = settings.get(Factor::PullAngle).to_radians();
    let stop = (FIRST_STOP - STOP_SPACING * (settings.get(Factor::StopPosition) - 1.0)).to_radians();
    let hole = |n: f64| FIRST_HOLE + HOLE_SPACING * (n - 1.0);
    let (hook, cup) = (hole(settings.get(Factor::HookPosition)), hole(settings.get(Factor::CupPosition)));
    let pin = FIRST_PIN + PIN_SPACING * (settings.get(Factor::TowerPosition) - 1.0);
    let band = |arm: f64| {
        let length = (hook * arm.cos() - TOWER).hypot(hook * arm.sin() - pin) + (TOWER - KNOB.0).hypot(pin - KNOB.1);
        STIFFNESS / 2.0 * (length - SLACK).max(0.0).powi(2)
    };
    let energy = band(pull) - band(stop) - WEIGHT * (stop.sin() - pull.sin());
    let speed = cup * (2.0 * energy.max(0.0) / (INERTIA + BALL * cup * cup)).sqrt();
    // Der Ball fliegt senkrecht zum Arm ab.
    let away = stop - std::f64::consts::FRAC_PI_2;
    let reached = flight(speed * away.cos(), speed * away.sin(), HEIGHT + cup * stop.sin());
    (100.0 * (reached + cup * stop.cos() - FRONT)).max(0.0)
}

/// Wie weit ein Ball mit Luftwiderstand waagerecht fliegt, bis er den Boden berührt.
fn flight(mut vx: f64, mut vy: f64, mut y: f64) -> f64 {
    const DT: f64 = 0.001;
    let mut x = 0.0;
    loop {
        let speed = vx.hypot(vy);
        let (ax, ay) = (-DRAG * speed * vx, -GRAVITY - DRAG * speed * vy);
        let (dx, dy) = (vx * DT + ax * DT * DT / 2.0, vy * DT + ay * DT * DT / 2.0);
        if y + dy < 0.0 {
            return x + dx * y / -dy;
        }
        (x, y, vx, vy) = (x + dx, y + dy, vx + ax * DT, vy + ay * DT);
    }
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
    assert!((1..=5).contains(&k), "1 bis 5 Faktoren");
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
