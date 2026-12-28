//! Der eigene Schlüssel. Er liegt im Schlüsselbund des Systems, bei der Dev-App in einer Datei im Datenordner.
//!
//! Die Dev-App hat keine feste Signatur: Der Schlüsselbund hielte sie nach jedem Bauen für ein fremdes Programm und
//! fragte nach dem Passwort. Die Datei ist nur für die eigene Person lesbar, wie die Projektdatei daneben.

use std::path::{Path, PathBuf};

use sta_core::Identity;

const SERVICE: &str = "setpointcatapult";
const ENTRY: &str = "schluessel";

pub enum Keys {
    File(PathBuf),
    System,
}

impl Keys {
    pub fn new(dir: &Path, dev: bool) -> Keys {
        match dev {
            true => Keys::File(dir.join("schluessel.key")),
            false => Keys::System,
        }
    }

    pub fn load(&self) -> Result<Option<Identity>, String> {
        let text = match self {
            Keys::File(path) => match std::fs::read_to_string(path) {
                Ok(text) => text,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
                Err(e) => return Err(format!("Der Schlüssel lässt sich nicht lesen: {e}")),
            },
            Keys::System => match entry(ENTRY)?.get_password() {
                Ok(text) => text,
                Err(keyring::Error::NoEntry) => return Ok(None),
                Err(e) => return Err(format!("Der Schlüsselbund lässt sich nicht lesen: {e}")),
            },
        };
        let secret = unhex(text.trim()).ok_or("Der Schlüssel auf diesem Rechner ist beschädigt.")?;
        Ok(Some(Identity::from_secret(&secret)))
    }

    /// Legt den Schlüssel ab. Einen vorhandenen ersetzt sie nie: Mit ihm gingen alle Projekte verloren.
    pub fn store(&self, me: &Identity) -> Result<(), String> {
        if self.load()?.is_some() {
            return Err("Auf diesem Rechner ist schon jemand angemeldet.".into());
        }
        let text: String = me.secret().iter().map(|b| format!("{b:02x}")).collect();
        match self {
            Keys::File(path) => {
                write_private(path, &text).map_err(|e| format!("Der Schlüssel lässt sich nicht ablegen: {e}"))
            }
            Keys::System => entry(ENTRY)?
                .set_password(&text)
                .map_err(|e| format!("Der Schlüsselbund nimmt den Schlüssel nicht an: {e}")),
        }
    }
}

fn entry(name: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, name).map_err(|e| format!("Der Schlüsselbund ist nicht erreichbar: {e}"))
}

fn unhex(text: &str) -> Option<[u8; 32]> {
    if text.len() != 64 || !text.is_ascii() {
        return None;
    }
    let mut bytes = [0; 32];
    for (i, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(bytes)
}

fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    // Unter Windows schützt das Benutzerprofil die Datei.
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_in_a_file_comes_back_and_stays() {
        let dir = std::env::temp_dir().join(format!("setpointcatapult-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let keys = Keys::new(&dir, true);
        assert!(keys.load().unwrap().is_none());
        let me = Identity::generate().unwrap();
        keys.store(&me).unwrap();
        assert_eq!(keys.load().unwrap().unwrap().id(), me.id());
        assert!(keys.store(&Identity::generate().unwrap()).is_err());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.join("schluessel.key")).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Schreibt in den echten Schlüsselbund und räumt wieder auf; nur auf Wunsch: `cargo test -p setpointcatapult -- --ignored`.
    #[test]
    #[ignore]
    fn the_system_store_keeps_a_secret() {
        let name = format!("probe-{}", uuid::Uuid::new_v4());
        let probe = entry(&name).unwrap();
        probe.set_password("geheim").unwrap();
        assert_eq!(entry(&name).unwrap().get_password().unwrap(), "geheim");
        probe.delete_credential().unwrap();
        assert!(matches!(probe.get_password(), Err(keyring::Error::NoEntry)));
    }
}
