//! Menu bar / system tray icon. A left click opens the mini view; a right click shows a native
//! menu: open the launcher, open an installed app, see how many updates wait, quit.
use crate::apps::Launcher;
use parking_lot::Mutex;
use std::sync::Arc;
use tauri::{
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, Wry,
};

const TRAY_ID: &str = "main-tray";
static LAST_MENU: Mutex<String> = Mutex::new(String::new());

pub fn show_main_window(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    {
        let _ = app.show();
    }
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn build_menu(
    app: &AppHandle,
    installed: &[(&str, &str)],
    updates: usize,
) -> tauri::Result<Menu<Wry>> {
    let open = MenuItem::with_id(app, "open", "Open TruongLauncher", true, None::<&str>)?;
    let updates_label = match updates {
        0 => "All apps are up to date".to_string(),
        1 => "1 update available".to_string(),
        n => format!("{n} updates available"),
    };
    let updates_item = MenuItem::with_id(app, "updates", updates_label, updates > 0, None::<&str>)?;
    let apps = Submenu::with_id(app, "apps", "Open App", !installed.is_empty())?;
    for (id, name) in installed {
        apps.append(&MenuItem::with_id(
            app,
            format!("app:{id}"),
            *name,
            true,
            None::<&str>,
        )?)?;
    }
    let quit = MenuItem::with_id(app, "quit", "Quit TruongLauncher", true, None::<&str>)?;
    Menu::with_items(
        app,
        &[
            &open,
            &updates_item,
            &PredefinedMenuItem::separator(app)?,
            &apps,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )
}

/// Rebuilds the menu when the installed apps or the update count changed.
pub fn refresh(app: &AppHandle) {
    let Some(launcher) = app.try_state::<Arc<Launcher>>() else {
        return;
    };
    let (installed, updates) = launcher.tray_summary();
    let key = format!("{updates}|{installed:?}");
    {
        let mut last = LAST_MENU.lock();
        if *last == key {
            return;
        }
        *last = key;
    }
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    if let Ok(menu) = build_menu(app, &installed, updates) {
        let _ = tray.set_menu(Some(menu));
    }
    let tooltip = match updates {
        0 => "TruongLauncher".to_string(),
        1 => "TruongLauncher: 1 update".to_string(),
        n => format!("TruongLauncher: {n} updates"),
    };
    let _ = tray.set_tooltip(Some(tooltip));
}

pub fn setup_system_tray(app: &AppHandle) -> tauri::Result<()> {
    let menu = build_menu(app, &[], 0)?;

    #[cfg(target_os = "macos")]
    let icon_bytes = include_bytes!("../icons/tray-icon.png");
    #[cfg(not(target_os = "macos"))]
    let icon_bytes = include_bytes!("../icons/128x128.png");
    let icon = Image::from_bytes(icon_bytes)?;

    let builder = TrayIconBuilder::with_id(TRAY_ID);
    // On a Mac the icon is drawn as a template so it follows a light or dark menu bar.
    #[cfg(target_os = "macos")]
    let builder = builder.icon_templated(icon);
    #[cfg(not(target_os = "macos"))]
    let builder = builder.icon(icon);
    let builder = builder
        .tooltip("TruongLauncher")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_main_window(app),
            "updates" => {
                show_main_window(app);
                let _ = app.emit("navigate-tab", "updates");
            }
            "quit" => crate::quit::ask_to_quit(app),
            other => {
                if let Some(id) = other.strip_prefix("app:") {
                    if let Some(launcher) = app.try_state::<Arc<Launcher>>() {
                        if let Err(err) = launcher.open(id) {
                            tracing::warn!("{err}");
                        }
                    }
                }
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                rect,
                ..
            } = event
            {
                crate::tray_popover::toggle_tray_popover(tray.app_handle(), rect);
            }
        });

    builder.build(app)?;
    LAST_MENU.lock().clear();
    refresh(app);
    Ok(())
}
