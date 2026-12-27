//! Lasttest: ein Kurs von einem Anschluss aus.
//!
//!   STATAPULT_TOKEN=… cargo run --release -p sta-server --example load -- https://… [Geräte] [Ruhe in Sekunden]
//!
//! Alle Geräte treten gleichzeitig bei und öffnen ihre Klingelleitung. Danach schickt jedes in mehreren Runden drei
//! Umschläge an andere. Nach einer Ruhephase, in der nur die Pings laufen, folgt noch eine Runde. Am Ende wird der
//! Kurs gelöscht. Der Test endet mit einem Fehler, wenn ein Umschlag oder eine Leitung verloren geht.

use std::time::{Duration, Instant};

use sta_core::wire::BATCH;
use sta_core::{Assignment, Code, Device, Envelope, Identity, Options, PersonId, Template};
use sta_sync::{Bell, Client};
use tokio::task::JoinSet;
use uuid::Uuid;

type Failure = Box<dyn std::error::Error + Send + Sync>;
const ROUNDS: usize = 10;
const EACH: usize = 3;

struct Seat {
    client: Client,
    id: PersonId,
    bell: Bell,
    cursor: i64,
    /// Längste Pause zwischen dem Beginn einer Runde und dem letzten eigenen Umschlag.
    slowest: Duration,
}

impl Seat {
    async fn join(base: String, code: Code) -> Result<Seat, Failure> {
        let me = Identity::generate()?;
        let client = Client::new(&base, &me)?;
        client.knock(&code, &code.key()?).await?;
        let bell = client.listen().await?;
        Ok(Seat { client, id: me.id().clone(), bell, cursor: 0, slowest: Duration::ZERO })
    }

    async fn round(mut self, to: Vec<PersonId>) -> Result<Seat, Failure> {
        let start = Instant::now();
        let envelopes =
            to.into_iter().map(|to| Envelope { id: Uuid::new_v4(), to, sealed: "A".repeat(2000) }).collect();
        let refused = self.client.post(envelopes).await?.refused;
        if !refused.is_empty() {
            return Err("Der Server hat Umschläge abgewiesen.".into());
        }
        let mut got = 0;
        while got < EACH {
            let mail = self.client.fetch(self.cursor).await?.envelopes;
            got += mail.len();
            self.cursor = mail.last().map_or(self.cursor, |m| m.0);
            if got < EACH && mail.len() < BATCH as usize {
                tokio::time::timeout(Duration::from_secs(20), self.bell.ring())
                    .await
                    .map_err(|_| "Es hat 20 Sekunden nicht geklingelt, obwohl noch etwas fehlt.")??;
            }
        }
        self.slowest = self.slowest.max(start.elapsed());
        Ok(self)
    }

    /// Hält die Leitung offen, ohne dass etwas kommt.
    async fn rest(mut self, time: Duration) -> Result<Seat, Failure> {
        let end = Instant::now() + time;
        while let Some(left) = end.checked_duration_since(Instant::now()) {
            // Eine Klingel kann noch von der letzten Runde stammen. Ein Fehler heißt: Leitung verloren.
            if let Ok(rung) = tokio::time::timeout(left, self.bell.ring()).await {
                rung?;
            }
        }
        Ok(self)
    }
}

async fn all(mut tasks: JoinSet<Result<(usize, Seat), Failure>>) -> Result<Vec<Seat>, Failure> {
    let mut seats = Vec::new();
    while let Some(done) = tasks.join_next().await {
        seats.push(done??);
    }
    seats.sort_by_key(|(i, _)| *i);
    Ok(seats.into_iter().map(|(_, s)| s).collect())
}

async fn round(seats: Vec<Seat>, shift: usize) -> Result<Vec<Seat>, Failure> {
    let ids: Vec<PersonId> = seats.iter().map(|s| s.id.clone()).collect();
    let mut tasks = JoinSet::new();
    for (i, seat) in seats.into_iter().enumerate() {
        let to = (1..=EACH).map(|k| ids[(i + k + shift) % ids.len()].clone()).collect();
        tasks.spawn(async move { Ok((i, seat.round(to).await?)) });
    }
    all(tasks).await
}

async fn run(base: &str, code: &Code, count: usize, quiet: u64) -> Result<(), Failure> {
    let start = Instant::now();
    let mut tasks = JoinSet::new();
    for i in 0..count {
        let (base, code) = (base.to_string(), code.clone());
        tasks.spawn(async move { Ok((i, Seat::join(base, code).await?)) });
    }
    let mut seats = all(tasks).await?;
    println!("{count} Geräte beigetreten in {:.1} s", start.elapsed().as_secs_f64());
    for r in 0..ROUNDS {
        seats = round(seats, r).await?;
    }
    let slowest = seats.iter().map(|s| s.slowest).max().unwrap_or_default();
    println!("{} Umschläge angekommen, langsamste Runde {} ms", count * EACH * ROUNDS, slowest.as_millis());
    let mut tasks = JoinSet::new();
    for (i, seat) in seats.into_iter().enumerate() {
        tasks.spawn(async move { Ok((i, seat.rest(Duration::from_secs(quiet)).await?)) });
    }
    round(all(tasks).await?, 0).await?;
    println!("Nach {quiet} s Ruhe sind alle Leitungen noch offen");
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Failure> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let base = args.first().ok_or("Adresse des Servers fehlt.")?;
    let count = args.get(1).map_or(Ok(40), |a| a.parse())?;
    let quiet = args.get(2).map_or(Ok(180), |a| a.parse())?;
    if count <= EACH + ROUNDS {
        return Err("Der Test braucht mehr Geräte.".into());
    }
    let token = std::env::var("STATAPULT_TOKEN").map_err(|_| "STATAPULT_TOKEN fehlt.")?;
    let me = Identity::generate()?;
    let leader = Client::new(base, &me)?;
    let (code, door) = {
        let device = Device::open(me, rusqlite::Connection::open_in_memory()?)?;
        let assignment = Assignment::new("Lasttest", Template::Short, true, Options::default())?;
        device.create_course("Lasttest", "Lasttest", vec![assignment])?
    };
    leader.create_course(&token, 0, door.clone()).await?;
    let result = run(base, &code, count, quiet).await;
    leader.delete_course(&door.course).await?;
    result
}
