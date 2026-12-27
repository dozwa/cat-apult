//! Das Kursdokument: Oberprojekte und ihre Optionen, von der Kursleitung unterschrieben.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::code::{Code, CodeKey};
use crate::error::{invalid, Result};
use crate::flow::Template;
use crate::identity::{PersonId, Signed, Statement};

/// Was die Kursleitung in einem Oberprojekt darf. Alles ist beim Anlegen einzeln wählbar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Options {
    /// Hinweise an Gruppen senden.
    pub hints: bool,
    /// Die Projektleitung auf eine andere Person übertragen.
    pub transfer: bool,
    /// Jede Stufe nach der ersten einzeln freigeben.
    pub release: bool,
    /// Den Gruppen Übungsszenarien zuteilen.
    pub scenarios: bool,
}

/// Ein Oberprojekt, zum Beispiel „Übung“ oder „Katapult-Versuch“. Nach dem Anlegen ändert es sich nicht mehr.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Assignment {
    pub id: Uuid,
    pub title: String,
    pub template: Template,
    /// Würfe kommen vom simulierten Katapult.
    pub simulated: bool,
    pub options: Options,
}

impl Assignment {
    pub fn new(title: &str, template: Template, simulated: bool, options: Options) -> Result<Assignment> {
        if options.scenarios && !simulated {
            return Err(invalid("Übungsszenarien gibt es nur mit dem simulierten Katapult."));
        }
        Ok(Assignment { id: Uuid::new_v4(), title: name(title, "Der Titel")?, template, simulated, options })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CourseDoc {
    pub id: Uuid,
    pub version: u32,
    pub title: String,
    pub leader: PersonId,
    pub leader_name: String,
    pub assignments: Vec<Assignment>,
}

impl Statement for CourseDoc {
    const KIND: &'static str = "course";
}

impl CourseDoc {
    pub fn assignment(&self, id: &Uuid) -> Option<&Assignment> {
        self.assignments.iter().find(|a| &a.id == id)
    }
}

/// Was hinter einem Code liegt: das Kursdokument, bei einem Gruppencode dazu die Einladung.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Behind {
    pub course: Signed,
    pub invite: Option<Invite>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Invite {
    pub project: Uuid,
    pub group: Uuid,
    pub group_name: String,
    pub lead: PersonId,
    /// Prüfsumme des ersten Eintrags. Damit steht fest, welches Projekt gemeint ist.
    pub first: String,
}

/// Eine Tür auf dem Server: Wer das Kennwort nennt, wird im Kurs angemeldet und bekommt das Dokument.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Door {
    pub course: Uuid,
    pub locator: String,
    pub gate: String,
    pub document: String,
    /// Stunden bis zum Ablauf. Ohne Angabe gilt die Tür bis zum Ende des Kurses.
    pub hours: Option<u32>,
}

impl Door {
    pub(crate) fn new(course: Uuid, code: &Code, key: &CodeKey, behind: &Behind, hours: Option<u32>) -> Result<Door> {
        Ok(Door {
            course,
            locator: code.locator().into(),
            gate: key.gate(),
            document: key.lock(&serde_json::to_string(behind)?)?,
            hours,
        })
    }
}

/// Namen und Titel: nicht leer, höchstens 80 Zeichen, keine Steuerzeichen.
pub(crate) fn name(text: &str, what: &str) -> Result<String> {
    let text = text.trim();
    match text.is_empty() || text.chars().count() > 80 || text.chars().any(char::is_control) {
        true => Err(invalid(format!("{what} braucht 1 bis 80 Zeichen."))),
        false => Ok(text.to_string()),
    }
}
