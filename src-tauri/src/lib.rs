mod about;
pub mod apps;
pub mod apps_auto;
pub mod auto_update;
#[cfg(test)]
mod command_check;
pub mod commands;
#[allow(dead_code)]
mod main_window;
// Shared toolkits from TruongTemplate: each app uses only some of their helpers.
#[allow(dead_code)]
pub mod data_home;
mod error_log;
pub mod platform;
#[allow(dead_code)]
mod quit;
pub mod settings;
mod settings_file;
#[allow(dead_code)]
pub mod tray;
mod tray_menu;
mod tray_popover;
pub mod updater;

use std::sync::Arc;
use tauri::Manager;

fn setup_app(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    // Builds before the TruongLauncher folder kept everything in Tauri's identifier folder.
    let legacy_dir = app.path().app_data_dir()?;

    // The one data folder (data_home.rs), moved into before anything reads its files.
    let home = data_home::Home::for_app("TruongLauncher");
    let outcome = data_home::migrate(
        &home,
        &[data_home::Item::copy(
            "auto_update",
            legacy_dir.join("auto_update.json"),
            "auto_update.json",
        )],
    );
    home.ensure_dirs()?;
    data_home::prune_backups(&home);

    // Errors and crashes go to logs/errors.log; everything else only to the terminal.
    let log = error_log::ErrorLog::open(home.logs());
    {
        use tracing_subscriber::layer::SubscriberExt;
        use tracing_subscriber::util::SubscriberInitExt;
        use tracing_subscriber::Layer;
        let _ = tracing_subscriber::registry()
            .with(
                tracing_subscriber::fmt::layer().with_filter(
                    tracing_subscriber::EnvFilter::try_from_default_env()
                        .unwrap_or_else(|_| "truonglauncher_desktop_lib=info".into()),
                ),
            )
            .with(error_log::layer(Arc::clone(&log)))
            .try_init();
    }
    error_log::install_panic_hook(Arc::clone(&log));
    if let Some(err) = &outcome.error {
        log.write("data_home", err);
    }

    let settings = settings_file::Settings::load(home.settings_file());
    settings_file::import_theme_txt(&settings, app.handle());
    app.manage(settings);
    app.manage(Arc::clone(&log));
    app.manage(data_home::DataFolder(home.root.clone()));

    // The relaunch marker: an update started by the build before this one left it in the old
    // folder.
    let relaunch = updater::take_post_update_marker(&home.root)
        .or_else(|| updater::take_post_update_marker(&legacy_dir));

    let launcher = apps::Launcher::new(app.handle().clone(), &legacy_dir, &home.cache())?;
    app.manage(Arc::clone(&launcher));
    app.manage(commands::AppState::new(
        Arc::clone(&launcher),
        home.root.clone(),
    ));

    let auto_updater = auto_update::AutoUpdater::load(&home.root);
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

    // Quit asks first while an app is being installed, updated or removed, or the launcher is
    // updating itself.
    app.manage(Arc::new(
        quit::QuitGuard::new(|app| app.exit(0))
            .busy_when(|app| async move {
                app.try_state::<Arc<apps::Launcher>>()
                    .and_then(|launcher| launcher.busy_reason())
            })
            .busy_when(|app| async move {
                app.try_state::<commands::AppState>()
                    .is_some_and(|state| state.self_updating())
                    .then(|| "TruongLauncher is installing its update".to_string())
            }),
    ));
    #[cfg(target_os = "macos")]
    quit::install_mac_menu(app.handle())?;

    let window = main_window::build(
        app.handle(),
        &main_window::Spec {
            title: "TruongLauncher",
            size: (1080.0, 720.0),
            min_size: (820.0, 560.0),
        },
    )?;
    main_window::open_on_start(&window, relaunch);

    tray_menu::setup(app.handle())?;
    apps_auto::start(launcher);

    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = main_window::with_standard_plugins(tauri::Builder::default(), |app, _args| {
        main_window::show(app)
    });
    let app = builder
        .setup(setup_app)
        .invoke_handler(tauri::generate_handler![
            settings_file::get_theme,
            settings_file::set_theme,
            settings_file::settings_all,
            settings_file::settings_set,
            error_log::log_error,
            error_log::recent_errors,
            quit::request_quit,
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
            updater::check_update_feed,
            commands::install_native_update,
            auto_update::get_auto_update,
            auto_update::set_auto_update,
            auto_update::set_auto_update_busy,
        ])
        .build(tauri::generate_context!())
        .expect("error while building TruongLauncher");

    app.run(|app_handle, event| main_window::on_run_event(app_handle, &event));
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_command_is_registered_listed_and_allowed() {
        crate::command_check::check(
            include_str!("lib.rs"),
            include_str!("../build.rs"),
            &[
                include_str!("../capabilities/main.json"),
                include_str!("../capabilities/tray.json"),
            ],
        );
    }
}
