//! Der echte Server im selben Prozess, sechs Geräte mit dem echten Netzteil.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Duration;

use rusqlite::Connection;
use serde_json::json;
use sta_core::*;
use sta_server::{Db, Server};
use sta_sync::{Client, Error};
use uuid::Uuid;

const TOKEN: &str = "nur-fuer-den-test-0123456789";
const OPTIONS: Options = Options { hints: true, transfer: true, release: false, scenarios: true };
const NAMES: [&str; 5] = ["Ada Projektleitung", "Ben Dokumentation", "Cem Dokumentation", "Dana Mitglied", "Eli Fremd"];

struct Running {
    base: String,
    server: Server,
    file: std::path::PathBuf,
    _dir: tempfile::TempDir,
}

async fn start() -> Running {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("server.sqlite");
    let server = Server::new(Db::open(Connection::open(&file).unwrap()).unwrap(), TOKEN.into());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let router = server.router();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    Running { base, server, file, _dir: dir }
}

struct Laptop {
    device: Mutex<Device>,
    client: Client,
}

impl Laptop {
    fn new(base: &str) -> Laptop {
        let me = Identity::generate().unwrap();
        let client = Client::new(base, &me).unwrap();
        Laptop { device: Mutex::new(Device::open(me, Connection::open_in_memory().unwrap()).unwrap()), client }
    }

    fn id(&self) -> PersonId {
        self.on(|d| d.identity().id().clone())
    }

    fn on<T>(&self, work: impl FnOnce(&Device) -> T) -> T {
        work(&self.device.lock().unwrap())
    }

    async fn sync(&self) -> bool {
        self.client.sync(&self.device).await.unwrap()
    }

    async fn enter(&self, code: &Code, name: &str) -> Joined {
        // Wie abgetippt, nicht als Kopie
        let code = Code::parse(&code.to_string().to_lowercase()).unwrap();
        let key = code.key().unwrap();
        let document = self.client.knock(&code, &key).await.unwrap();
        self.on(|d| d.enter(&code, &key, &document, name)).unwrap()
    }
}

async fn settle(laptops: &[&Laptop]) {
    // Zwei stille Runden: In der ersten kann das letzte Gerät noch etwas abgeschickt haben.
    let mut quiet = 0;
    for _ in 0..30 {
        let mut news = false;
        for l in laptops {
            news |= l.sync().await;
        }
        quiet = if news { 0 } else { quiet + 1 };
        if quiet == 2 {
            return;
        }
    }
    panic!("Die Geräte kommen nicht zur Ruhe.");
}

fn in_a_month() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64 + 30 * 86_400
}

struct Class {
    run: Running,
    leader: Laptop,
    group: Vec<Laptop>,
    stranger: Laptop,
    course: Uuid,
    project: Uuid,
}

async fn class() -> Class {
    let run = start().await;
    let leader = Laptop::new(&run.base);
    let exercise = Assignment::new("Übung am Simulator", Template::Short, true, OPTIONS).unwrap();
    let (code, door) =
        leader.on(|d| d.create_course("Qualität Frühjahr", "Kim Kursleitung", vec![exercise.clone()])).unwrap();
    let wrong = leader.client.create_course("falsch", in_a_month(), door.clone()).await;
    assert!(matches!(wrong, Err(Error::Refused { status: 403, .. })));
    leader.client.create_course(TOKEN, in_a_month(), door.clone()).await.unwrap();

    let group: Vec<Laptop> = (0..4).map(|_| Laptop::new(&run.base)).collect();
    let stranger = Laptop::new(&run.base);
    group[0].enter(&code, NAMES[0]).await;
    stranger.enter(&code, NAMES[4]).await;
    let project = group[0].on(|d| d.create_project(&door.course, &exercise.id, "Gruppe Blau")).unwrap();
    stranger.on(|d| d.create_project(&door.course, &exercise.id, "Gruppe Rot")).unwrap();
    let (invite, invite_door) = group[0].on(|d| d.invite(&project)).unwrap();
    group[0].client.put_door(&invite_door).await.unwrap();
    for i in 1..4 {
        assert!(matches!(group[i].enter(&invite, NAMES[i]).await, Joined::Group { .. }));
    }
    let c = Class { run, leader, group, stranger, course: door.course, project };
    c.settle().await;
    for i in [1, 2] {
        let id = c.group[i].id();
        c.group[0].on(|d| d.set_role(&project, &id, Role::Documentation)).unwrap();
    }
    c.settle().await;
    c
}

