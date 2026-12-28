//! Zustand der App und der Abgleich im Hintergrund.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use serde::Serialize;
use sta_core::{Device, Identity};
use sta_sync::{Bell, Client, Error};
use tokio::sync::Notify;

use crate::keys::Keys;

/// So lange sammelt die App Meldungen, bevor sie abholt. Das hält auch die Kursleitung unter der Grenze des Servers.
const GATHER: Duration = Duration::from_millis(250);
/// Adresse, die eine veröffentlichte Fassung mitbringt. Ohne sie fragt die App danach.
const SERVER: Option<&str> = option_env!("CATAPULT_SERVER");

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum SyncStatus {
    /// Kein Kurs, also nichts abzugleichen.
    Local,
    Connecting,
    Online,
    /// Der Server antwortet, kennt aber mindestens einen Kurs nicht (mehr).
    Unknown,
    Offline,
    Refused {
        text: String,
    },
}

pub struct App {
    pub dir: PathBuf,
    pub keys: Keys,
    device: OnceLock<Mutex<Device>>,
    client: Mutex<Option<Arc<Client>>>,
    status: Mutex<SyncStatus>,
    revision: AtomicU64,
    wake: Notify,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// Ergänzt und prüft die Adresse eines Servers. Unverschlüsselt geht es nur zum eigenen Rechner.
pub fn server_address(text: &str) -> Result<String, String> {
    let text = text.trim().trim_end_matches('/');
    let full = match text.contains("://") {
        true => text.to_string(),
        false => format!("https://{text}"),
    };
    let host = full.split("://").nth(1).unwrap_or_default();
    let name = host.split([':', '/']).next().unwrap_or_default();
    let local = name == "localhost" || name == "127.0.0.1";
    if name.is_empty() || host.contains(char::is_whitespace) || !(local || name.contains('.')) {
        return Err("Das ist keine Adresse eines Servers, zum Beispiel catapult.example.org.".into());
    }
    match full.split("://").next() {
        Some("https") => Ok(full),
        Some("http") if local => Ok(full),
        _ => Err("Die Adresse muss mit https:// beginnen.".into()),
    }
}

impl App {
    pub fn open(dir: &Path, dev: bool) -> Result<Arc<App>, String> {
        std::fs::create_dir_all(dir).map_err(|e| format!("Der Datenordner lässt sich nicht anlegen: {e}"))?;
        let app = App {
            dir: dir.to_path_buf(),
            keys: Keys::new(dir, dev),
            device: OnceLock::new(),
            client: Mutex::new(None),
            status: Mutex::new(SyncStatus::Local),
            revision: AtomicU64::new(1),
            wake: Notify::new(),
        };
        if let Some(me) = app.keys.load()? {
            app.start(me)?;
        }
        Ok(Arc::new(app))
    }

    /// Öffnet die Datei dieser Person. Ab jetzt ist die App angemeldet.
    pub fn start(&self, me: Identity) -> Result<(), String> {
        let file = rusqlite::Connection::open(self.dir.join("cat-apult.sqlite")).map_err(|e| e.to_string())?;
        let device = Device::open(me, file).map_err(|e| e.to_string())?;
        self.device.set(Mutex::new(device)).map_err(|_| "Es ist schon jemand angemeldet.".to_string())?;
        self.connect()
    }

    pub fn signed_in(&self) -> bool {
        self.device.get().is_some()
    }

    pub fn device(&self) -> Result<MutexGuard<'_, Device>, String> {
        self.device.get().map(lock).ok_or_else(|| "Zuerst braucht die App deinen Namen.".into())
    }

