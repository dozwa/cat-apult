//! Rechenkern von SetpointCatapult: reine Rechnungen ohne Dateien, Netz und Oberfläche.
//!
//! Portiert aus `helper.py` des früheren DMAIC-Notebooks (Repo PM_QM, `02_Katapult-Versuch`) und dagegen geprüft
//! (`tests/reference.rs`). Wo der Kern bewusst anders rechnet, steht es im README dieser Crate.
//!
//! Weiten sind hier Zentimeter als `f64`. Im Protokoll stehen ganze Zahlen; umgerechnet wird in `sta-core`.

mod design;
mod dist;
mod lin;
mod model;
mod msa;
mod process;
mod rng;
mod shapiro;
mod summary;

pub use design::{generate, Alias, Design, DesignSpec, Fraction, Run};
pub use dist::{normal_quantile, normal_sf, t_quantile};
pub use model::{
    prune, Coefficient, Effect, FitOptions, LackOfFit, Model, Observation, Prediction, Press, PruneStep, Solution, Term,
};
pub use msa::{gage_rr, type1, GageRr, Reading, Type1};
pub use process::{
    capability, confirmation, control_chart, probability_plot, Capability, Confirmation, ControlChart, ProbabilityPlot,
};
pub use rng::Rng;
pub use shapiro::{shapiro_wilk, ShapiroWilk};
pub use summary::{mean, sd, summarize, Summary};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("Zu wenige Werte: mindestens {needed} nötig, {found} vorhanden.")]
    TooFew { needed: usize, found: usize },
    #[error("{0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn invalid<T>(message: impl Into<String>) -> Result<T> {
    Err(Error::Invalid(message.into()))
}

/// Alle Werte müssen endlich sein, und es müssen genug sein.
pub(crate) fn check(values: &[f64], needed: usize) -> Result<()> {
    if values.len() < needed {
        return Err(Error::TooFew { needed, found: values.len() });
    }
    if values.iter().any(|v| !v.is_finite()) {
        return invalid("Ein Wert ist keine Zahl.");
    }
    Ok(())
}
