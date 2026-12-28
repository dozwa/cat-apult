//! Das Protokoll eines Projekts: zwei Ketten unterschriebener Einträge.
//!
//! In die Kette `Lead` schreibt nur die Projektleitung, in die Kette `Course` nur die Kursleitung. Jeder Eintrag
//! nennt die Prüfsumme seines Vorgängers. Ein Eintrag der Projektleitung nennt außerdem, wie viele Einträge der
//! Kursleitung sie beim Schreiben kannte (`seen`). So ergibt sich auf jedem Gerät dieselbe Reihenfolge, egal
//! wann was ankommt.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sta_sim::Scenario;
use uuid::Uuid;

use crate::canonical::to_canonical;
use crate::course::Assignment;
use crate::error::{integrity, Error, Result};
use crate::flow::Stage;
use crate::identity::{now, sha256_hex, Identity, PersonId, Signed};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Chain {
    Lead,
    Course,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Lead,
    Documentation,
    Member,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CourseRef {
    pub id: Uuid,
    pub leader: PersonId,
}

/// Wer beim Aufdecken fehlt, und warum.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skip {
    pub person: PersonId,
    pub reason: String,
}

/// Was aus einem Messwert wird, der schon im Protokoll steht.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Correction {
    Value(i64),
    /// War doch ein Fehlwurf.
    Miss,
    /// Gestrichen; der Wurf wird wiederholt.
    Strike,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Body {
    // Projektleitung
    ProjectCreated {
        group: Uuid,
        group_name: String,
        /// Name der Person, die das Projekt anlegt.
        name: String,
        /// Vorgabe für alles Zufällige: Reihenfolge der Würfe und simulierte Weiten.
        seed: String,
        course: Option<CourseRef>,
        assignment: Assignment,
    },
    MemberAdded {
        join: Signed,
    },
    RoleChanged {
        person: PersonId,
        role: Role,
    },
    MemberRemoved {
        person: PersonId,
    },
    FormSaved {
        step: String,
        values: Value,
    },
    PacketAccepted {
        packet: Signed,
    },
    PacketReturned {
        packet: Uuid,
        person: PersonId,
        note: String,
    },
    RowCorrected {
        step: String,
        number: u32,
        reading: u32,
        to: Correction,
        reason: String,
    },
    AnalysisRun {
        step: String,
        /// Fassung des Rechenkerns.
        engine: String,
        /// Prüfsumme der Eingaben.
        input: String,
        /// Hauptergebnisse in Tausendsteln.
        results: BTreeMap<String, i64>,
    },
    JudgementCommitted {
        commit: Signed,
    },
    JudgementRevealed {
        judgement: String,
        skipped: Vec<Skip>,
    },
    JudgementDisclosed {
        disclosure: Signed,
    },
    StageClosed {
        stage: Stage,
    },
    StageReopened {
        stage: Stage,
        reason: String,
    },
    // Kursleitung
    StageReleased {
        stage: Stage,
    },
    HintSent {
        step: Option<String>,
        text: String,
    },
    ScenarioAssigned {
        scenario: Scenario,
    },
    /// Die neue Projektleitung setzt hinter dem Eintrag `base_seq` fort. Spätere Einträge der alten gelten nicht.
    LeadTransferred {
        to: PersonId,
        base_seq: u32,
        base_hash: String,
        reason: String,
    },
}

impl Body {
    pub fn chain(&self) -> Chain {
        match self {
            Body::StageReleased { .. }
            | Body::HintSent { .. }
            | Body::ScenarioAssigned { .. }
            | Body::LeadTransferred { .. } => Chain::Course,
            _ => Chain::Lead,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub project: Uuid,
    pub chain: Chain,
    pub seq: u32,
    pub seen: u32,
    pub author: PersonId,
    pub at: String,
    pub body: Value,
    pub prev: Option<String>,
    pub hash: String,
    pub signature: String,
}

impl Entry {
    /// Der nächste Eintrag nach `last`.
    pub(crate) fn next(me: &Identity, project: Uuid, last: Option<&Entry>, seen: u32, body: &Body) -> Result<Entry> {
        let mut entry = Entry {
            project,
            chain: body.chain(),
            seq: last.map_or(0, |e| e.seq) + 1,
            seen,
            author: me.id().clone(),
            at: now(),
            body: serde_json::to_value(body)?,
            prev: last.map(|e| e.hash.clone()),
            hash: String::new(),
            signature: String::new(),
        };
        entry.hash = entry.compute_hash()?;
        entry.signature = me.sign(&entry.hash);
        Ok(entry)
    }

    fn compute_hash(&self) -> Result<String> {
        Ok(sha256_hex(
            to_canonical(&json!({
                "statapult": 1,
                "project": self.project,
                "chain": self.chain,
                "seq": self.seq,
                "seen": self.seen,
                "author": self.author,
                "at": self.at,
                "body": self.body,
                "prev": self.prev,
            }))?
            .as_bytes(),
        ))
    }

    /// Prüft Prüfsumme und Unterschrift. Ob die Person das schreiben durfte, entscheidet der Projektstand.
    pub fn verify(&self) -> Result<()> {
        if self.compute_hash()? != self.hash {
            return Err(integrity("Ein Eintrag im Protokoll wurde verändert."));
        }
        self.author.verify(&self.hash, &self.signature)
    }

    pub fn body(&self) -> Result<Body> {
        let body: Body = serde_json::from_value(self.body.clone()).map_err(|_| Error::Newer)?;
        match body.chain() == self.chain {
            true => Ok(body),
            false => Err(integrity("Ein Eintrag steht in der falschen Kette.")),
        }
    }
}
