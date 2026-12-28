//! Befehle für die Oberfläche: dünne Hüllen über `sta-core` und `sta-lab`.

use std::io::Write;
use std::sync::Arc;

use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sta_core::{
    backup, restore, Assignment, Code, Correction, Identity, Joined, Options, PersonId, Role, Scenario, Skip, Stage,
    Template,
};
use sta_lab::{CourseLine, ProjectLine, ProjectView, Solved, StepView};
use tauri::{Runtime, State, WebviewWindow};
use uuid::Uuid;

use crate::app::{server_address, App, SyncStatus};

type Shared<'a> = State<'a, Arc<App>>;
type Answer<T> = Result<T, String>;

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Führt etwas auf dem Gerät aus und meldet die Änderung.
fn change<T>(app: &App, work: impl FnOnce(&sta_core::Device) -> sta_core::Result<T>) -> Answer<T> {
    let result = work(&*app.device()?).map_err(text);
    app.changed();
    result
}

#[derive(Serialize)]
pub struct Pulse {
    revision: u64,
    sync: SyncStatus,
    /// Umschläge, die noch nicht beim Server sind.
    unsent: u32,
}

#[derive(Serialize)]
pub struct Start {
    version: &'static str,
    signed_in: bool,
    name: String,
    server: Option<String>,
    /// Wann der Schlüssel zuletzt gesichert wurde.
    backed_up: bool,
    folder: String,
    courses: Vec<CourseLine>,
    projects: Vec<ProjectLine>,
}

#[derive(Serialize)]
pub struct CoursePage {
    course: CourseLine,
    code: Option<String>,
    server: Option<String>,
    /// Der Server kennt den Kurs.
    published: bool,
    projects: Vec<ProjectLine>,
}

#[derive(Serialize)]
pub struct Created {
    course: Uuid,
    /// Warum der Kurs noch nicht auf dem Server ist.
    problem: Option<String>,
}

#[derive(Deserialize)]
pub struct NewAssignment {
    title: String,
    template: Template,
    simulated: bool,
    options: Options,
}

impl NewAssignment {
    fn build(&self) -> Answer<Assignment> {
        Assignment::new(&self.title, self.template, self.simulated, self.options).map_err(text)
    }
}

/// Zeigt das Fenster, sobald die Oberfläche gezeichnet ist; bis dahin wäre es weiß.
#[tauri::command]
pub fn window_ready<R: Runtime>(window: WebviewWindow<R>) {
    let _ = window.show();
    let _ = window.set_focus();
}

#[tauri::command(async)]
pub fn pulse(app: Shared) -> Pulse {
    let unsent = app.device().ok().and_then(|d| d.unsent().ok()).unwrap_or(0);
    Pulse { revision: app.revision(), sync: app.status(), unsent }
}

#[tauri::command(async)]
pub fn start(app: Shared) -> Answer<Start> {
    let mut start = Start {
        version: env!("CARGO_PKG_VERSION"),
        signed_in: app.signed_in(),
        name: String::new(),
        server: app.server(),
        backed_up: false,
        folder: app.dir.display().to_string(),
        courses: Vec::new(),
        projects: Vec::new(),
    };
    if start.signed_in {
        let device = app.device()?;
        start.name = device.my_name().map_err(text)?.unwrap_or_default();
        start.backed_up = device.recall("backup").map_err(text)?.is_some();
        start.courses = sta_lab::courses(&device).map_err(text)?;
        start.projects = sta_lab::projects(&device).map_err(text)?;
    }
    Ok(start)
}

// ---------------------------------------------------------------- Person und Schlüssel

#[tauri::command(async)]
pub fn sign_in(app: Shared, name: String) -> Answer<()> {
    if name.trim().is_empty() {
        return Err("Bitte gib deinen Namen ein.".into());
    }
    if app.signed_in() {
        return change(&app, |d| d.set_my_name(&name));
    }
    let me = Identity::generate().map_err(text)?;
    app.keys.store(&me)?;
    app.start(me)?;
    change(&app, |d| d.set_my_name(&name))
}

#[tauri::command(async)]
pub fn key_backup(app: Shared, path: String, password: String) -> Answer<()> {
    let file = backup(app.device()?.identity(), &password).map_err(text)?;
    std::fs::write(&path, file).map_err(|e| format!("Die Sicherung lässt sich dort nicht speichern: {e}"))?;
    change(&app, |d| d.remember("backup", "1"))
}

