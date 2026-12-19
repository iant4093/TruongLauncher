//! TruongLauncher's own items in the shared tray menu (`tray.rs`): how many updates wait, and
//! an "Open App" submenu with every installed app. Open and Quit come from `tray.rs`.
use crate::apps::Launcher;
use crate::tray::{self, Item};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};

const UPDATES_ID: &str = "updates";
const APP_PREFIX: &str = "app:";

fn items(installed: &[(&str, &str)], updates: usize) -> Vec<Item> {
    let label = match updates {
        0 => "All apps are up to date".to_string(),
        1 => "1 update available".to_string(),
        n => format!("{n} updates available"),
    };
    vec![
        Item::new(UPDATES_ID, label).enabled(updates > 0),
        Item::separator(),
        Item::new("apps", "Open App")
            .enabled(!installed.is_empty())
            .submenu(
                installed
                    .iter()
                    .map(|(id, name)| Item::new(format!("{APP_PREFIX}{id}"), *name))
                    .collect(),
            ),
    ]
}

fn on_item(app: &AppHandle, id: &str) {
    if id == UPDATES_ID {
        crate::main_window::show(app);
        let _ = app.emit("navigate-tab", "updates");
    } else if let Some(app_id) = id.strip_prefix(APP_PREFIX) {
        if let Some(launcher) = app.try_state::<Arc<Launcher>>() {
            if let Err(err) = launcher.open(app_id) {
                tracing::warn!("{err}");
            }
        }
    }
}

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    tray::setup(app, &items(&[], 0), on_item)?;
    refresh(app);
    Ok(())
}

/// Updates the menu and tooltip when the installed apps or the update count changed
/// (`tray::set_items` does nothing when they didn't).
pub fn refresh(app: &AppHandle) {
    let Some(launcher) = app.try_state::<Arc<Launcher>>() else {
        return;
    };
    let (installed, updates) = launcher.tray_summary();
    if let Err(err) = tray::set_items(app, &items(&installed, updates)) {
        tracing::warn!("tray menu: {err}");
    }
    let tooltip = match updates {
        0 => "TruongLauncher".to_string(),
        1 => "TruongLauncher: 1 update".to_string(),
        n => format!("TruongLauncher: {n} updates"),
    };
    tray::set_tooltip(app, &tooltip);
}
