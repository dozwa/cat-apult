//! Was App und Server austauschen. Der Server sieht nur Kennungen, Schlüssel, Größen und Zeiten.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::course::Door;
use crate::error::Result;
use crate::identity::{random, sha256_hex, Identity, PersonId};
use crate::seal::Envelope;

pub const HEADER_KEY: &str = "x-sta-key";
pub const HEADER_TIME: &str = "x-sta-time";
pub const HEADER_NONCE: &str = "x-sta-nonce";
pub const HEADER_SIGNATURE: &str = "x-sta-signature";
/// So weit darf die Uhr einer Anfrage von der des Servers abweichen, in Sekunden.
pub const MAX_SKEW: i64 = 300;
/// Größte Anfrage in Bytes.
pub const MAX_BODY: usize = 4 << 20;
/// So viele Umschläge gehen höchstens auf einmal hin oder her.
pub const BATCH: u32 = 100;

#[derive(Debug, Serialize, Deserialize)]
pub struct NewCourse {
    /// Zugangswort für Kursleitungen, steht nur in der Einstellung des Servers.
    pub token: String,
    /// Letzter Tag des Kurses in Unix-Sekunden. Sechs Monate danach löscht der Server alles.
    pub ends: i64,
    pub door: Door,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Knock {
    pub locator: String,
    pub gate: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Opened {
    pub document: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Post {
    pub envelopes: Vec<Envelope>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Posted {
    /// Umschläge an Schlüssel, die in keinem gemeinsamen Kurs angemeldet sind. Noch einmal senden hilft nicht.
    pub refused: Vec<Uuid>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Mail {
    /// Kennung der Serverdatei. Ein neu aufgesetzter Server zählt die Umschläge wieder ab 1.
    pub server: String,
    /// Kurse, in denen das Gerät angemeldet ist. Fehlt einer, ist er gelöscht oder noch nicht angelegt.
    pub courses: Vec<Uuid>,
    pub envelopes: Vec<(i64, Envelope)>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Refusal {
    pub error: String,
    /// Uhrzeit des Servers. Geht die Uhr des Laptops falsch, rechnet die App den Unterschied ein.
    pub time: i64,
}

/// So viele vom Anfang, wie zusammen in eine Anfrage passen, mindestens einer.
pub fn batch(mut envelopes: Vec<Envelope>) -> Vec<Envelope> {
    let mut size = 0;
    let fits = envelopes.iter().take_while(|e| {
        size += e.sealed.len() + 200;
        size < MAX_BODY - 1024
    });
    let n = fits.count().max(1);
    envelopes.truncate(n);
    envelopes
}

/// Die vier Kopfzeilen einer Anfrage. Sie decken Methode, Pfad, Inhalt und Zeit ab.
pub fn sign(me: &Identity, method: &str, path: &str, body: &[u8], time: i64) -> Result<[(&'static str, String); 4]> {
    let nonce = hex::encode(random::<16>()?);
    let signature = me.sign(&text(method, path, body, time, &nonce));
    Ok([
        (HEADER_KEY, me.id().to_string()),
        (HEADER_TIME, time.to_string()),
        (HEADER_NONCE, nonce),
        (HEADER_SIGNATURE, signature),
    ])
}

pub fn check(
    key: &PersonId,
    method: &str,
    path: &str,
    body: &[u8],
    time: i64,
    nonce: &str,
    signature: &str,
) -> Result<()> {
    key.verify(&text(method, path, body, time, nonce), signature)
}

fn text(method: &str, path: &str, body: &[u8], time: i64, nonce: &str) -> String {
    format!("statapult-anfrage\n{method}\n{path}\n{}\n{time}\n{nonce}", sha256_hex(body))
}

/// Kennung eines Kurses in einem Pfad.
pub fn course_path(course: &Uuid) -> String {
    format!("/v1/kurse/{course}")
}
