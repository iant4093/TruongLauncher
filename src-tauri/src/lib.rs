mod about;
pub mod apps;
pub mod apps_auto;
pub mod auto_update;
pub mod commands;
pub mod platform;
pub mod settings;
mod theme;
pub mod tray;
mod tray_popover;
pub mod updater;

use std::sync::Arc;
use tauri::Manager;

const AUTOSTART_ARG: &str = "--autostart";

/// What the main window keeps between launches: size, position and maximized.
pub(crate) const WINDOW_STATE: tauri_plugin_window_state::StateFlags =
    tauri_plugin_window_state::StateFlags::SIZE
        .union(tauri_plugin_window_state::StateFlags::POSITION)
        .union(tauri_plugin_window_state::StateFlags::MAXIMIZED);

fn setup_app(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    // Messages go to the terminal only; the launcher keeps no log files.
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "truonglauncher_desktop_lib=info".into()),
        )
        .try_init();

    let data_dir = app.path().app_data_dir()?;
    let cache_dir = app.path().app_cache_dir()?;
    std::fs::create_dir_all(&data_dir)?;
    let relaunch = updater::take_post_update_marker(&data_dir);

    let launcher = apps::Launcher::new(app.handle().clone(), &data_dir, &cache_dir)?;
    app.manage(Arc::clone(&launcher));
    app.manage(commands::AppState::new(
        Arc::clone(&launcher),
        data_dir.clone(),
    ));

    let auto_updater = auto_update::AutoUpdater::load(&data_dir);
    app.manage(Arc::clone(&auto_updater));
    auto_update::start(
        app.handle(),
        auto_updater,
        auto_update::busy_check(|app| async move {
            app.try_state::<Arc<apps::Launcher>>()
                .and_then(|launcher| launcher.busy_reason())
        }),
        auto_update::installer(|app| commands::install_update(app, true)),
    );

    // After an update the user started, the window opens even if the old copy was started at
    // login; after an automatic one it comes back as it was.
    let autostart_launch = match relaunch {
        Some(updater::Relaunch::Hidden) => true,
        Some(_) => false,
        None => std::env::args().any(|arg| arg == AUTOSTART_ARG),
    };

    let builder =
        tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::App("index.html".into()))
            .title("TruongLauncher")
            .visible(false)
            .inner_size(1080.0, 720.0)
            .min_inner_size(820.0, 560.0)
            .decorations(!cfg!(target_os = "windows"))
            .transparent(cfg!(target_os = "windows"))
            .shadow(true)
            .center()
            .theme(Some(tauri::Theme::Dark));

    #[cfg(target_os = "macos")]
    let builder = builder
        .background_color(tauri::window::Color(0x20, 0x20, 0x20, 0xFF))
        .title_bar_style(tauri::TitleBarStyle::Overlay)
        .hidden_title(true)
        .traffic_light_position(tauri::LogicalPosition::new(20.0, 22.0));

    let window = builder.build()?;
    let main_win = window.clone();
    window.on_window_event(move |event| {
        if let tauri::WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            // Save now as well: an update or a shutdown can end the app without an exit event.
            if !main_win.is_fullscreen().unwrap_or(false) {
                let _ = tauri_plugin_window_state::AppHandleExt::save_window_state(
                    main_win.app_handle(),
                    WINDOW_STATE,
                );
            }
            #[cfg(target_os = "macos")]
            if main_win.is_fullscreen().unwrap_or(false) {
                let _ = main_win.set_fullscreen(false);
                // Wait for the full-screen Space to close before hiding the window.
                let win_later = main_win.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(650));
                    let _ = win_later.hide();
                });
                return;
            }
            let _ = main_win.hide();
        }
    });

    if autostart_launch {
        let _ = window.hide();
    } else if relaunch == Some(updater::Relaunch::Background) {
        let _ = window.show();
    } else {
        tray::show_main_window(app.handle());
    }

    tray::setup_system_tray(app.handle())?;
    apps_auto::start(launcher);

    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let context = tauri::generate_context!();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if !args.iter().any(|a| a == AUTOSTART_ARG) {
                tray::show_main_window(app);
            }
        }))
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![AUTOSTART_ARG]),
        ))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(WINDOW_STATE)
                .with_filter(|label| label == "main")
                .build(),
        )
        .setup(setup_app)
        .invoke_handler(tauri::generate_handler![
            theme::get_theme,
            theme::set_theme,
            about::about_info,
            about::open_data_folder,
            about::open_release_notes,
            about::take_version_change,
            commands::get_launcher_info,
            commands::list_apps,
            commands::check_apps,
            commands::install_app,
            commands::quit_and_update_app,
            commands::update_apps,
            commands::uninstall_app,
            commands::open_app,
            commands::open_app_page,
            commands::cancel_app_task,
            commands::clear_app_error,
            commands::download_ipa,
            commands::set_apps_auto_update,
            commands::show_main_window_cmd,
            commands::quit_launcher,
            commands::check_update_feed,
            commands::install_native_update,
            auto_update::get_auto_update,
            auto_update::set_auto_update,
            auto_update::set_auto_update_busy,
        ])
        .build(context)
        .expect("error while building TruongLauncher");

    app.run(|app_handle, event| {
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Reopen {
            has_visible_windows,
            ..
        } = &event
        {
            if !has_visible_windows {
                tray::show_main_window(app_handle);
            }
        }
        #[cfg(not(target_os = "macos"))]
        let _ = (app_handle, event);
    });
}
