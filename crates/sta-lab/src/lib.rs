//! Die Arbeitsschritte: was zu werfen ist, was dabei herauskommt und was jede Rolle davon sieht.
//!
//! `sta-core` sagt, wer was darf; hier steht, was fachlich zu tun ist. Alles wird aus dem Projektstand gerechnet und
//! fällt deshalb auf jedem Gerät gleich aus. Bisher gibt es die Kurzübung ([`exercise`]).

mod evaluate;
mod exercise;
mod view;
mod work;

pub use evaluate::{
    evaluate, results, solve, Cell, Check, Choice, EffectLine, Evaluation, Measured, Solved, Verdict, ENGINE,
};
pub use exercise::{planned, throws, Setting, Target, TARGET};
pub use view::*;
pub use work::*;

use sta_core::Error;

pub(crate) fn conflict(text: impl Into<String>) -> Error {
    Error::Conflict(text.into())
}

pub(crate) fn invalid(text: impl Into<String>) -> Error {
    Error::Invalid(text.into())
}
