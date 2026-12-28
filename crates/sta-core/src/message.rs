//! Was in einem Umschlag steckt, und die unterschriebenen Aussagen der einzelnen Personen.

use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::canonical::to_canonical;
use crate::error::Result;
use crate::identity::{sha256_hex, PersonId, Signed, Statement};
use crate::log::Entry;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Message {
    /// Einträge eines Projekts. `proof` belegt bei einem neuen Projekt gegenüber der Kursleitung den Kurscode.
    Entries { entries: Vec<Entry>, proof: Option<String> },
    /// Beitritt zu einer Gruppe.
    Join { join: Signed, proof: String },
    /// Datenpaket, Prüfsumme eines Urteils oder das aufgedeckte Urteil.
    Submission { project: Uuid, submission: Signed },
    /// Bitte um fehlende Einträge.
    Need { need: Signed },
    /// Neue Fassung des Kursdokuments.
    Course { course: Signed },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Join {
    pub group: Uuid,
    pub name: String,
}

impl Statement for Join {
    const KIND: &'static str = "join";
}

/// Ein Messwert. `number` zählt Würfe oder Zeilen des Versuchsplans, `reading` mehrere Messungen desselben Wurfs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Row {
    pub number: u32,
    #[serde(default)]
    pub reading: u32,
    /// Weite in Millimetern. Ohne Wert: Fehlwurf, der Ball kam nicht regulär auf. Er zählt als geworfen, geht aber
    /// in keine Rechnung ein; eine Null würde jedes Modell verfälschen.
    pub mm: Option<i64>,
    #[serde(default)]
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Packet {
    pub id: Uuid,
    pub project: Uuid,
    pub step: String,
    pub rows: Vec<Row>,
}

impl Statement for Packet {
    const KIND: &'static str = "packet";
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Commit {
    pub project: Uuid,
    pub judgement: String,
    pub hash: String,
}

impl Statement for Commit {
    const KIND: &'static str = "commit";
}

/// Der Inhalt eines Urteils. Bis zum Aufdecken verlässt er das Gerät nicht.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Disclosure {
    pub project: Uuid,
    pub judgement: String,
    pub choice: String,
    pub reason: String,
    /// Ohne diesen Zufallswert ließe sich das Urteil aus der Prüfsumme erraten: Es gibt nur wenige Antworten.
    pub nonce: String,
}

impl Statement for Disclosure {
    const KIND: &'static str = "disclosure";
}

impl Disclosure {
    pub fn hash(&self, person: &PersonId) -> Result<String> {
        Ok(sha256_hex(to_canonical(&json!({"person": person, "judgement": self}))?.as_bytes()))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Need {
    pub project: Uuid,
    pub lead_seq: u32,
    pub course_seq: u32,
}

impl Statement for Need {
    const KIND: &'static str = "need";
}
