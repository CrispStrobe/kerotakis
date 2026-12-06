use tauri::menu::{
    Menu, MenuItem, PredefinedMenuItem, Submenu, HELP_SUBMENU_ID, WINDOW_SUBMENU_ID,
};
use tauri::{AppHandle, Emitter, Manager, Wry};

pub fn build(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    build_localized(app, "en")
}

fn build_localized(app: &AppHandle, locale: &str) -> tauri::Result<Menu<Wry>> {
    let dictionary: serde_json::Value = match locale {
        "de" => serde_json::from_str(include_str!("../../src/locales/de.json")).unwrap_or_default(),
        "fr" => serde_json::from_str(include_str!("../../src/locales/fr.json")).unwrap_or_default(),
        _ => serde_json::Value::Null,
    };
    let text = |label: &'static str| {
        dictionary["messages"][label]
            .as_str()
            .or_else(|| dictionary[label].as_str())
            .filter(|value| !value.is_empty())
            .unwrap_or(label)
    };
    let action = |id: &str, label, accelerator: Option<&str>| {
        MenuItem::with_id(
            app,
            format!("bench-menu-{id}"),
            text(label),
            true,
            accelerator,
        )
    };
    let separator = || PredefinedMenuItem::separator(app);
    let about = action("about", "About Kerotakis", None)?;
    let menu = Menu::new(app)?;
    #[cfg(target_os = "macos")]
    menu.append(&Submenu::with_items(
        app,
        "Kerotakis",
        true,
        &[
            &about,
            &separator()?,
            &PredefinedMenuItem::services(app, None)?,
            &separator()?,
            &PredefinedMenuItem::hide(app, None)?,
            &PredefinedMenuItem::hide_others(app, None)?,
            &PredefinedMenuItem::show_all(app, None)?,
            &separator()?,
            &PredefinedMenuItem::quit(app, None)?,
        ],
    )?)?;
    let file = Submenu::with_items(
        app,
        text("File"),
        true,
        &[
            &action("open", "Open…", Some("CmdOrCtrl+O"))?,
            &action("append", "Append to Current Bench…", None)?,
            &separator()?,
            &action("save", "Save", Some("CmdOrCtrl+S"))?,
            &action("save-as", "Save As…", Some("CmdOrCtrl+Shift+S"))?,
            &action("save-session", "Save Session…", None)?,
            &separator()?,
            &Submenu::with_items(
                app,
                text("Share"),
                true,
                &[
                    &action("share-lab", "Lab File…", None)?,
                    &action("share-session", "Session…", None)?,
                    &action("share-notebook", "Notebook…", None)?,
                ],
            )?,
            &action("save-notebook", "Save Notebook…", None)?,
            &action("print", "Print Notebook…", Some("CmdOrCtrl+P"))?,
            &separator()?,
            &PredefinedMenuItem::close_window(app, None)?,
            #[cfg(not(target_os = "macos"))]
            &PredefinedMenuItem::quit(app, None)?,
        ],
    )?;
    menu.append(&file)?;
    menu.append(&Submenu::with_items(
        app,
        text("Edit"),
        true,
        &[
            &PredefinedMenuItem::undo(app, None)?,
            &PredefinedMenuItem::redo(app, None)?,
            &separator()?,
            &PredefinedMenuItem::cut(app, None)?,
            &PredefinedMenuItem::copy(app, None)?,
            &PredefinedMenuItem::paste(app, None)?,
            &PredefinedMenuItem::select_all(app, None)?,
            &separator()?,
            &action("bench-undo", "Undo Bench Step", None)?,
            &action("bench-redo", "Redo Bench Step", None)?,
        ],
    )?)?;
    menu.append(&Submenu::with_items(
        app,
        text("View"),
        true,
        &[
            &action("bench", "Workspace", None)?,
            &action("cabinet", "Cabinet", None)?,
            &action("journal", "Journal", None)?,
            #[cfg(target_os = "macos")]
            &PredefinedMenuItem::fullscreen(app, None)?,
        ],
    )?)?;
    menu.append(&Submenu::with_items(
        app,
        text("Lab"),
        true,
        &[
            &action("lessons", "Mission Control", None)?,
            &action("experiments", "Research Library", None)?,
            &action("elements", "Periodic Table", None)?,
            &separator()?,
            &action("studies", "Studies", None)?,
            &action("report", "Lab Report", None)?,
            &action("console", "Command Line", Some("CmdOrCtrl+K"))?,
        ],
    )?)?;
    menu.append(&Submenu::with_id_and_items(
        app,
        WINDOW_SUBMENU_ID,
        text("Window"),
        true,
        &[
            &PredefinedMenuItem::minimize(app, None)?,
            &PredefinedMenuItem::maximize(app, None)?,
        ],
    )?)?;
    menu.append(&Submenu::with_id_and_items(
        app,
        HELP_SUBMENU_ID,
        text("Help"),
        true,
        &[
            &action("help", "Kerotakis Help", None)?,
            #[cfg(not(target_os = "macos"))]
            &about,
        ],
    )?)?;
    Ok(menu)
}

#[tauri::command]
pub fn set_desktop_menu_locale(app: AppHandle, locale: String) -> Result<(), String> {
    let menu = build_localized(&app, &locale).map_err(|error| error.to_string())?;
    app.set_menu(menu).map_err(|error| error.to_string())?;
    Ok(())
}

pub fn dispatch(app: &AppHandle, event: tauri::menu::MenuEvent) {
    let id: &str = event.id().as_ref();
    if let Some(command) = id.strip_prefix("bench-menu-") {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.emit("bench-menu-command", command);
        }
    }
}
