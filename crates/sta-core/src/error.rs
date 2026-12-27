/// Fehler mit deutschem Text für die Oberfläche.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    Forbidden(String),
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    Conflict(String),
    /// Verändert, falsch signiert oder nicht zu öffnen.
    #[error("{0}")]
    Integrity(String),
    /// Es fehlt noch etwas, das nachkommen kann, zum Beispiel eine neuere Fassung des Kursdokuments.
    #[error("{0}")]
    Waiting(String),
    /// Stammt aus einer neueren Fassung der App.
    #[error("Dieser Eintrag stammt aus einer neueren Fassung der App. Bitte aktualisieren.")]
    Newer,
    #[error("Datenbankfehler: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("Ungültiges JSON: {0}")]
    Json(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn invalid(message: impl Into<String>) -> Error {
    Error::Invalid(message.into())
}

pub(crate) fn forbidden(message: impl Into<String>) -> Error {
    Error::Forbidden(message.into())
}

pub(crate) fn not_found(message: impl Into<String>) -> Error {
    Error::NotFound(message.into())
}

pub(crate) fn conflict(message: impl Into<String>) -> Error {
    Error::Conflict(message.into())
}

pub(crate) fn integrity(message: impl Into<String>) -> Error {
    Error::Integrity(message.into())
}
