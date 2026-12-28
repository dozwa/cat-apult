//! Sicherung des eigenen Schlüssels, verschlüsselt mit einem Passwort. Für die Kursleitung Pflicht: Ohne ihren
//! Schlüssel lässt sich kein Projekt des Kurses mehr öffnen. Aufbau wie in Lamella.

use argon2::{Algorithm, Argon2, Params, Version};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use serde::{Deserialize, Serialize};

use crate::error::{integrity, invalid, Error, Result};
use crate::identity::{random, Identity, PersonId};
use crate::seal::{decrypt, encrypt};

const FORMAT: &str = "setpoint-schluessel";
pub const MIN_PASSWORD: usize = 10;

#[derive(Serialize, Deserialize)]
struct BackupFile {
    format: String,
    version: u32,
    person: PersonId,
    salt: String,
    #[serde(rename = "box")]
    sealed: String,
}

/// Das Salz schließt die Kennung ein: Wer sie austauscht, bekommt die Datei nicht mehr auf.
fn key(password: &str, salt: &[u8], person: &PersonId) -> Result<[u8; 32]> {
    let failed = |e: argon2::Error| invalid(format!("Die Schlüsselableitung ist fehlgeschlagen: {e}"));
    let params = Params::new(64 * 1024, 3, 1, Some(32)).map_err(failed)?;
    let bound = [FORMAT.as_bytes(), salt, person.as_str().as_bytes()].concat();
    let mut key = [0u8; 32];
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), &bound, &mut key)
        .map_err(failed)?;
    Ok(key)
}

pub fn backup(me: &Identity, password: &str) -> Result<String> {
    if password.chars().count() < MIN_PASSWORD {
        return Err(invalid(format!("Das Passwort braucht mindestens {MIN_PASSWORD} Zeichen.")));
    }
    let salt = random::<16>()?;
    Ok(serde_json::to_string_pretty(&BackupFile {
        format: FORMAT.into(),
        version: 1,
        person: me.id().clone(),
        salt: B64.encode(salt),
        sealed: encrypt(&key(password, &salt, me.id())?, &me.secret())?,
    })?)
}

pub fn restore(text: &str, password: &str) -> Result<Identity> {
    let file: BackupFile =
        serde_json::from_str(text).map_err(|_| invalid("Das ist keine Schlüsselsicherung von SetpointCatapult."))?;
    match (file.format.as_str(), file.version) {
        (FORMAT, 1) => {}
        (FORMAT, _) => return Err(Error::Newer),
        _ => return Err(invalid("Das ist keine Schlüsselsicherung von SetpointCatapult.")),
    }
    let salt = B64.decode(&file.salt).map_err(|_| integrity("Die Sicherung ist beschädigt."))?;
    let secret: [u8; 32] = decrypt(&key(password, &salt, &file.person)?, &file.sealed)
        .map_err(|_| invalid("Das Passwort stimmt nicht, oder die Datei wurde verändert."))?
        .try_into()
        .map_err(|_| integrity("Die Sicherung ist beschädigt."))?;
    let me = Identity::from_secret(&secret);
    match me.id() == &file.person {
        true => Ok(me),
        false => Err(integrity("Der Schlüssel passt nicht zu den Angaben der Sicherung.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_backup_opens_only_with_its_password_and_person() {
        let me = Identity::generate().unwrap();
        let text = backup(&me, "korrekt pferd batterie").unwrap();
        assert!(!text.contains(&hex::encode(me.secret())) && !text.contains(&B64.encode(me.secret())));
        assert_eq!(restore(&text, "korrekt pferd batterie").unwrap().id(), me.id());
        assert!(restore(&text, "korrekt pferd batteri").is_err());
        let other = Identity::generate().unwrap();
        let swapped = text.replace(me.id().as_str(), other.id().as_str());
        assert!(restore(&swapped, "korrekt pferd batterie").is_err());
        assert!(backup(&me, "zu kurz").is_err());
    }
}