impl Class {
    async fn settle(&self) {
        let mut all: Vec<&Laptop> = self.group.iter().collect();
        all.extend([&self.leader, &self.stranger]);
        settle(&all).await;
    }

    fn assert_equal(&self) -> State {
        let state = self.group[0].on(|d| d.state(&self.project)).unwrap();
        let expected = serde_json::to_value(&state).unwrap();
        for l in self.group.iter().skip(1).chain([&self.leader]) {
            let other = serde_json::to_value(l.on(|d| d.state(&self.project)).unwrap()).unwrap();
            assert!(other == expected, "Ein Gerät hat einen anderen Stand");
        }
        assert!(self.stranger.on(|d| d.state(&self.project)).is_err());
        state
    }
}

fn rows(from: u32, to: u32) -> Vec<Row> {
    (from..=to)
        .map(|n| Row { number: n, reading: 0, mm: Some(7770 + i64::from(n)), note: "Wurfnotiz".into() })
        .collect()
}

fn results() -> BTreeMap<String, i64> {
    BTreeMap::from([("mean".into(), 777_123)])
}

#[tokio::test(flavor = "multi_thread")]
async fn a_class_works_through_the_exercise_and_the_server_learns_nothing() {
    let c = class().await;
    let (p, lead, doc) = (c.project, &c.group[0], &c.group[1]);
    let packet = doc.on(|d| d.submit_packet(&p, "baseline", rows(1, 5))).unwrap();
    c.settle().await;
    lead.on(|d| {
        d.accept_packet(&p, &packet)?;
        d.run_analysis(&p, "baseline", "0.1.0", results())?;
        d.close_stage(&p, Stage::Measure)?;
        d.submit_packet(&p, "trials", rows(1, 12))?;
        d.save_form(&p, "hand_effects", json!({"notiz": "Formulartext"}))?;
        d.run_analysis(&p, "model", "0.1.0", results())?;
        d.close_stage(&p, Stage::Analyze)?;
        d.save_form(&p, "setting", json!({"winkel": 1000}))?;
        d.run_analysis(&p, "forecast", "0.1.0", results())?;
        d.submit_packet(&p, "confirmation", rows(1, 5))?;
        d.run_analysis(&p, "confirmation", "0.1.0", results())
    })
    .unwrap();
    c.settle().await;
    let judgement = c.assert_equal().judgement("confirmation").unwrap().id.clone();
    for l in &c.group {
        l.on(|d| d.judge(&p, &judgement, "Urteilstext", "Begründungstext")).unwrap();
    }
    c.settle().await;
    lead.on(|d| d.reveal(&p, &judgement, vec![])).unwrap();
    c.settle().await;
    let state = c.assert_equal();
    assert_eq!(state.judgement("confirmation").unwrap().disclosed.len(), 4);
    c.leader.on(|d| d.send_hint(&p, None, "Hinweistext")).unwrap();
    c.settle().await;
    c.assert_equal();

    // Alles, was der Server auf der Platte hat, einschließlich der noch nicht eingearbeiteten Änderungen
    let mut disk = Vec::new();
    for entry in std::fs::read_dir(c.run.file.parent().unwrap()).unwrap() {
        disk.extend(std::fs::read(entry.unwrap().path()).unwrap());
    }
    let holds = |text: &str| disk.windows(text.len()).any(|w| w == text.as_bytes());
    assert!(holds(lead.id().as_str()), "die Suche findet, was da sein muss");
    let words = ["Gruppe Blau", "Kim Kursleitung", "Qualität", "Übung", "Wurfnotiz", "Formulartext", "Urteilstext"];
    for word in NAMES.into_iter().chain(words).chain(["Begründungstext", "Hinweistext", "baseline", "7771", "777123"])
    {
        assert!(!holds(word), "„{word}“ steht im Klartext auf dem Server");
    }
    for l in c.group.iter().chain([&c.leader, &c.stranger]) {
        assert_eq!(l.on(|d| d.problems()).unwrap(), []);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lead_who_was_offline_comes_back_after_a_handover() {
    let c = class().await;
    let p = c.project;
    let waiting = c.group[1].on(|d| d.submit_packet(&p, "baseline", rows(1, 3))).unwrap();
    c.group[1].sync().await;
    c.group[0].sync().await;
    // Die alte Leitung übernimmt noch, aber ihr WLAN ist weg
    c.group[0].on(|d| d.accept_packet(&p, &waiting)).unwrap();
    let new = c.group[2].id();
    c.leader.on(|d| d.transfer_lead(&p, &new, "Laptop ausgefallen")).unwrap();
    settle(&[&c.leader, &c.group[1], &c.group[2], &c.group[3]]).await;
    c.group[2].on(|d| d.accept_packet(&p, &waiting)).unwrap();
    c.settle().await;
    let state = c.assert_equal();
    assert_eq!((state.lead(), state.rows["baseline"].len()), (&new, 3));
    assert_eq!(c.group[0].on(|d| d.discarded(&p)).unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_bell_rings_only_for_the_recipient() {
    let c = class().await;
    let mut lead_bell = c.group[0].client.listen().await.unwrap();
    let mut other_bell = c.stranger.client.listen().await.unwrap();
    c.group[1].on(|d| d.submit_packet(&c.project, "baseline", rows(1, 1))).unwrap();
    c.group[1].sync().await;
    tokio::time::timeout(Duration::from_secs(5), lead_bell.ring()).await.expect("es klingelt").unwrap();
    assert!(tokio::time::timeout(Duration::from_millis(300), other_bell.ring()).await.is_err());
    assert!(c.group[0].sync().await);
}

/// Geben viele zugleich ab, genügt der Projektleitung einmal Abholen.
#[tokio::test(flavor = "multi_thread")]
async fn one_visit_answers_many_rings() {
    let c = class().await;
    let mut bell = c.group[0].client.listen().await.unwrap();
    for n in 1..=5 {
        c.group[1].on(|d| d.submit_packet(&c.project, "baseline", rows(n, n))).unwrap();
        c.group[1].sync().await;
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    tokio::time::timeout(Duration::from_secs(5), bell.ring()).await.expect("es klingelt").unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    bell.hush();
    assert!(tokio::time::timeout(Duration::from_millis(300), bell.ring()).await.is_err(), "der Rest ist schon da");
    c.group[0].sync().await;
    assert_eq!(c.group[0].on(|d| d.pending(&c.project)).unwrap().len(), 5);
    c.group[1].on(|d| d.submit_packet(&c.project, "baseline", rows(6, 6))).unwrap();
    c.group[1].sync().await;
    tokio::time::timeout(Duration::from_secs(5), bell.ring()).await.expect("die Leitung lebt noch").unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn only_signed_fresh_requests_from_the_course_get_through() {
    let c = class().await;
    let http = reqwest::Client::new();
    let url = format!("{}/v1/umschlaege?nach=0", c.run.base);
    assert_eq!(http.get(&url).send().await.unwrap().status(), 401);

    let me = Identity::generate().unwrap();
    let now = in_a_month() - 30 * 86_400;
    let send = |headers: [(&'static str, String); 4], url: String| {
        headers.into_iter().fold(http.get(url), |r, (k, v)| r.header(k, v)).send()
    };
    let headers = wire::sign(&me, "GET", "/v1/umschlaege?nach=0", b"", now).unwrap();
    assert_eq!(send(headers.clone(), url.clone()).await.unwrap().status(), 200);
    assert_eq!(send(headers.clone(), url.clone()).await.unwrap().status(), 401, "dieselbe Anfrage noch einmal");
    let other = wire::sign(&me, "GET", "/v1/umschlaege?nach=0", b"", now).unwrap();
    assert_eq!(send(other, url.replace("=0", "=1")).await.unwrap().status(), 401, "anderer Pfad");
    let old = wire::sign(&me, "GET", "/v1/umschlaege?nach=0", b"", now - 3600).unwrap();
    assert_eq!(send(old, url.clone()).await.unwrap().status(), 401, "falsche Uhrzeit");

    // Wer nicht im Kurs ist, kann niemandem etwas schicken und keine Tür öffnen
    let outsider = Laptop::new(&c.run.base);
    let envelope = Envelope { id: Uuid::new_v4(), to: c.group[0].id(), sealed: "AAAA".into() };
    assert_eq!(outsider.client.post(vec![envelope]).await.unwrap().refused.len(), 1);
    let door =
        Door { course: c.course, locator: "0000".into(), gate: "x".into(), document: "x".into(), hours: Some(1) };
    assert!(matches!(outsider.client.put_door(&door).await, Err(Error::Refused { status: 403, .. })));
    // Und wer drin ist, legt keinen dauerhaften Code an und löscht den Kurs nicht
    let forever = Door { hours: None, ..door };
    assert!(matches!(c.group[0].client.put_door(&forever).await, Err(Error::Refused { status: 403, .. })));
    assert!(matches!(c.group[0].client.delete_course(&c.course).await, Err(Error::Refused { status: 403, .. })));

    // Raten: nach zehn falschen Codes ist für dieses Gerät Pause, für andere nicht
    let guess = Code::generate().unwrap();
    let key = guess.key().unwrap();
    for _ in 0..10 {
        assert!(matches!(outsider.client.knock(&guess, &key).await, Err(Error::Refused { status: 404, .. })));
    }
    assert!(matches!(outsider.client.knock(&guess, &key).await, Err(Error::Refused { status: 429, .. })));
    assert!(matches!(c.group[1].client.knock(&guess, &key).await, Err(Error::Refused { status: 404, .. })));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_deleted_course_is_gone_from_the_server_but_not_from_the_laptops() {
    let c = class().await;
    assert_eq!(c.group[0].on(|d| d.is_registered(&c.course)).unwrap(), Some(true));
    c.leader.client.delete_course(&c.course).await.unwrap();
    assert!(c.group[0].client.fetch(0).await.unwrap().envelopes.is_empty());
    c.run.server.clean();
    assert!(c.group[0].on(|d| d.state(&c.project)).is_ok());
    // Weiterarbeiten geht; die Umschläge nimmt niemand mehr an, und das steht im Gerät
    c.group[0].on(|d| d.submit_packet(&c.project, "baseline", rows(1, 1))).unwrap();
    assert!(c.group[0].sync().await, "das Gerät bemerkt die Löschung");
    assert_eq!(c.group[0].on(|d| d.is_registered(&c.course)).unwrap(), Some(false));
    assert_eq!(c.group[0].on(|d| d.problems()).unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_server_counts_from_one_and_nobody_misses_anything() {
    let c = class().await;
    assert!(c.group[0].on(|d| d.cursor()).unwrap() > 1);
    let second = start().await;
    let me = c.group[0].on(|d| d.identity().clone());
    let client = Client::new(&second.base, &me).unwrap();
    let leader = Laptop::new(&second.base);
    let (code, door) = leader.on(|d| d.create_course("Neuer Kurs", "Kim", vec![])).unwrap();
    leader.client.create_course(TOKEN, in_a_month(), door).await.unwrap();
    client.knock(&code, &code.key().unwrap()).await.unwrap();
    let envelope = Envelope { id: Uuid::new_v4(), to: me.id().clone(), sealed: "AAAA".into() };
    leader.client.post(vec![envelope]).await.unwrap();
    assert!(client.sync(&c.group[0].device).await.unwrap(), "der erste Umschlag des neuen Servers kommt an");
    assert_eq!(c.group[0].on(|d| d.cursor()).unwrap(), 1);
}
