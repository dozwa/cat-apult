//! Leitungsinstanz von SetpointCatapult: eine Poststelle für versiegelte Umschläge.
//!
//! Der Server kennt weder Namen noch Werte. Er prüft, dass eine Anfrage vom Besitzer des Schlüssels stammt und dass
//! beide Seiten im selben Kurs angemeldet sind. Gesperrt wird je Gerät, nie je Internetadresse: Ein ganzer Kurs kann
//! sich eine teilen.

mod db;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{DefaultBodyLimit, OriginalUri, Path, Query, State};
use axum::http::{HeaderMap, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, delete, get, post, put};
use axum::{Json, Router};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use sta_core::wire::{self, Knock, NewCourse, Opened, Post, Refusal};
use sta_core::{sha256_hex, Door, PersonId};
use tokio::sync::broadcast;

pub use db::Db;
use db::Refused;

/// So viele Anfragen darf ein Gerät auf einmal stellen, und so viele kommen je Sekunde nach.
const BURST: f64 = 60.0;
const PER_SECOND: f64 = 10.0;
/// Fehlversuche mit einem Code, bevor ein Gerät zehn Minuten warten muss.
const MAX_MISSES: u32 = 10;
const MISS_PAUSE: Duration = Duration::from_secs(600);
const PING: Duration = Duration::from_secs(30);
const MAX_BELLS: usize = 5;

struct Caller {
    tokens: f64,
    last: Instant,
    misses: u32,
    missed: Instant,
}

struct Inner {
    db: Mutex<Db>,
    token: String,
    callers: Mutex<HashMap<PersonId, Caller>>,
    /// Einmalwerte der letzten Minuten. Nach einem Neustart leer; eine wiederholte Anfrage schadet ohnehin nicht.
    nonces: Mutex<HashMap<String, i64>>,
    bells: Mutex<HashMap<PersonId, broadcast::Sender<()>>>,
}

#[derive(Clone)]
pub struct Server(Arc<Inner>);

struct Failure(StatusCode, String);

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        (self.0, Json(Refusal { error: self.1, time: unix_now() })).into_response()
    }
}

impl From<Refused> for Failure {
    fn from(e: Refused) -> Failure {
        match e {
            Refused::Forbidden(text) => Failure(StatusCode::FORBIDDEN, text.into()),
            Refused::Conflict(text) => Failure(StatusCode::CONFLICT, text.into()),
            Refused::Full => Failure(StatusCode::INSUFFICIENT_STORAGE, "Der Speicher des Kurses ist voll.".into()),
            Refused::Db(e) => {
                eprintln!("Datenbankfehler: {e}");
                Failure(StatusCode::INTERNAL_SERVER_ERROR, "Der Server hat gerade ein Problem.".into())
            }
        }
    }
}

type Answer<T> = Result<Json<T>, Failure>;

fn unix_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

fn read<T: DeserializeOwned>(body: &Bytes) -> Result<T, Failure> {
    serde_json::from_slice(body).map_err(|_| Failure(StatusCode::BAD_REQUEST, "Die Anfrage ist unlesbar.".into()))
}

impl Server {
    pub fn new(db: Db, token: String) -> Server {
        Server(Arc::new(Inner {
            db: Mutex::new(db),
            token,
            callers: Mutex::default(),
            nonces: Mutex::default(),
            bells: Mutex::default(),
        }))
    }

    pub fn router(&self) -> Router {
        Router::new()
            .route("/health", get(|| async { "ok" }))
            .route("/v1/kurse", post(create_course))
            .route("/v1/kurse/{id}", delete(delete_course))
            .route("/v1/tueren", put(put_door))
            .route("/v1/beitritt", post(knock))
            .route("/v1/umschlaege", get(fetch).post(post_envelopes))
            .route("/v1/signal", any(signal))
            .layer(DefaultBodyLimit::max(wire::MAX_BODY))
            .with_state(self.clone())
    }

    /// Räumt auf. Einmal je Stunde aufrufen.
    pub fn clean(&self) {
        match lock(&self.0.db).clean(unix_now()) {
            Ok(0) => {}
            Ok(n) => println!("{n} abgelaufene Kurse gelöscht"),
            Err(e) => eprintln!("Aufräumen fehlgeschlagen: {e}"),
        }
        lock(&self.0.callers).retain(|_, c| c.last.elapsed() < MISS_PAUSE);
        lock(&self.0.bells).retain(|_, b| b.receiver_count() > 0);
    }

