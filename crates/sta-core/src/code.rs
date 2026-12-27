//! Kurs- und Gruppencodes: zwölf Zeichen, davon vier zum Finden und acht geheim.
//!
//! Der geheime Teil geht nie an den Server. Aus ihm entstehen mit Argon2 drei Schlüssel: Das Kennwort für die
//! Tür (kennt auch der Server), der Schlüssel für das hinterlegte Dokument und der für die Beitrittsprüfsumme.

use argon2::{Algorithm, Argon2, Params, Version};
use hmac::{Hmac, Mac};
use sha2::Sha256;

use crate::error::{integrity, invalid, Result};
use crate::identity::random;
use crate::seal::{decrypt, encrypt};

/// Ohne I, L, O und U: gut vorzulesen und kaum zu verwechseln.
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const LOCATOR: usize = 4;
const LENGTH: usize = 12;

#[derive(Clone, PartialEq, Eq)]
pub struct Code(String);

impl Code {
    pub fn generate() -> Result<Code> {
        Ok(Code(random::<LENGTH>()?.iter().map(|b| ALPHABET[usize::from(b % 32)] as char).collect()))
    }

    /// Liest eine Eingabe. Leerzeichen, Striche und Kleinschreibung stören nicht, verwechselbare Zeichen auch nicht.
    pub fn parse(text: &str) -> Result<Code> {
        let code: String = text
            .chars()
            .filter(|c| !c.is_whitespace() && !matches!(c, '-' | '–' | '.'))
            .map(|c| match c.to_ascii_uppercase() {
                'O' => '0',
                'I' | 'L' => '1',
                c => c,
            })
            .collect();
        if code.chars().count() != LENGTH {
            return Err(invalid(format!("Der Code hat {LENGTH} Zeichen, zum Beispiel K7QM-3XRT-9WPA.")));
        }
        match code.bytes().all(|b| ALPHABET.contains(&b)) {
            true => Ok(Code(code)),
            false => Err(invalid("Der Code enthält nur Ziffern und Buchstaben ohne U und Umlaute.")),
        }
    }

    /// Der Teil, unter dem der Server das Dokument findet.
    pub fn locator(&self) -> &str {
        &self.0[..LOCATOR]
    }

    pub fn key(&self) -> Result<CodeKey> {
        let failed = |e: argon2::Error| invalid(format!("Die Schlüsselableitung ist fehlgeschlagen: {e}"));
        // 64 MiB und drei Durchläufe: auf einem Laptop unter einer Sekunde, für massenhaftes Raten teuer.
        let params = Params::new(64 * 1024, 3, 1, Some(32)).map_err(failed)?;
        let mut master = [0u8; 32];
        Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
            .hash_password_into(
                &self.0.as_bytes()[LOCATOR..],
                format!("statapult-code:{}", self.locator()).as_bytes(),
                &mut master,
            )
            .map_err(failed)?;
        Ok(CodeKey(master))
    }
}

impl std::fmt::Display for Code {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}-{}-{}", &self.0[..4], &self.0[4..8], &self.0[8..])
    }
}

#[derive(Clone)]
pub struct CodeKey([u8; 32]);

impl CodeKey {
    pub(crate) fn from_bytes(bytes: &[u8]) -> Result<CodeKey> {
        Ok(CodeKey(bytes.try_into().map_err(|_| integrity("Der Codeschlüssel hat die falsche Länge."))?))
    }

    pub(crate) fn bytes(&self) -> &[u8; 32] {
        &self.0
    }

    fn mac(&self, purpose: &str, text: &str) -> Hmac<Sha256> {
        let mut mac = Hmac::<Sha256>::new_from_slice(&self.0).expect("jede Länge ist erlaubt");
        mac.update(purpose.as_bytes());
        mac.update(&[0]);
        mac.update(text.as_bytes());
        mac
    }

    /// Kennwort für die Tür auf dem Server. Daraus lässt sich der Dokumentschlüssel nicht berechnen.
    pub fn gate(&self) -> String {
        hex::encode(self.mac("gate", "").finalize().into_bytes())
    }

    pub fn lock(&self, text: &str) -> Result<String> {
        encrypt(&self.mac("document", "").finalize().into_bytes().into(), text.as_bytes())
    }

    pub fn unlock(&self, locked: &str) -> Result<String> {
        let plain = decrypt(&self.mac("document", "").finalize().into_bytes().into(), locked)?;
        String::from_utf8(plain).map_err(|_| integrity("Das hinterlegte Dokument ist beschädigt."))
    }

    /// Belegt gegenüber der Leitung, dass jemand den Code kennt, ohne ihn zu nennen.
    pub fn proof(&self, text: &str) -> String {
        hex::encode(self.mac("join", text).finalize().into_bytes())
    }

    pub fn check_proof(&self, text: &str, proof: &str) -> bool {
        hex::decode(proof).is_ok_and(|p| self.mac("join", text).verify_slice(&p).is_ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_mistakes_that_mean_the_same_are_accepted() {
        let code = Code::parse("k7qm-3xrt 9wpo").unwrap();
        assert_eq!(code.to_string(), "K7QM-3XRT-9WP0");
        assert_eq!(code.locator(), "K7QM");
        assert!(Code::parse("K7QM-3XRT").is_err());
        assert!(Code::parse("K7QM-3XRT-9WPÜ").is_err());
        assert!(Code::parse("K7QM-3XRT-9WPU").is_err());
        assert!(Code::parse(&Code::generate().unwrap().to_string()).is_ok());
    }

    #[test]
    fn only_the_right_code_opens_the_document() {
        let key = Code::parse("K7QM-3XRT-9WPA").unwrap().key().unwrap();
        let other = Code::parse("K7QM-3XRT-9WPB").unwrap().key().unwrap();
        let locked = key.lock("Kurs").unwrap();
        assert_eq!(key.unlock(&locked).unwrap(), "Kurs");
        assert!(other.unlock(&locked).is_err());
        assert_ne!(key.gate(), other.gate());
        assert!(key.check_proof("x", &key.proof("x")));
        assert!(!key.check_proof("y", &key.proof("x")));
        assert!(!key.check_proof("x", &other.proof("x")));
    }
}
