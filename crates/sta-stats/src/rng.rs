//! Zufall, der überall gleich ausfällt.
//!
//! Dieselbe Vorgabe ergibt auf jedem Rechner und in jeder Version dieselbe Folge: Die ausgeloste Reihenfolge der Würfe
//! und die simulierten Weiten müssen auf allen Laptops einer Gruppe übereinstimmen. Deshalb kein fremder Generator,
//! dessen Folge sich mit einer neuen Version ändern könnte, sondern SHA-256 über Vorgabe und Zähler.

use sha2::{Digest, Sha256};

use crate::dist::normal_quantile;

pub struct Rng {
    seed: [u8; 32],
    counter: u64,
}

impl Rng {
    pub fn new(seed: &str) -> Rng {
        Rng { seed: Sha256::digest(seed.as_bytes()).into(), counter: 0 }
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut hash = Sha256::new();
        hash.update(self.seed);
        hash.update(self.counter.to_be_bytes());
        self.counter += 1;
        let digest: [u8; 32] = hash.finalize().into();
        u64::from_be_bytes(digest[..8].try_into().expect("8 von 32 Bytes"))
    }

    /// Gleichverteilt auf `0..n`, ohne Schlagseite.
    pub fn below(&mut self, n: usize) -> usize {
        assert!(n > 0, "below(0)");
        let n = n as u64;
        let limit = u64::MAX - u64::MAX % n;
        loop {
            let value = self.next_u64();
            if value < limit {
                return (value % n) as usize;
            }
        }
    }

    /// Gleichverteilt im offenen Intervall (0, 1).
    pub fn uniform(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    }

    pub fn normal(&mut self, mean: f64, sd: f64) -> f64 {
        mean + sd * normal_quantile(self.uniform())
    }

    /// Mischt nach Fisher und Yates.
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = self.below(i + 1);
            items.swap(i, j);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nachgerechnet mit `hashlib` in Python. Ändert sich dieser Wert, zeigen alte Projekte eine andere Reihenfolge der Würfe.
    #[test]
    fn the_sequence_never_changes() {
        let mut rng = Rng::new("Statapult");
        let first: Vec<u64> = (0..3).map(|_| rng.next_u64()).collect();
        assert_eq!(first, FIRST);
        let mut order: Vec<u32> = (1..=8).collect();
        Rng::new("Reihenfolge").shuffle(&mut order);
        assert_eq!(order, ORDER);
    }
    const FIRST: [u64; 3] = [4622310733765727636, 3557389623746907251, 8796148245696191625];
    const ORDER: [u32; 8] = [5, 4, 7, 2, 1, 6, 8, 3];

    #[test]
    fn normal_values_have_the_asked_spread() {
        let mut rng = Rng::new("Streuung");
        let values: Vec<f64> = (0..20_000).map(|_| rng.normal(300.0, 5.0)).collect();
        assert!((crate::mean(&values) - 300.0).abs() < 0.15);
        assert!((crate::sd(&values) - 5.0).abs() < 0.1);
    }

    #[test]
    fn below_reaches_every_value_evenly() {
        let mut rng = Rng::new("Würfel");
        let mut counts = [0; 6];
        (0..12_000).for_each(|_| counts[rng.below(6)] += 1);
        assert!(counts.iter().all(|c| (1800..2200).contains(c)), "{counts:?}");
    }
}