    /// Wer fragt? Prüft Unterschrift, Uhrzeit, Einmalwert und Häufigkeit.
    fn caller(
        &self,
        method: &Method,
        uri: &OriginalUri,
        headers: &HeaderMap,
        body: &[u8],
    ) -> Result<PersonId, Failure> {
        let denied = |text: &str| Failure(StatusCode::UNAUTHORIZED, text.into());
        let header =
            |name| headers.get(name).and_then(|v| v.to_str().ok()).ok_or_else(|| denied("Die Unterschrift fehlt."));
        let person = PersonId::parse(header(wire::HEADER_KEY)?).map_err(|e| denied(&e.to_string()))?;
        let time: i64 = header(wire::HEADER_TIME)?.parse().map_err(|_| denied("Die Uhrzeit ist unlesbar."))?;
        let nonce = header(wire::HEADER_NONCE)?;
        let path = uri.path_and_query().map_or(uri.path(), |p| p.as_str());
        wire::check(&person, method.as_str(), path, body, time, nonce, header(wire::HEADER_SIGNATURE)?)
            .map_err(|e| denied(&e.to_string()))?;
        let now = unix_now();
        if (now - time).abs() > wire::MAX_SKEW {
            return Err(denied("Die Uhr dieses Geräts geht falsch."));
        }
        {
            let mut nonces = lock(&self.0.nonces);
            if nonces.len() > 10_000 {
                nonces.retain(|_, t| (now - *t).abs() <= 2 * wire::MAX_SKEW);
            }
            if nonces.insert(format!("{person}{nonce}"), now).is_some() {
                return Err(denied("Diese Anfrage kam schon einmal an."));
            }
        }
        let mut callers = lock(&self.0.callers);
        let c = callers.entry(person.clone()).or_insert_with(|| Caller {
            tokens: BURST,
            last: Instant::now(),
            misses: 0,
            missed: Instant::now(),
        });
        c.tokens = (c.tokens + c.last.elapsed().as_secs_f64() * PER_SECOND).min(BURST) - 1.0;
        c.last = Instant::now();
        match c.tokens < 0.0 {
            true => {
                c.tokens = 0.0;
                Err(Failure(StatusCode::TOO_MANY_REQUESTS, "Zu viele Anfragen. Gleich geht es weiter.".into()))
            }
            false => Ok(person),
        }
    }

    fn ring(&self, people: &[PersonId]) {
        let bells = lock(&self.0.bells);
        for person in people {
            if let Some(bell) = bells.get(person) {
                let _ = bell.send(());
            }
        }
    }
}

async fn create_course(
    State(s): State<Server>,
    method: Method,
    uri: OriginalUri,
    headers: HeaderMap,
    body: Bytes,
) -> Answer<()> {
    let me = s.caller(&method, &uri, &headers, &body)?;
    let new: NewCourse = read(&body)?;
    // Verglichen werden Prüfsummen: So verrät die Dauer nichts über das Zugangswort.
    if sha256_hex(new.token.as_bytes()) != sha256_hex(s.0.token.as_bytes()) {
        return Err(Failure(StatusCode::FORBIDDEN, "Das Zugangswort für Kursleitungen stimmt nicht.".into()));
    }
    lock(&s.0.db).create_course(&me, new.ends, &new.door, unix_now())?;
    Ok(Json(()))
}

async fn delete_course(
    State(s): State<Server>,
    Path(id): Path<String>,
    method: Method,
    uri: OriginalUri,
    headers: HeaderMap,
    body: Bytes,
) -> Answer<()> {
    let me = s.caller(&method, &uri, &headers, &body)?;
    lock(&s.0.db).delete_course(&me, &id)?;
    Ok(Json(()))
}

async fn put_door(
    State(s): State<Server>,
    method: Method,
    uri: OriginalUri,
    headers: HeaderMap,
    body: Bytes,
) -> Answer<()> {
    let me = s.caller(&method, &uri, &headers, &body)?;
    let door: Door = read(&body)?;
    lock(&s.0.db).put_door(&me, &door, unix_now())?;
    Ok(Json(()))
}

