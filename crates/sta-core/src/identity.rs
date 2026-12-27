//! Schlüssel eines Geräts, Unterschriften und Zeitstempel.
//!
//! Ein Gerät hat genau einen Signaturschlüssel (Ed25519). Der öffentliche Teil ist zugleich die Kennung der
//! Person und ihre Adresse auf dem Server. Der Schlüssel zum Versiegeln (X25519) ist daraus abgeleitet.

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::canonical::to_canonical;
use crate::error::{integrity, invalid, Error, Result};

/// Öffentlicher Signaturschlüssel als Hex-Text.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct PersonId(String);

impl PersonId {
    pub fn parse(text: &str) -> Result<PersonId> {
        let wrong = || integrity("Das ist kein gültiger öffentlicher Schlüssel.");
        let bytes: [u8; 32] = hex::decode(text).ok().and_then(|b| b.try_into().ok()).ok_or_else(wrong)?;
        let key = VerifyingKey::from_bytes(&bytes).map_err(|_| wrong())?;
        // Nur die eine Schreibweise gilt, sonst hätte eine Person mehrere Kennungen.
        match key.is_weak() || hex::encode(bytes) != text {
            true => Err(wrong()),
            false => Ok(PersonId(text.to_string())),
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    fn key(&self) -> VerifyingKey {
        let bytes: [u8; 32] = hex::decode(&self.0).expect("geprüft").try_into().expect("geprüft");
        VerifyingKey::from_bytes(&bytes).expect("geprüft")
    }

    pub(crate) fn box_key(&self) -> [u8; 32] {
        self.key().to_montgomery().to_bytes()
    }

    pub fn verify(&self, text: &str, signature: &str) -> Result<()> {
        let wrong = || integrity("Die Unterschrift passt nicht zum Inhalt.");
        let bytes: [u8; 64] = hex::decode(signature).ok().and_then(|b| b.try_into().ok()).ok_or_else(wrong)?;
        self.key().verify_strict(text.as_bytes(), &Signature::from_bytes(&bytes)).map_err(|_| wrong())
    }
}

impl TryFrom<String> for PersonId {
    type Error = Error;
    fn try_from(text: String) -> Result<PersonId> {
        PersonId::parse(&text)
    }
}

impl From<PersonId> for String {
    fn from(id: PersonId) -> String {
        id.0
    }
}

impl std::fmt::Display for PersonId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Der geheime Schlüssel. Bleibt auf dem Gerät.
#[derive(Clone)]
pub struct Identity {
    key: SigningKey,
    id: PersonId,
}

impl std::fmt::Debug for Identity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Identity").field(&self.id).finish()
    }
}

impl Identity {
    pub fn generate() -> Result<Identity> {
        Ok(Identity::from_secret(&random::<32>()?))
    }

    pub fn from_secret(secret: &[u8; 32]) -> Identity {
        let key = SigningKey::from_bytes(secret);
        let id = PersonId(hex::encode(key.verifying_key().to_bytes()));
        Identity { key, id }
    }

    pub fn secret(&self) -> [u8; 32] {
        self.key.to_bytes()
    }

    pub fn id(&self) -> &PersonId {
        &self.id
    }

    pub fn sign(&self, text: &str) -> String {
        hex::encode(self.key.sign(text.as_bytes()).to_bytes())
    }

    pub(crate) fn box_secret(&self) -> [u8; 32] {
        self.key.to_scalar_bytes()
    }
}

/// Eine Aussage, die für sich steht: Wer sie sieht, kann prüfen, von wem sie stammt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Signed {
    pub kind: String,
    pub from: PersonId,
    pub at: String,
    pub body: Value,
    pub signature: String,
}

pub trait Statement: Serialize + DeserializeOwned {
    const KIND: &'static str;
}

impl Signed {
    pub fn new<T: Statement>(me: &Identity, statement: &T) -> Result<Signed> {
        let mut signed = Signed {
            kind: T::KIND.into(),
            from: me.id().clone(),
            at: now(),
            body: serde_json::to_value(statement)?,
            signature: String::new(),
        };
        signed.signature = me.sign(&signed.text()?);
        Ok(signed)
    }

    fn text(&self) -> Result<String> {
        to_canonical(&json!({"statapult": 1, "kind": self.kind, "from": self.from, "at": self.at, "body": self.body}))
    }

    /// Prüft Art und Unterschrift und liest den Inhalt.
    pub fn open<T: Statement>(&self) -> Result<T> {
        if self.kind != T::KIND {
            return Err(integrity("Die Aussage ist von anderer Art als erwartet."));
        }
        self.from.verify(&self.text()?, &self.signature)?;
        serde_json::from_value(self.body.clone()).map_err(|_| Error::Newer)
    }
}

pub fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0u8; N];
    getrandom::getrandom(&mut bytes).map_err(|e| invalid(format!("Kein Zufall verfügbar: {e}")))?;
    Ok(bytes)
}

pub fn sha256_hex(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}

/// Zeitpunkt in UTC mit fester Länge. Nur zur Anzeige: Die Uhren der Laptops gehen verschieden, die
/// Reihenfolge ergibt sich aus den Nummern im Protokoll.
pub fn now() -> String {
    let t = time::OffsetDateTime::now_utc();
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        t.year(),
        u8::from(t.month()),
        t.day(),
        t.hour(),
        t.minute(),
        t.second()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Serialize, Deserialize)]
    struct Note {
        text: String,
    }
    impl Statement for Note {
        const KIND: &'static str = "note";
    }

    #[test]
    fn a_changed_statement_is_refused() {
        let me = Identity::generate().unwrap();
        let signed = Signed::new(&me, &Note { text: "300".into() }).unwrap();
        assert_eq!(signed.open::<Note>().unwrap().text, "300");
        let mut changed = signed.clone();
        changed.body = json!({"text": "301"});
        assert!(changed.open::<Note>().is_err());
        let mut other = signed;
        other.from = Identity::generate().unwrap().id().clone();
        assert!(other.open::<Note>().is_err());
    }

    #[test]
    fn a_person_has_one_spelling() {
        let id = Identity::generate().unwrap().id().clone();
        assert!(PersonId::parse(id.as_str()).is_ok());
        assert!(PersonId::parse(&id.as_str().to_uppercase()).is_err() || !id.as_str().contains(char::is_alphabetic));
        assert!(PersonId::parse("00").is_err());
        assert!(PersonId::parse(&"0".repeat(64)).is_err());
    }
}