#[tauri::command(async)]
pub fn key_restore(app: Shared, path: String, password: String, name: String) -> Answer<()> {
    if app.signed_in() {
        return Err("Auf diesem Rechner ist schon jemand angemeldet. Wiederherstellen geht nur vorher.".into());
    }
    if name.trim().is_empty() {
        return Err("Bitte gib deinen Namen ein.".into());
    }
    let file = std::fs::read_to_string(&path).map_err(|e| format!("Die Datei lässt sich nicht lesen: {e}"))?;
    let me = restore(&file, &password).map_err(text)?;
    app.keys.store(&me)?;
    app.start(me)?;
    change(&app, |d| d.set_my_name(&name).and_then(|()| d.remember("backup", "1")))
}

#[tauri::command(async)]
pub fn server_set(app: Shared, address: String) -> Answer<()> {
    app.set_server(&address)
}

// ---------------------------------------------------------------- Kurs

#[tauri::command(async)]
pub fn course(app: Shared, id: Uuid) -> Answer<CoursePage> {
    let server = app.server();
    let device = app.device()?;
    let course = sta_lab::courses(&device).map_err(text)?.into_iter().find(|c| c.id == id);
    let course = course.ok_or("Diesen Kurs gibt es auf diesem Gerät nicht.")?;
    let projects = sta_lab::projects(&device).map_err(text)?;
    Ok(CoursePage {
        code: if course.mine { device.course_code(&id).map_err(text)? } else { None },
        published: device.recall(&format!("unpublished:{id}")).map_err(text)?.is_none_or(|v| v.is_empty())
            && device.is_registered(&id).map_err(text)?.unwrap_or(true),
        server,
        projects: projects.into_iter().filter(|p| p.course == Some(id)).collect(),
        course,
    })
}

#[tauri::command]
pub async fn course_create(
    app: Shared<'_>,
    title: String,
    assignment: NewAssignment,
    server: String,
    token: String,
    ends: i64,
) -> Answer<Created> {
    let assignment = assignment.build()?;
    server_address(&server)?;
    if app.device()?.recall("backup").map_err(text)?.is_none() {
        return Err("Sichere zuerst deinen Schlüssel. Ohne ihn lässt sich der Kurs nicht mehr öffnen.".into());
    }
    app.set_server(&server)?;
    let (_, door) = change(&app, |d| {
        let name = d.my_name()?.unwrap_or_default();
        let made = d.create_course(&title, &name, vec![assignment])?;
        d.remember(&format!("unpublished:{}", made.1.course), "1")?;
        Ok(made)
    })?;
    let course = door.course;
    let problem = publish(&app, course, &token, ends).await.err();
    Ok(Created { course, problem })
}

async fn publish(app: &App, course: Uuid, token: &str, ends: i64) -> Answer<()> {
    let door = app.device()?.course_door(&course).map_err(text)?;
    app.client()?.create_course(token.trim(), ends, door).await.map_err(text)?;
    change(app, |d| d.remember(&format!("unpublished:{course}"), ""))
}

/// Meldet einen Kurs beim Server an, bei dem das vorher nicht geklappt hat.
#[tauri::command]
pub async fn course_publish(app: Shared<'_>, id: Uuid, token: String, ends: i64) -> Answer<()> {
    publish(&app, id, &token, ends).await
}

#[tauri::command(async)]
pub fn assignment_add(app: Shared, course: Uuid, assignment: NewAssignment) -> Answer<()> {
    let assignment = assignment.build()?;
    change(&app, |d| {
        d.add_assignment(&course, assignment)?;
        // Der Abgleich bringt die neue Tür zum Server, auch wenn er gerade nicht erreichbar ist.
        d.remember(&format!("door:{course}"), "1")
    })
}

/// Löscht den Kurs auf dem Server. Was auf den Laptops liegt, bleibt dort.
#[tauri::command]
pub async fn course_delete(app: Shared<'_>, id: Uuid) -> Answer<()> {
    app.client()?.delete_course(&id).await.map_err(text)?;
    app.changed();
    Ok(())
}

/// Tritt mit einem Kurs- oder Gruppencode bei.
#[tauri::command]
pub async fn join(app: Shared<'_>, code: String, server: Option<String>) -> Answer<Joined> {
    let code = Code::parse(&code).map_err(text)?;
    if let Some(server) = server.filter(|s| !s.trim().is_empty()) {
        app.set_server(&server)?;
    }
    let client = app.client()?;
    // Die Schlüsselableitung dauert einen Moment und gehört nicht in den Abgleich.
    let (code, key) = tauri::async_runtime::spawn_blocking(move || code.key().map(|key| (code, key)))
        .await
        .map_err(text)?
        .map_err(text)?;
    let document = client.knock(&code, &key).await.map_err(text)?;
    change(&app, |d| {
        let name = d.my_name()?.unwrap_or_default();
        let joined = d.enter(&code, &key, &document, &name)?;
        if let Joined::Group { project, group_name } = &joined {
            d.remember(&format!("arriving:{project}"), group_name)?;
        }
        Ok(joined)
    })
}