async fn knock(
    State(s): State<Server>,
    method: Method,
    uri: OriginalUri,
    headers: HeaderMap,
    body: Bytes,
) -> Answer<Opened> {
    let me = s.caller(&method, &uri, &headers, &body)?;
    if lock(&s.0.callers).get(&me).is_some_and(|c| c.misses >= MAX_MISSES && c.missed.elapsed() < MISS_PAUSE) {
        let text = "Zu viele falsche Codes. Bitte zehn Minuten warten.";
        return Err(Failure(StatusCode::TOO_MANY_REQUESTS, text.into()));
    }
    let k: Knock = read(&body)?;
    let document = lock(&s.0.db).knock(&me, &k.locator, &k.gate, unix_now())?;
    if let Some(c) = lock(&s.0.callers).get_mut(&me) {
        match document.is_some() || c.missed.elapsed() >= MISS_PAUSE {
            true => c.misses = u32::from(document.is_none()),
            false => c.misses += 1,
        }
        c.missed = Instant::now();
    }
    let wrong = || Failure(StatusCode::NOT_FOUND, "Diesen Code gibt es nicht, oder er ist abgelaufen.".into());
    Ok(Json(Opened { document: document.ok_or_else(wrong)? }))
}

async fn post_envelopes(
    State(s): State<Server>,
    method: Method,
    uri: OriginalUri,
    headers: HeaderMap,
    body: Bytes,
) -> Answer<serde_json::Value> {
    let me = s.caller(&method, &uri, &headers, &body)?;
    let Post { envelopes } = read(&body)?;
    let (people, refused) = lock(&s.0.db).post(&me, &envelopes, unix_now())?;
    s.ring(&people);
    Ok(Json(serde_json::json!({ "refused": refused })))
}

#[derive(Deserialize)]
struct After {
    nach: i64,
}

async fn fetch(
    State(s): State<Server>,
    Query(after): Query<After>,
    method: Method,
    uri: OriginalUri,
    headers: HeaderMap,
    body: Bytes,
) -> Answer<serde_json::Value> {
    let me = s.caller(&method, &uri, &headers, &body)?;
    let (server, courses, mail) = {
        let db = lock(&s.0.db);
        let courses = db.courses_of(&me).map_err(Refused::Db)?;
        (db.id.clone(), courses, db.fetch(&me, after.nach, wire::MAX_BODY).map_err(Refused::Db)?)
    };
    let envelopes: Vec<_> =
        mail.into_iter().map(|(n, id, sealed)| serde_json::json!([n, {"id": id, "to": me, "box": sealed}])).collect();
    Ok(Json(serde_json::json!({ "server": server, "courses": courses, "envelopes": envelopes })))
}

async fn signal(
    State(s): State<Server>,
    method: Method,
    uri: OriginalUri,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Result<Response, Failure> {
    let me = s.caller(&method, &uri, &headers, b"")?;
    let bell = {
        let mut bells = lock(&s.0.bells);
        let sender = bells.entry(me).or_insert_with(|| broadcast::channel(1).0);
        if sender.receiver_count() >= MAX_BELLS {
            return Err(Failure(StatusCode::TOO_MANY_REQUESTS, "Dieses Gerät hört schon mehrfach zu.".into()));
        }
        sender.subscribe()
    };
    Ok(upgrade.max_message_size(1024).on_upgrade(move |socket| listen(socket, bell)))
}

/// Meldet „es liegt etwas bereit“. Ein Ping alle 30 Sekunden hält die Leitung durch Tunnel und Router offen.
async fn listen(mut socket: WebSocket, mut bell: broadcast::Receiver<()>) {
    let mut ping = tokio::time::interval(PING);
    let mut heard = Instant::now();
    loop {
        let sent = tokio::select! {
            rung = bell.recv() => match rung {
                // Verpasste Meldungen sind egal: Eine genügt.
                Ok(()) | Err(broadcast::error::RecvError::Lagged(_)) => socket.send(Message::Text("neu".into())).await,
                Err(broadcast::error::RecvError::Closed) => return,
            },
            _ = ping.tick() => match heard.elapsed() > 3 * PING {
                true => return,
                false => socket.send(Message::Ping(Bytes::new())).await,
            },
            message = socket.recv() => match message {
                Some(Ok(Message::Close(_)) | Err(_)) | None => return,
                Some(Ok(_)) => {
                    heard = Instant::now();
                    Ok(())
                }
            },
        };
        if sent.is_err() {
            return;
        }
    }
}
