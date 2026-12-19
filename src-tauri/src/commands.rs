//! Commands the window can call. Everything that touches the computer happens in Rust; the
//! window only ever names an app by its catalog id.
use crate::apps::{AppView, Launcher, UpdateAllResult};
use crate::updater::{self, UpdateFeedStatus, UpdateLockGuard, UpdaterAppState};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, State};

/// What the self-updater needs from the launcher.
pub struct AppState {
    pub launcher: Arc<Launcher>,
    pub data_dir: PathBuf,
    update_flag: Arc<AtomicBool>,
    quiesce_flag: Arc<AtomicBool>,
    shutting_down: AtomicBool,
}

impl AppState {
    pub fn new(launcher: Arc<Launcher>, data_dir: PathBuf) -> Self {
        Self {
            launcher,
            data_dir,
            update_flag: Arc::new(AtomicBool::new(false)),
            quiesce_flag: Arc::new(AtomicBool::new(false)),
            shutting_down: AtomicBool::new(false),
        }
    }
}

impl AppState {
    /// True while the launcher is downloading or installing its own update.
    pub fn self_updating(&self) -> bool {
        self.update_flag.load(Ordering::SeqCst)
    }
}

impl UpdaterAppState for AppState {
    fn try_lock_update(&self) -> Option<UpdateLockGuard> {
        UpdateLockGuard::try_acquire(&self.update_flag)
    }

    fn enter_update_quiesce(&self) -> UpdateLockGuard {
        UpdateLockGuard::set_scoped(&self.quiesce_flag)
    }

    fn begin_shutdown(&self) {
        self.shutting_down.store(true, Ordering::SeqCst);
    }

    fn cancel_all_and_wait(&self, timeout: Duration) {
        for view in self.launcher.views() {
            if view.task.is_some() {
                self.launcher.cancel(view.id);
            }
        }
        let started = Instant::now();
        while self.launcher.busy_reason().is_some() && started.elapsed() < timeout {
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn data_dir(&self) -> &Path {
        &self.data_dir
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LauncherInfo {
    pub version: &'static str,
    /// `macos`, `windows` or `other`.
    pub os: &'static str,
    pub apps_auto_update: bool,
}

fn info(launcher: &Launcher) -> LauncherInfo {
    LauncherInfo {
        version: env!("CARGO_PKG_VERSION"),
        os: if cfg!(target_os = "macos") {
            "macos"
        } else if cfg!(target_os = "windows") {
            "windows"
        } else {
            "other"
        },
        apps_auto_update: launcher.settings().apps_auto_update,
    }
}

type Launch<'a> = State<'a, Arc<Launcher>>;

#[tauri::command]
pub fn get_launcher_info(launcher: Launch<'_>) -> LauncherInfo {
    info(&launcher)
}

/// The library as it stands, with what is installed and running read fresh.
#[tauri::command]
pub async fn list_apps(launcher: Launch<'_>) -> Result<Vec<AppView>, String> {
    let launcher = Arc::clone(&launcher);
    tokio::task::spawn_blocking(move || {
        launcher.refresh_local();
        launcher.views()
    })
    .await
    .map_err(|e| e.to_string())
}

/// Checks GitHub for each app's newest release. Without `force`, a recent check is reused.
#[tauri::command]
pub async fn check_apps(launcher: Launch<'_>, force: bool) -> Result<Vec<AppView>, String> {
    launcher.check_updates(force).await;
    Ok(launcher.views())
}

#[tauri::command]
pub async fn install_app(launcher: Launch<'_>, id: String) -> Result<String, String> {
    launcher.install(&id).await
}

#[tauri::command]
pub async fn quit_and_update_app(launcher: Launch<'_>, id: String) -> Result<String, String> {
    launcher.quit_and_update(&id).await
}

#[tauri::command]
pub async fn update_apps(
    launcher: Launch<'_>,
    ids: Vec<String>,
) -> Result<UpdateAllResult, String> {
    Ok(launcher.update_apps(&ids).await)
}

#[tauri::command]
pub async fn uninstall_app(
    launcher: Launch<'_>,
    id: String,
    delete_data: bool,
) -> Result<String, String> {
    launcher.uninstall(&id, delete_data).await
}

#[tauri::command]
pub fn open_app(launcher: Launch<'_>, id: String) -> Result<(), String> {
    launcher.open(&id)
}

#[tauri::command]
pub fn open_app_page(launcher: Launch<'_>, id: String) -> Result<(), String> {
    launcher.open_repo(&id)
}

#[tauri::command]
pub fn cancel_app_task(launcher: Launch<'_>, id: String) {
    launcher.cancel(&id);
}

#[tauri::command]
pub fn clear_app_error(launcher: Launch<'_>, id: String) {
    launcher.clear_error(&id);
}

/// Asks where to save the newest iPhone build, then downloads and checks it. `None` when the
/// user closed the save dialog.
#[tauri::command]
pub async fn download_ipa(
    app: AppHandle,
    launcher: Launch<'_>,
    id: String,
) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let name = launcher.ipa_file_name(&id).await?;
    let (tx, rx) = tokio::sync::oneshot::channel();
    let mut dialog = app
        .dialog()
        .file()
        .set_title("Save iPhone App")
        .set_file_name(&name)
        .add_filter("iPhone app", &["ipa"]);
    if let Some(downloads) = dirs::download_dir() {
        dialog = dialog.set_directory(downloads);
    }
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    dialog.save_file(move |path| {
        let _ = tx.send(path);
    });
    let Some(path) = rx.await.ok().flatten() else {
        return Ok(None);
    };
    let mut path = path.into_path().map_err(|e| e.to_string())?;
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("ipa"))
    {
        path.set_extension("ipa");
    }
    launcher.download_ipa(&id, path).await.map(Some)
}

#[tauri::command]
pub fn set_apps_auto_update(launcher: Launch<'_>, enabled: bool) -> LauncherInfo {
    launcher.set_apps_auto_update(enabled);
    info(&launcher)
}

#[tauri::command]
pub fn show_main_window_cmd(app: AppHandle) {
    crate::tray::show_main_window(&app);
}

#[tauri::command]
pub fn quit_launcher(app: AppHandle) {
    // The mini view's Quit: asks first while something is running (quit.rs).
    crate::quit::ask_to_quit(&app);
}

#[tauri::command]
pub async fn check_update_feed(app: AppHandle) -> Result<UpdateFeedStatus, String> {
    updater::check_update_feed(app).await
}

#[tauri::command]
pub async fn install_native_update(app: AppHandle) -> Result<(), String> {
    install_update(app, false).await
}

pub async fn install_update(app: AppHandle, auto: bool) -> Result<(), String> {
    if let Some(reason) = app.state::<Arc<Launcher>>().busy_reason() {
        return Err(if auto {
            format!("{}{reason}", crate::auto_update::BUSY_ERROR_PREFIX)
        } else {
            format!("{reason}. Try again when it's done.")
        });
    }
    updater::install_update::<AppState>(app, auto).await
}