    /// Etwas hat sich geändert: Die Oberfläche lädt neu, und der Abgleich läuft gleich los.
    pub fn changed(&self) {
        self.revision.fetch_add(1, Ordering::Relaxed);
        self.wake.notify_one();
    }

    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Relaxed)
    }

    pub fn status(&self) -> SyncStatus {
        lock(&self.status).clone()
    }

    fn set_status(&self, status: SyncStatus) {
        let mut now = lock(&self.status);
        if *now != status {
            *now = status;
            self.revision.fetch_add(1, Ordering::Relaxed);
        }
    }

    pub fn server(&self) -> Option<String> {
        let own = self.device().ok().and_then(|d| d.recall("server").ok().flatten());
        own.or(SERVER.map(Into::into))
    }

    pub fn set_server(&self, address: &str) -> Result<(), String> {
        let address = server_address(address)?;
        self.device()?.remember("server", &address).map_err(|e| e.to_string())?;
        self.connect()?;
        self.changed();
        Ok(())
    }

    fn connect(&self) -> Result<(), String> {
        let client = match self.server() {
            Some(address) => {
                Some(Arc::new(Client::new(&address, self.device()?.identity()).map_err(|e| e.to_string())?))
            }
            None => None,
        };
        *lock(&self.client) = client;
        Ok(())
    }

    pub fn client(&self) -> Result<Arc<Client>, String> {
        lock(&self.client).clone().ok_or_else(|| "Es fehlt noch die Adresse des Servers.".into())
    }

    /// Gleicht ab, solange die App läuft. Fällt die Klingelleitung aus, fragt sie alle fünf Sekunden nach.
    pub async fn keep_in_sync(self: Arc<App>) {
        let mut bell: Option<(Arc<Client>, Bell)> = None;
        loop {
            let courses = self.device().ok().and_then(|d| d.courses().ok()).is_some_and(|c| !c.is_empty());
            let Some(client) = self.client().ok().filter(|_| courses) else {
                bell = None;
                self.set_status(SyncStatus::Local);
                self.wake.notified().await;
                continue;
            };
            if bell.as_ref().is_some_and(|(of, _)| !Arc::ptr_eq(of, &client)) {
                bell = None;
            }
            if self.status() == SyncStatus::Local {
                self.set_status(SyncStatus::Connecting);
            }
            // Erst die Klingel, dann abholen: Was dazwischen ankommt, klingelt schon.
            if bell.is_none() {
                bell = client.listen().await.ok().map(|b| (client.clone(), b));
            }
            let pause = match self.round(&client).await {
                Ok(()) => {
                    self.set_status(if self.all_known() { SyncStatus::Online } else { SyncStatus::Unknown });
                    Duration::from_secs(if bell.is_some() { 60 } else { 5 })
                }
                // Der Server bremst kurz, etwa die Kursleitung, wenn alle Gruppen zugleich abgeben. Kein Grund zur Sorge
                // für die Person davor, und die Klingelleitung bleibt.
                Err(Error::Refused { status: 429, .. }) => {
                    tokio::time::sleep(Duration::from_secs(2)).await;
                    continue;
                }
                Err(Error::Offline) => {
                    bell = None;
                    self.set_status(SyncStatus::Offline);
                    Duration::from_secs(5)
                }
                Err(e) => {
                    bell = None;
                    self.set_status(SyncStatus::Refused { text: e.to_string() });
                    Duration::from_secs(20)
                }
            };
            let rang = async {
                match &mut bell {
                    Some((_, bell)) => bell.ring().await.is_ok(),
                    None => std::future::pending().await,
                }
            };
            let alive = tokio::select! {
                ok = rang => ok,
                _ = self.wake.notified() => true,
                _ = tokio::time::sleep(pause) => true,
            };
            if !alive {
                bell = None;
                continue;
            }
            // Meldungen kommen in Schüben. Einmal abholen genügt für alle, die bis hierher geklingelt haben.
            tokio::time::sleep(GATHER).await;
            if let Some((_, bell)) = &mut bell {
                bell.hush();
            }
        }
    }

    fn all_known(&self) -> bool {
        let Ok(device) = self.device() else { return true };
        let courses = device.courses().unwrap_or_default();
        courses.iter().all(|c| device.is_registered(&c.id).ok().flatten().unwrap_or(true))
    }

    async fn round(&self, client: &Client) -> sta_sync::Result<()> {
        let Some(device) = self.device.get() else { return Ok(()) };
        // Türen, die beim Ändern des Kurses nicht ankamen.
        let doors: Vec<_> = {
            let device = lock(device);
            let courses = device.courses()?.into_iter();
            let late =
                courses.filter(|c| device.recall(&format!("door:{}", c.id)).is_ok_and(|v| v.as_deref() == Some("1")));
            late.map(|c| device.course_door(&c.id)).collect::<sta_core::Result<_>>()?
        };
        for door in doors {
            client.put_door(&door).await?;
            lock(device).remember(&format!("door:{}", door.course), "")?;
        }
        if client.sync(device).await? {
            self.revision.fetch_add(1, Ordering::Relaxed);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::server_address;

    #[test]
    fn a_server_address_is_completed_and_checked() {
        assert_eq!(server_address(" catapult.example.org/ ").unwrap(), "https://catapult.example.org");
        assert_eq!(server_address("http://127.0.0.1:8790").unwrap(), "http://127.0.0.1:8790");
        for wrong in ["", "http://catapult.example.org", "irgendwas", "ftp://example.org", "https://", "a b.de"] {
            assert!(server_address(wrong).is_err(), "{wrong}");
        }
    }
}
