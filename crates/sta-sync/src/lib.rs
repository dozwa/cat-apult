//! Netzteil der App. Der Server ist nur eine Poststelle; ohne ihn arbeitet jedes Gerät lokal weiter.

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use futures_util::{FutureExt, SinkExt, StreamExt};
use serde::de::DeserializeOwned;
use serde::Serialize;
use sta_core::wire::{self, Knock, Mail, NewCourse, Opened, Post, Posted, Refusal};
use sta_core::{Code, CodeKey, Device, Door, Envelope, Identity};
use tokio_tungstenite::tungstenite;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use uuid::Uuid;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Kein Netz oder kein Server. Später noch einmal versuchen.
    #[error("Der Server ist nicht erreichbar.")]
    Offline,
    /// Der Server hat geantwortet und abgelehnt.
    #[error("{text}")]
    Refused { status: u16, text: String },
    #[error(transparent)]
    Core(#[from] sta_core::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

pub struct Client {
    base: String,
    me: Identity,
    http: reqwest::Client,
    /// Unterschied der Serveruhr zur eigenen, in Sekunden.
    offset: AtomicI64,
}

fn unix_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

impl Client {
    /// `base` ohne Schrägstrich am Ende, zum Beispiel `https://catapult.example.org`.
    pub fn new(base: &str, me: &Identity) -> Result<Client> {
        let http = reqwest::Client::builder()
            .user_agent(concat!("Cat-apult/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|_| Error::Offline)?;
        Ok(Client { base: base.trim_end_matches('/').into(), me: me.clone(), http, offset: AtomicI64::new(0) })
    }

    async fn call<T: DeserializeOwned>(&self, method: &str, path: &str, body: Option<&impl Serialize>) -> Result<T> {
        let body = body.map(serde_json::to_vec).transpose().map_err(sta_core::Error::from)?.unwrap_or_default();
        let mut corrected = false;
        loop {
            let time = unix_now() + self.offset.load(Ordering::Relaxed);
            let verb = reqwest::Method::from_bytes(method.as_bytes()).expect("feste Namen");
            let mut request = self.http.request(verb, format!("{}{path}", self.base)).body(body.clone());
            request = request.header("content-type", "application/json");
            for (name, value) in wire::sign(&self.me, method, path, &body, time)? {
                request = request.header(name, value);
            }
            let response = request.send().await.map_err(|_| Error::Offline)?;
            let status = response.status().as_u16();
            let bytes = response.bytes().await.map_err(|_| Error::Offline)?;
            if (200..300).contains(&status) {
                return serde_json::from_slice(&bytes).map_err(|_| Error::Refused {
                    status,
                    text: "Die Antwort ist unlesbar. Stimmt die Adresse des Servers?".into(),
                });
            }
            let Ok(refusal) = serde_json::from_slice::<Refusal>(&bytes) else {
                // Kommt nicht von unserem Server, zum Beispiel eine Sperrseite davor oder die Anmeldeseite des WLANs.
                return Err(Error::Refused {
                    status,
                    text: format!("Zwischen App und Server lehnt etwas ab ({status})."),
                });
            };
            if status == 401 && !corrected && (refusal.time - time).abs() > wire::MAX_SKEW {
                self.offset.store(refusal.time - unix_now(), Ordering::Relaxed);
                corrected = true;
                continue;
            }
            return Err(Error::Refused { status, text: refusal.error });
        }
    }

    pub async fn create_course(&self, token: &str, ends: i64, door: Door) -> Result<()> {
        self.call("POST", "/v1/kurse", Some(&NewCourse { token: token.into(), ends, door })).await
    }

    /// Löscht den Kurs mit allen Umschlägen vom Server. Was die Geräte schon haben, bleibt dort.
    pub async fn delete_course(&self, course: &Uuid) -> Result<()> {
        self.call("DELETE", &wire::course_path(course), None::<&()>).await
    }

    pub async fn put_door(&self, door: &Door) -> Result<()> {
        self.call("PUT", "/v1/tueren", Some(door)).await
    }

    /// Klopft mit einem Code an und bekommt das verschlüsselte Dokument.
    pub async fn knock(&self, code: &Code, key: &CodeKey) -> Result<String> {
        let knock = Knock { locator: code.locator().into(), gate: key.gate() };
        Ok(self.call::<Opened>("POST", "/v1/beitritt", Some(&knock)).await?.document)
    }

    pub async fn post(&self, envelopes: Vec<Envelope>) -> Result<Posted> {
        self.call("POST", "/v1/umschlaege", Some(&Post { envelopes })).await
    }

    pub async fn fetch(&self, after: i64) -> Result<Mail> {
        self.call("GET", &format!("/v1/umschlaege?nach={after}"), None::<&()>).await
    }

    /// Bringt den Ausgang weg und holt alles Neue. Das Gerät ist nur kurz gesperrt, nie während des Netzzugriffs.
    /// Liefert, ob es etwas Neues gibt.
    pub async fn sync(&self, device: &Mutex<Device>) -> Result<bool> {
        let lock = || device.lock().unwrap_or_else(|e| e.into_inner());
        let mut news = false;
        loop {
            loop {
                let batch = wire::batch(lock().outbox(wire::BATCH)?);
                if batch.is_empty() {
                    break;
                }
                let ids: Vec<Uuid> = batch.iter().map(|e| e.id).collect();
                let posted = self.post(batch).await?;
                let device = lock();
                if !posted.refused.is_empty() {
                    device.note(
                        "Ein Teil der Umschläge wurde abgewiesen: Die Empfänger sind nicht im Kurs angemeldet.",
                    )?;
                }
                device.sent_off(&ids)?;
            }
            let after = lock().cursor()?;
            let mail = self.fetch(after).await?;
            if lock().meet_server(&mail.server)? {
                continue;
            }
            news |= lock().set_registered(&mail.courses)?;
            if mail.envelopes.is_empty() {
                return Ok(news);
            }
            news = true;
            // Was ankommt, kann Antworten auslösen. Deshalb danach noch einmal von vorn.
            lock().receive(&mail.envelopes)?;
        }
    }

    /// Öffnet die Klingelleitung. Jede Meldung heißt nur „es liegt etwas bereit“.
    pub async fn listen(&self) -> Result<Bell> {
        let path = "/v1/signal";
        let url = format!("ws{}{path}", self.base.strip_prefix("http").unwrap_or(&self.base));
        let mut request = url.into_client_request().map_err(|_| Error::Offline)?;
        let time = unix_now() + self.offset.load(Ordering::Relaxed);
        for (name, value) in wire::sign(&self.me, "GET", path, b"", time)? {
            request.headers_mut().insert(name, value.parse().expect("nur Hex und Ziffern"));
        }
        let connecting = tokio_tungstenite::connect_async(request);
        match tokio::time::timeout(Duration::from_secs(10), connecting).await {
            Ok(Ok((socket, _))) => Ok(Bell(socket)),
            Ok(Err(tungstenite::Error::Http(r))) => {
                Err(Error::Refused { status: r.status().as_u16(), text: "Die Klingelleitung wurde abgewiesen.".into() })
            }
            _ => Err(Error::Offline),
        }
    }
}

pub struct Bell(tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>);

impl Bell {
    /// Vergisst Meldungen, die schon da sind. Danach muss abgeholt werden, sonst bleibt etwas liegen.
    pub fn hush(&mut self) {
        // Ein Ende der Leitung bemerkt das nächste `ring`.
        while let Some(Some(Ok(_))) = self.0.next().now_or_never() {}
    }

    /// Wartet auf die nächste Meldung. Der Server meldet sich spätestens alle 30 Sekunden mit einem Ping; bleibt es
    /// länger still, ist die Leitung tot, auch wenn das Betriebssystem es noch nicht gemerkt hat.
    pub async fn ring(&mut self) -> Result<()> {
        loop {
            match tokio::time::timeout(Duration::from_secs(75), self.0.next()).await {
                Ok(Some(Ok(message))) if message.is_text() => return Ok(()),
                Ok(Some(Ok(message))) if !message.is_close() => {
                    // Die Antwort auf einen Ping geht erst mit dem nächsten Schreiben hinaus.
                    self.0.flush().await.map_err(|_| Error::Offline)?;
                }
                _ => return Err(Error::Offline),
            }
        }
    }
}
