//! Menüleiste auf dem Mac, auf Deutsch. Unter Windows und Linux gibt es keine; alles darin steht auch im Fenster.

use tauri::menu::{
    AboutMetadata, Menu, MenuItem, PredefinedMenuItem as Item, Submenu, HELP_SUBMENU_ID, WINDOW_SUBMENU_ID,
};
use tauri::{App, Emitter};

pub fn install(app: &App) -> tauri::Result<()> {
    let h = app.handle();
    let name = app.package_info().name.clone();
    let line = || Item::separator(h);
    let about = AboutMetadata {
        name: Some(name.clone()),
        version: Some(app.package_info().version.to_string()),
        copyright: Some("MIT-Lizenz".into()),
        ..Default::default()
    };
    let menu = Menu::with_items(
        h,
        &[
            &Submenu::with_items(
                h,
                &name,
                true,
                &[
                    &Item::about(h, Some(&format!("Über {name}")), Some(about))?,
                    &line()?,
                    &MenuItem::with_id(h, "settings", "Einstellungen …", true, Some("CmdOrCtrl+,"))?,
                    &line()?,
                    &Item::services(h, Some("Dienste"))?,
                    &line()?,
                    &Item::hide(h, Some(&format!("{name} ausblenden")))?,
                    &Item::hide_others(h, Some("Andere ausblenden"))?,
                    &Item::show_all(h, Some("Alle einblenden"))?,
                    &line()?,
                    &Item::quit(h, Some(&format!("{name} beenden")))?,
                ],
            )?,
            &Submenu::with_items(h, "Ablage", true, &[&Item::close_window(h, Some("Fenster schließen"))?])?,
            &Submenu::with_items(
                h,
                "Bearbeiten",
                true,
                &[
                    &Item::undo(h, Some("Widerrufen"))?,
                    &Item::redo(h, Some("Wiederholen"))?,
                    &line()?,
                    &Item::cut(h, Some("Ausschneiden"))?,
                    &Item::copy(h, Some("Kopieren"))?,
                    &Item::paste(h, Some("Einsetzen"))?,
                    &Item::select_all(h, Some("Alles auswählen"))?,
                ],
            )?,
            &Submenu::with_items(
                h,
                "Darstellung",
                true,
                &[
                    &MenuItem::with_id(
                        h,
                        "lookup",
                        "Nachschlagen ein- oder ausblenden",
                        true,
                        Some("CmdOrCtrl+Alt+N"),
                    )?,
                    &line()?,
                    &Item::fullscreen(h, Some("Vollbild"))?,
                ],
            )?,
            &Submenu::with_id_and_items(
                h,
                WINDOW_SUBMENU_ID,
                "Fenster",
                true,
                &[&Item::minimize(h, Some("Im Dock ablegen"))?, &Item::maximize(h, Some("Zoomen"))?],
            )?,
            &Submenu::with_id_and_items(
                h,
                HELP_SUBMENU_ID,
                "Hilfe",
                true,
                &[&MenuItem::with_id(h, "help", "So funktioniert SetpointCatapult", true, None::<&str>)?],
            )?,
        ],
    )?;
    app.set_menu(menu)?;
    app.on_menu_event(|app, event| {
        let _ = app.emit("menu", event.id().as_ref());
    });
    Ok(())
}