// ---------------------------------------------------------------- Projekt

#[tauri::command(async)]
pub fn project_solo(app: Shared, title: String, template: Template, simulated: bool) -> Answer<Uuid> {
    change(&app, |d| d.create_local_project(&sta_lab::solo(template, simulated)?, &title))
}

#[tauri::command(async)]
pub fn project_found(app: Shared, course: Uuid, assignment: Uuid, name: String) -> Answer<Uuid> {
    change(&app, |d| d.create_project(&course, &assignment, &name))
}

/// Dieselbe Gruppe beginnt ein weiteres Oberprojekt.
#[tauri::command(async)]
pub fn project_continue(app: Shared, project: Uuid, assignment: Uuid) -> Answer<Uuid> {
    change(&app, |d| d.continue_group(&project, &assignment))
}

#[tauri::command(async)]
pub fn project(app: Shared, id: Uuid) -> Answer<ProjectView> {
    sta_lab::project(&*app.device()?, &id).map_err(text)
}

/// Ein Diagramm, gezeichnet von der Oberfläche: Name ohne Endung, SVG als Text, PNG in Base64.
#[derive(Deserialize)]
pub struct Image {
    name: String,
    svg: String,
    png: String,
}

/// Material für den Bericht als ZIP.
#[tauri::command(async)]
pub fn material_export(app: Shared, project: Uuid, path: String, images: Vec<Image>) -> Answer<()> {
    let texts = sta_lab::export(&*app.device()?, &project).map_err(text)?;
    let file = pack(texts, images)?;
    std::fs::write(&path, file).map_err(|e| format!("Das Material lässt sich dort nicht speichern: {e}"))
}

fn pack(texts: Vec<sta_lab::File>, images: Vec<Image>) -> Answer<Vec<u8>> {
    let mut files: Vec<(String, Vec<u8>)> = texts.into_iter().map(|(name, t)| (name, t.into_bytes())).collect();
    for image in images {
        if !image.name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
            return Err("Ein Bild hat einen ungültigen Namen.".into());
        }
        let png = base64::engine::general_purpose::STANDARD.decode(image.png);
        files.push((format!("grafiken/{}.png", image.name), png.map_err(|_| "Ein Bild ist beschädigt.")?));
        files.push((format!("grafiken/svg/{}.svg", image.name), image.svg.into_bytes()));
    }
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, content) in files {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).map_err(text)?;
        zip.write_all(&content).map_err(text)?;
    }
    Ok(zip.finish().map_err(text)?.into_inner())
}

#[tauri::command(async)]
pub fn step(app: Shared, project: Uuid, step: String, all: bool) -> Answer<StepView> {
    sta_lab::step(&*app.device()?, &project, &step, all).map_err(text)
}

/// Neuer Gruppencode. Er gilt erst, wenn der Server die Tür hat.
#[tauri::command]
pub async fn invite(app: Shared<'_>, project: Uuid) -> Answer<String> {
    let client = app.client()?;
    let (code, door) = app.device()?.invite(&project).map_err(text)?;
    client.put_door(&door).await.map_err(text)?;
    Ok(code.to_string())
}

#[tauri::command(async)]
pub fn role_set(app: Shared, project: Uuid, person: PersonId, role: Role) -> Answer<()> {
    change(&app, |d| d.set_role(&project, &person, role))
}

#[tauri::command(async)]
pub fn member_remove(app: Shared, project: Uuid, person: PersonId) -> Answer<()> {
    change(&app, |d| d.remove_member(&project, &person))
}

// ---------------------------------------------------------------- Arbeitsschritte

#[tauri::command(async)]
pub fn throw(app: Shared, project: Uuid, step: String, all: bool) -> Answer<Vec<sta_lab::Draft>> {
    change(&app, |d| sta_lab::throw_next(d, &project, &step, all))
}

/// Trägt einen Messwert in den Entwurf ein. Ohne `mm`: Fehlwurf.
#[tauri::command(async)]
pub fn enter(app: Shared, project: Uuid, step: String, value: sta_lab::Draft) -> Answer<()> {
    change(&app, |d| sta_lab::enter(d, &project, &step, value))
}

#[tauri::command(async)]
pub fn withdraw(app: Shared, project: Uuid, step: String, number: u32, reading: u32) -> Answer<()> {
    change(&app, |d| sta_lab::withdraw(d, &project, &step, number, reading))
}

/// Probewurf mit dem simulierten Katapult, außerhalb des Protokolls. In cm.
#[tauri::command(async)]
pub fn try_out(app: Shared, project: Uuid, values: Value, series: String, number: u32) -> Answer<f64> {
    let state = app.device()?.state(&project).map_err(text)?;
    sta_lab::try_out(&state, &values, &series, number).map_err(text)
}

