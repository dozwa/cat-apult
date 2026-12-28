//! Versiegelte Umschläge: Nur die Empfängerin oder der Empfänger kann sie öffnen.
//!
//! „Sealed Box“ wie in libsodium (X25519 mit Einmalschlüssel, XSalsa20-Poly1305). Der Umschlag sagt nicht, von
//! wem er stammt; das belegen die Unterschriften im Inhalt.

use std::io::{Read, Write};

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use crypto_box::{PublicKey, SecretKey};
use crypto_secretbox::aead::{Aead, KeyInit};
use crypto_secretbox::{Key, Nonce, XSalsa20Poly1305};
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{integrity, invalid, Error, Result};
use crate::identity::{random, Identity, PersonId};
use crate::message::Message;

/// Mehr entpackt die App aus einem Umschlag nicht.
const MAX_PLAIN: u64 = 32 << 20;
const FILE_FORMAT: &str = "setpoint-umschlaege";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Envelope {
    pub id: Uuid,
    pub to: PersonId,
    #[serde(rename = "box")]
    pub sealed: String,
}

pub(crate) fn seal(to: &PersonId, message: &Message) -> Result<Envelope> {
    let failed = || invalid("Der Umschlag ließ sich nicht versiegeln.");
    let mut packed = GzEncoder::new(Vec::new(), Compression::default());
    packed.write_all(&serde_json::to_vec(message)?).map_err(|_| failed())?;
    let packed = packed.finish().map_err(|_| failed())?;
    let sealed = PublicKey::from_bytes(to.box_key()).seal(&mut rand::rngs::OsRng, &packed).map_err(|_| failed())?;
    Ok(Envelope { id: Uuid::new_v4(), to: to.clone(), sealed: B64.encode(sealed) })
}

pub(crate) fn open(me: &Identity, envelope: &Envelope) -> Result<Message> {
    if &envelope.to != me.id() {
        return Err(Error::Forbidden("Dieser Umschlag ist für eine andere Person bestimmt.".into()));
    }
    let broken = || integrity("Ein Umschlag ist beschädigt und lässt sich nicht öffnen.");
    let sealed = B64.decode(&envelope.sealed).map_err(|_| broken())?;
    let packed = SecretKey::from_bytes(me.box_secret()).unseal(&sealed).map_err(|_| broken())?;
    let mut json = Vec::new();
    GzDecoder::new(packed.as_slice()).take(MAX_PLAIN).read_to_end(&mut json).map_err(|_| broken())?;
    serde_json::from_slice(&json).map_err(|_| Error::Newer)
}

/// Umschläge als Datei, zum Weitergeben ohne Netz.
#[derive(Serialize, Deserialize)]
struct EnvelopeFile {
    format: String,
    version: u32,
    envelopes: Vec<Envelope>,
}

pub fn to_file(envelopes: Vec<Envelope>) -> Result<String> {
    Ok(serde_json::to_string(&EnvelopeFile { format: FILE_FORMAT.into(), version: 1, envelopes })?)
}

pub fn from_file(text: &str) -> Result<Vec<Envelope>> {
    let file: EnvelopeFile =
        serde_json::from_str(text).map_err(|_| invalid("Das ist keine vollständige Datei aus SetpointCatapult."))?;
    match (file.format.as_str(), file.version) {
        (FILE_FORMAT, 1) => Ok(file.envelopes),
        (FILE_FORMAT, _) => Err(Error::Newer),
        _ => Err(invalid("Das ist keine Datei aus SetpointCatapult.")),
    }
}

/// Mit einem gemeinsamen Schlüssel verschlüsseln; die Einmalzahl steht vorn.
pub(crate) fn encrypt(key: &[u8; 32], plain: &[u8]) -> Result<String> {
    let nonce = random::<24>()?;
    let mut out = nonce.to_vec();
    out.extend(
        XSalsa20Poly1305::new(Key::from_slice(key))
            .encrypt(Nonce::from_slice(&nonce), plain)
            .map_err(|_| invalid("Das Verschlüsseln ist fehlgeschlagen."))?,
    );
    Ok(B64.encode(out))
}

pub(crate) fn decrypt(key: &[u8; 32], locked: &str) -> Result<Vec<u8>> {
    let wrong = || integrity("Der Schlüssel passt nicht, oder der Inhalt wurde verändert.");
    let bytes = B64.decode(locked).map_err(|_| wrong())?;
    let (nonce, sealed) = bytes.split_at_checked(24).ok_or_else(wrong)?;
    XSalsa20Poly1305::new(Key::from_slice(key)).decrypt(Nonce::from_slice(nonce), sealed).map_err(|_| wrong())
}
