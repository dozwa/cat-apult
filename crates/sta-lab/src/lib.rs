//! Die Arbeitsschritte: was einzustellen und zu werfen ist, was dabei herauskommt und was jede Rolle davon sieht.
//!
//! `sta-core` sagt, wer was darf; hier steht, was fachlich zu tun ist. Alles wird aus dem Projektstand gerechnet und
//! fällt deshalb auf jedem Gerät gleich aus.

mod evaluate;
mod export;
mod judge;
mod setup;
mod view;
mod work;

pub use evaluate::{
    evaluate, results, solve, suggestions, Cell, Check, Coefficient, EffectLine, Evaluation, Measured, PersonLine,
    Residual, Series, Side, Solved, Suggestion, Truth, ENGINE,
};
pub use export::{export, File};
pub use judge::{question, Choice, Question, Verdict};
pub use setup::{factors, slots, target, throws, try_out, FactorSpec, Setting, Target};
pub use view::*;
pub use work::*;

use sta_core::Error;

pub(crate) fn conflict(text: impl Into<String>) -> Error {
    Error::Conflict(text.into())
}

pub(crate) fn invalid(text: impl Into<String>) -> Error {
    Error::Invalid(text.into())
}