/// Was ein Versuchsplan bedeutet, bevor er festliegt.
#[tauri::command(async)]
pub fn preview(app: Shared, project: Uuid, form: Value) -> Answer<sta_lab::Preview> {
    let state = app.device()?.state(&project).map_err(text)?;
    sta_lab::preview(&state, &form).map_err(text)
}

#[tauri::command(async)]
pub fn packet_submit(app: Shared, project: Uuid, step: String) -> Answer<usize> {
    change(&app, |d| sta_lab::submit(d, &project, &step))
}

#[tauri::command(async)]
pub fn packet_accept(app: Shared, project: Uuid, packet: Uuid) -> Answer<()> {
    change(&app, |d| d.accept_packet(&project, &packet))
}

#[tauri::command(async)]
pub fn packet_return(app: Shared, project: Uuid, packet: Uuid, note: String) -> Answer<()> {
    change(&app, |d| d.return_packet(&project, &packet, &note))
}

#[tauri::command(async)]
pub fn row_correct(
    app: Shared,
    project: Uuid,
    step: String,
    number: u32,
    reading: u32,
    to: Correction,
    reason: String,
) -> Answer<()> {
    change(&app, |d| d.correct_row(&project, &step, (number, reading), to, &reason))
}

#[tauri::command(async)]
pub fn form_save(app: Shared, project: Uuid, step: String, values: Value) -> Answer<()> {
    change(&app, |d| sta_lab::save_form(d, &project, &step, values))
}

#[tauri::command(async)]
pub fn solve(app: Shared, project: Uuid, values: Vec<f64>, free: usize) -> Answer<Solved> {
    let state = app.device()?.state(&project).map_err(text)?;
    sta_lab::solve(&state, &values, free).map_err(text)
}

#[tauri::command(async)]
pub fn analyse(app: Shared, project: Uuid, step: String) -> Answer<()> {
    change(&app, |d| sta_lab::run(d, &project, &step))
}

#[tauri::command(async)]
pub fn judge(app: Shared, project: Uuid, judgement: String, choice: String, reason: String) -> Answer<()> {
    change(&app, |d| d.judge(&project, &judgement, &choice, &reason))
}

#[tauri::command(async)]
pub fn reveal(app: Shared, project: Uuid, judgement: String, skipped: Vec<Skip>) -> Answer<()> {
    change(&app, |d| d.reveal(&project, &judgement, skipped))
}

#[tauri::command(async)]
pub fn stage_close(app: Shared, project: Uuid, stage: Stage) -> Answer<()> {
    change(&app, |d| sta_lab::close(d, &project, stage))
}

#[tauri::command(async)]
pub fn stage_reopen(app: Shared, project: Uuid, stage: Stage, reason: String) -> Answer<()> {
    change(&app, |d| d.reopen_stage(&project, stage, &reason))
}

// ---------------------------------------------------------------- Kursleitung

#[tauri::command(async)]
pub fn stage_release(app: Shared, project: Uuid, stage: Stage) -> Answer<()> {
    change(&app, |d| d.release_stage(&project, stage))
}

#[tauri::command(async)]
pub fn hint_send(app: Shared, project: Uuid, step: Option<String>, message: String) -> Answer<()> {
    change(&app, |d| d.send_hint(&project, step.as_deref(), &message))
}

#[tauri::command(async)]
pub fn scenario_assign(app: Shared, project: Uuid, scenario: Scenario) -> Answer<()> {
    change(&app, |d| d.assign_scenario(&project, scenario))
}

#[tauri::command(async)]
pub fn lead_transfer(app: Shared, project: Uuid, to: PersonId, reason: String) -> Answer<()> {
    change(&app, |d| d.transfer_lead(&project, &to, &reason))
}

// ---------------------------------------------------------------- Dateien und Fehler

#[tauri::command(async)]
pub fn mail_export(app: Shared, path: String) -> Answer<()> {
    let file = app.device()?.export_file().map_err(text)?;
    std::fs::write(&path, file).map_err(|e| format!("Die Datei lässt sich dort nicht speichern: {e}"))
}

#[tauri::command(async)]
pub fn mail_import(app: Shared, path: String) -> Answer<usize> {
    let file = std::fs::read_to_string(&path).map_err(|e| format!("Die Datei lässt sich nicht lesen: {e}"))?;
    change(&app, |d| d.import_file(&file))
}

#[tauri::command(async)]
pub fn problems(app: Shared) -> Answer<Vec<(String, String)>> {
    app.device()?.problems().map_err(text)
}
