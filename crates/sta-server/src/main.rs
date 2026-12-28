//! Startet die Poststelle. Einstellungen kommen aus der Umgebung:
//! `SETPOINT_TOKEN` (Zugangswort für Kursleitungen, mindestens 24 Zeichen), `SETPOINT_DB` (Datei, Vorgabe
//! `/data/setpointcatapult.sqlite`), `SETPOINT_ADRESSE` (Vorgabe `0.0.0.0:8080`).
//! `sta-server --pruefen` fragt den laufenden Dienst und endet mit 0, wenn er antwortet.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use sta_server::{Db, Server};

type Failure = Box<dyn std::error::Error>;

fn setting(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.into())
}

fn check(address: &str) -> Result<(), Failure> {
    let port = address.rsplit(':').next().unwrap_or("8080");
    let mut stream = TcpStream::connect(format!("127.0.0.1:{port}"))?;
    stream.set_read_timeout(Some(Duration::from_secs(3)))?;
    stream.write_all(b"GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer)?;
    match answer.starts_with("HTTP/1.1 200") {
        true => Ok(()),
        false => Err("Der Dienst antwortet nicht richtig.".into()),
    }
}

#[tokio::main]
async fn main() -> Result<(), Failure> {
    let address = setting("SETPOINT_ADRESSE", "0.0.0.0:8080");
    if std::env::args().nth(1).as_deref() == Some("--pruefen") {
        return check(&address);
    }
    let token = setting("SETPOINT_TOKEN", "");
    if token.chars().count() < 24 {
        return Err("SETPOINT_TOKEN fehlt oder ist kürzer als 24 Zeichen.".into());
    }
    let server = Server::new(
        Db::open(rusqlite::Connection::open(setting("SETPOINT_DB", "/data/setpointcatapult.sqlite"))?)?,
        token,
    );
    let cleaning = server.clone();
    tokio::spawn(async move {
        let mut hourly = tokio::time::interval(Duration::from_secs(3600));
        loop {
            hourly.tick().await;
            cleaning.clean();
        }
    });
    let listener = tokio::net::TcpListener::bind(&address).await?;
    println!("SetpointCatapult-Server {} auf {address}", env!("CARGO_PKG_VERSION"));
    axum::serve(listener, server.router()).with_graceful_shutdown(stop()).await?;
    Ok(())
}

async fn stop() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        if let Ok(mut term) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = term.recv() => return,
                _ = tokio::signal::ctrl_c() => return,
            }
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}
