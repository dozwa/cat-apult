//! Tauri-Hülle von SetpointCatapult: dünne Befehle über den Crates. Rechte und Prüfungen liegen im Kern.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
#[cfg(feature = "bridge")]
mod bridge;
mod commands;
mod keys;
#[cfg(target_os = "macos")]
mod menu;

use std::path::PathBuf;
use std::time::Duration;

use tauri::ipc::Invoke;
use tauri::{Manager, Runtime};
use tauri_plugin_window_state::StateFlags;

fn handler<R: Runtime>() -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        commands::window_ready,
        commands::pulse,
        commands::start,
        commands::sign_in,
        commands::key_backup,
        commands::key_restore,
        commands::server_set,
        commands::course,
        commands::course_create,
        commands::course_publish,
        commands::course_delete,
        commands::assignment_add,
        commands::join,
        commands::project_solo,
        commands::project_found,
        commands::project_continue,
        commands::project,
        commands::material_export,
        commands::step,
        commands::invite,
        commands::role_set,
        commands::member_remove,
        commands::throw,
        commands::enter,
        commands::withdraw,
        commands::try_out,
        commands::preview,
        commands::packet_submit,
        commands::packet_accept,
        commands::packet_return,
        commands::row_correct,
        commands::form_save,
        commands::solve,
        commands::analyse,
        commands::judge,
        commands::reveal,
        commands::stage_close,
        commands::stage_reopen,
        commands::stage_release,
        commands::hint_send,
        commands::scenario_assign,
        commands::lead_transfer,
        commands::mail_export,
        commands::mail_import,
        commands::problems,
    ]
}

fn main() {
    #[cfg(feature = "bridge")]
    if let Some(port) = std::env::var("SETPOINT_BRIDGE_PORT").ok().and_then(|p| p.parse().ok()) {
        return bridge::run(port);
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        // Größe und Lage merkt sich die App; sichtbar macht sie das Fenster selbst, sobald es gezeichnet ist.
        .plugin(
            tauri_plugin_window_state::Builder::new().with_state_flags(StateFlags::all() - StateFlags::VISIBLE).build(),
        )
        .setup(|app| {
            let dev = app.config().identifier.ends_with(".dev");
            // SETPOINT_DATA_DIR erlaubt eine zweite Person auf demselben Rechner (Entwicklung, Tests).
            let dir = match std::env::var_os("SETPOINT_DATA_DIR") {
                Some(dir) => PathBuf::from(dir),
                None => app.path().app_data_dir()?,
            };
            let state = app::App::open(&dir, dev)?;
            tauri::async_runtime::spawn(state.clone().keep_in_sync());
            app.manage(state);
            #[cfg(target_os = "macos")]
            menu::install(app)?;
            // Meldet sich die Oberfläche nicht, zeigt sich das Fenster trotzdem: Ein leeres Fenster ist besser als keins.
            if let Some(window) = app.get_webview_window("main") {
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(Duration::from_secs(4)).await;
                    if !window.is_visible().unwrap_or(true) {
                        let _ = window.show();
                    }
                });
            }
            Ok(())
        })
        .invoke_handler(handler())
        .run(tauri::generate_context!())
        .expect("SetpointCatapult konnte nicht starten");
}
