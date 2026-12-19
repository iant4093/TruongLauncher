const APP_COMMANDS: &[&str] = &[
    "get_theme",
    "set_theme",
    "about_info",
    "open_data_folder",
    "open_release_notes",
    "take_version_change",
    "get_launcher_info",
    "list_apps",
    "check_apps",
    "install_app",
    "quit_and_update_app",
    "update_apps",
    "uninstall_app",
    "open_app",
    "open_app_page",
    "cancel_app_task",
    "clear_app_error",
    "download_ipa",
    "set_apps_auto_update",
    "show_main_window_cmd",
    "quit_launcher",
    "check_update_feed",
    "install_native_update",
    "get_auto_update",
    "set_auto_update",
    "set_auto_update_busy",
    "settings_all",
    "settings_set",
    "log_error",
    "recent_errors",
    "request_quit",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(APP_COMMANDS)),
    )
    .expect("failed to run tauri-build");
}
