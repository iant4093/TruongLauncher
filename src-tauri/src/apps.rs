//! The library: what is installed, what is newest, what is running, and the work the launcher
//! does on each app. One task per app at a time; the window gets the whole list as an event
//! whenever something changes.
use crate::platform::{self, Installed};
use crate::settings::{Settings, Store};
use launcher_core::catalog::{self, CatalogApp, Kind, Platforms, TagStyle};
use launcher_core::net::{LatestRelease, Net};
use launcher_core::{version, Error};
use parking_lot::Mutex;
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

pub const EVENT: &str = "apps-changed";
/// A check within this long of the last one reuses its answer, unless asked for fresh.
const CHECK_REUSE: Duration = Duration::from_secs(10 * 60);
/// How long a quitting app gets before the launcher gives up waiting.
const QUIT_WAIT: Duration = Duration::from_secs(20);
/// A failed automatic install of a version waits this long before it is tried again.
pub const AUTO_RETRY: Duration = Duration::from_secs(6 * 60 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Installing,
    Updating,
    Uninstalling,
    Downloading,
    Quitting,
}

struct Task {
    action: Action,
    downloaded: u64,
    total: Option<u64>,
    cancel: Arc<AtomicBool>,
}

#[derive(Default)]
struct Entry {
    installed: Option<Installed>,
    latest: Option<LatestRelease>,
    check_error: Option<String>,
    pids: Vec<u32>,
    task: Option<Task>,
    error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskView {
    pub action: Action,
    pub downloaded: u64,
    pub total: Option<u64>,
}

/// One app as the window shows it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppView {
    pub id: &'static str,
    pub name: &'static str,
    pub blurb: &'static str,
    /// `desktop`, `mac`, `windows`, `iphone` or `web`.
    pub kind: &'static str,
    pub platforms: Platforms,
    /// The launcher can install this app on this computer.
    pub installable: bool,
    /// Why it can't be installed here, in a few words.
    pub unavailable: Option<String>,
    pub installed_version: Option<String>,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub running: bool,
    pub task: Option<TaskView>,
    pub error: Option<String>,
    pub check_error: Option<String>,
    pub notes: Option<String>,
    /// iPhone apps: the last build saved.
    pub last_downloaded: Option<String>,
    /// The app updates itself when its own setting is on.
    pub self_updates: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAllResult {
    pub updated: Vec<String>,
    pub failed: Vec<String>,
}

pub struct Launcher {
    handle: AppHandle,
    net: Net,
    entries: Mutex<HashMap<&'static str, Entry>>,
    sys: Mutex<sysinfo::System>,
    swap_lock: tokio::sync::Mutex<()>,
    store: Store,
    settings: Mutex<Settings>,
    download_dir: PathBuf,
    last_check: Mutex<Option<Instant>>,
    check_lock: tokio::sync::Mutex<()>,
    last_emit: Mutex<Option<Instant>>,
    /// Wakes the background schedule when the automatic-update setting changes.
    pub wake: tokio::sync::Notify,
}

fn kind_name(app: &CatalogApp) -> &'static str {
    match app.kind {
        Kind::Desktop(_) => "desktop",
        Kind::MacNative(_) => "mac",
        Kind::WindowsNative(_) => "windows",
        Kind::Ios(_) => "iphone",
        Kind::Web(_) => "web",
    }
}

fn version_label(app: &CatalogApp, version: &str) -> String {
    match app.kind {
        Kind::MacNative(n) if matches!(n.tags, TagStyle::Build { .. }) => {
            format!("Build {version}")
        }
        _ => version.to_string(),
    }
}

fn find(id: &str) -> Result<&'static CatalogApp, String> {
    catalog::find(id).ok_or_else(|| "That app isn't in the launcher".to_string())
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl Launcher {
    /// The released version, which the build sets in the app bundle and not in the crate.
    pub fn version(&self) -> String {
        self.handle.package_info().version.to_string()
    }

    pub fn new(
        handle: AppHandle,
        legacy_dir: &Path,
        cache_dir: &Path,
    ) -> Result<Arc<Self>, String> {
        let user_agent = format!("TruongLauncher/{}", handle.package_info().version);
        let net = Net::new(&user_agent).map_err(|e| e.to_string())?;
        let download_dir = cache_dir.join("downloads");
        // Leftovers from a download cut short by a quit or a crash.
        let _ = std::fs::remove_dir_all(&download_dir);
        let store = Store::new(handle.clone(), legacy_dir);
        let settings = store.load();
        let entries = catalog::APPS
            .iter()
            .map(|a| (a.id, Entry::default()))
            .collect();
        Ok(Arc::new(Self {
            handle,
            net,
            entries: Mutex::new(entries),
            sys: Mutex::new(sysinfo::System::new()),
            swap_lock: tokio::sync::Mutex::new(()),
            store,
            settings: Mutex::new(settings),
            download_dir,
            last_check: Mutex::new(None),
            check_lock: tokio::sync::Mutex::new(()),
            last_emit: Mutex::new(None),
            wake: tokio::sync::Notify::new(),
        }))
    }

    pub fn settings(&self) -> Settings {
        self.settings.lock().clone()
    }

    fn update_settings(&self, change: impl FnOnce(&mut Settings)) {
        let mut settings = self.settings.lock();
        let before = settings.clone();
        change(&mut settings);
        if *settings != before {
            if let Err(err) = self.store.save(&settings) {
                tracing::warn!("could not save settings: {err}");
            }
        }
    }

    pub fn views(&self) -> Vec<AppView> {
        let entries = self.entries.lock();
        let settings = self.settings.lock();
        catalog::APPS
            .iter()
            .map(|app| {
                let entry = entries.get(app.id);
                let installed = entry.and_then(|e| e.installed.as_ref());
                let latest = entry.and_then(|e| e.latest.as_ref());
                let installable_os = platform::installable_here(app);
                let missing_build = matches!(app.kind, Kind::Desktop(_))
                    && latest.is_some_and(|l| l.download.is_none());
                let unavailable = match app.kind {
                    Kind::MacNative(_) if !installable_os => Some("Mac only".to_string()),
                    Kind::WindowsNative(_) if !installable_os => Some("Windows only".to_string()),
                    Kind::Desktop(_) if !installable_os => {
                        Some("Needs macOS or Windows".to_string())
                    }
                    _ if missing_build => Some("No build for this computer yet".to_string()),
                    _ => None,
                };
                let update_available = match (installed, latest) {
                    (Some(i), Some(l)) => version::is_newer(&l.version, &i.version),
                    _ => false,
                };
                AppView {
                    id: app.id,
                    name: app.name,
                    blurb: app.blurb,
                    kind: kind_name(app),
                    platforms: app.platforms(),
                    installable: installable_os && !missing_build,
                    unavailable,
                    installed_version: installed.map(|i| version_label(app, &i.version)),
                    latest_version: latest.map(|l| l.label.clone()),
                    update_available,
                    running: entry.is_some_and(|e| !e.pids.is_empty()),
                    task: entry.and_then(|e| e.task.as_ref()).map(|t| TaskView {
                        action: t.action,
                        downloaded: t.downloaded,
                        total: t.total,
                    }),
                    error: entry.and_then(|e| e.error.clone()),
                    check_error: entry.and_then(|e| e.check_error.clone()),
                    notes: latest.and_then(|l| l.notes.clone()),
                    last_downloaded: settings.last_downloaded.get(app.id).cloned(),
                    self_updates: platform::has_own_auto_update(app),
                }
            })
            .collect()
    }

    /// Sends the list to the window. Progress updates are spaced out; everything else goes now.
    fn emit(&self, progress: bool) {
        {
            let mut last = self.last_emit.lock();
            if progress && last.is_some_and(|t| t.elapsed() < Duration::from_millis(150)) {
                return;
            }
            *last = Some(Instant::now());
        }
        let _ = self.handle.emit(EVENT, self.views());
        crate::tray_menu::refresh(&self.handle);
    }

    /// Reads what is installed and running. Cheap: a few small files and one process list.
    pub fn refresh_local(&self) {
        let found: Vec<(&'static str, Option<Installed>)> = catalog::APPS
            .iter()
            .filter(|a| platform::installable_here(a))
            .map(|a| (a.id, platform::find_installed(a)))
            .collect();
        let mut entries = self.entries.lock();
        for (id, installed) in found {
            if let Some(entry) = entries.get_mut(id) {
                // Leave an app alone while the launcher is changing it.
                if entry.task.is_none() || installed.is_some() {
                    entry.installed = installed;
                }
            }
        }
        self.scan_processes(&mut entries);
        drop(entries);
        self.apply_pending_settings();
    }

    fn scan_processes(&self, entries: &mut HashMap<&'static str, Entry>) {
        use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, UpdateKind};
        let mut sys = self.sys.lock();
        sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
        );
        for entry in entries.values_mut() {
            entry.pids.clear();
        }
        let own = std::process::id();
        for (pid, process) in sys.processes() {
            let Some(exe) = process.exe() else { continue };
            if pid.as_u32() == own {
                continue;
            }
            for entry in entries.values_mut() {
                if let Some(installed) = &entry.installed {
                    if platform::owns_process(installed, exe) {
                        entry.pids.push(pid.as_u32());
                    }
                }
            }
        }
    }

    fn pids(&self, id: &str) -> Vec<u32> {
        let mut entries = self.entries.lock();
        self.scan_processes(&mut entries);
        entries.get(id).map(|e| e.pids.clone()).unwrap_or_default()
    }

    /// Writes app settings that waited for the app to close.
    pub fn apply_pending_settings(&self) {
        let pending = self.settings.lock().pending_app_settings.clone();
        if pending.is_empty() {
            return;
        }
        let mut done = Vec::new();
        {
            let entries = self.entries.lock();
            for (id, enabled) in &pending {
                let (Some(app), Some(entry)) = (catalog::find(id), entries.get(id.as_str())) else {
                    done.push(id.clone());
                    continue;
                };
                if entry.installed.is_none() {
                    done.push(id.clone());
                } else if entry.pids.is_empty() && entry.task.is_none() {
                    match platform::write_app_auto_update(app, *enabled) {
                        Ok(()) => done.push(id.clone()),
                        Err(err) => tracing::warn!("{}: {err}", app.name),
                    }
                }
            }
        }
        if !done.is_empty() {
            self.update_settings(|s| {
                for id in &done {
                    s.pending_app_settings.remove(id);
                }
            });
        }
    }

    /// Fetches the newest release of every app (in parallel; a few small requests).
    pub async fn check_updates(&self, force: bool) {
        let _guard = self.check_lock.lock().await;
        if !force
            && self
                .last_check
                .lock()
                .is_some_and(|t| t.elapsed() < CHECK_REUSE)
        {
            return;
        }
        let checks = catalog::APPS
            .iter()
            .filter(|a| !matches!(a.kind, Kind::Web(_)))
            .map(|app| async move { (app.id, self.net.latest(app).await) });
        let results = futures_util::future::join_all(checks).await;
        {
            let mut entries = self.entries.lock();
            for (id, result) in results {
                let Some(entry) = entries.get_mut(id) else {
                    continue;
                };
                match result {
                    Ok(latest) => {
                        entry.latest = latest;
                        entry.check_error = None;
                    }
                    Err(err) => entry.check_error = Some(err.to_string()),
                }
            }
        }
        *self.last_check.lock() = Some(Instant::now());
        self.refresh_local();
        self.emit(false);
    }

    pub fn last_check_age(&self) -> Option<Duration> {
        self.last_check.lock().map(|t| t.elapsed())
    }

    fn start_task(&self, id: &'static str, action: Action) -> Result<Arc<AtomicBool>, String> {
        let mut entries = self.entries.lock();
        let entry = entries
            .get_mut(id)
            .ok_or("That app isn't in the launcher")?;
        if entry.task.is_some() {
            return Err("The launcher is already working on this app".into());
        }
        let cancel = Arc::new(AtomicBool::new(false));
        entry.task = Some(Task {
            action,
            downloaded: 0,
            total: None,
            cancel: Arc::clone(&cancel),
        });
        entry.error = None;
        drop(entries);
        self.emit(false);
        Ok(cancel)
    }

    fn finish_task<T>(&self, id: &str, result: Result<T, String>) -> Result<T, String> {
        {
            let mut entries = self.entries.lock();
            if let Some(entry) = entries.get_mut(id) {
                entry.task = None;
                entry.error = match &result {
                    Err(err) if err != &Error::Cancelled.to_string() => Some(err.clone()),
                    _ => None,
                };
            }
        }
        self.refresh_local();
        self.emit(false);
        result
    }

    fn progress(&self, id: &str) -> impl FnMut(u64, Option<u64>) + Send + '_ {
        let id = id.to_string();
        move |done, total| {
            if let Some(task) = self
                .entries
                .lock()
                .get_mut(id.as_str())
                .and_then(|e| e.task.as_mut())
            {
                task.downloaded = done;
                task.total = total;
            }
            self.emit(true);
        }
    }

    async fn latest_for(&self, app: &'static CatalogApp) -> Result<LatestRelease, String> {
        if let Some(latest) = self
            .entries
            .lock()
            .get(app.id)
            .and_then(|e| e.latest.clone())
        {
            return Ok(latest);
        }
        let latest = self.net.latest(app).await.map_err(|e| e.to_string())?;
        let latest = latest.ok_or("This app has no releases")?;
        if let Some(entry) = self.entries.lock().get_mut(app.id) {
            entry.latest = Some(latest.clone());
        }
        Ok(latest)
    }

    fn installed(&self, id: &str) -> Option<Installed> {
        self.entries
            .lock()
            .get(id)
            .and_then(|e| e.installed.clone())
    }

    /// Installs or updates an app that is closed. Downloads and checks first; nothing on the
    /// computer changes until the download has passed its check.
    pub async fn install(&self, id: &str) -> Result<String, String> {
        self.update(id, false).await
    }

    /// Downloads and checks the new version while the app stays open, then quits it the way its
    /// own Quit does, swaps the new version in and opens it again.
    pub async fn quit_and_update(&self, id: &str) -> Result<String, String> {
        self.update(id, true).await
    }

    async fn update(&self, id: &str, quit_open: bool) -> Result<String, String> {
        let app = find(id)?;
        if !platform::installable_here(app) {
            return Err(format!("{} can't be installed on this computer", app.name));
        }
        self.refresh_local();
        let existing = self.installed(app.id);
        let action = if existing.is_some() {
            Action::Updating
        } else {
            Action::Installing
        };
        if !quit_open && !self.pids(app.id).is_empty() {
            return Err(format!("{} is open. Quit it first.", app.name));
        }
        let cancel = self.start_task(app.id, action)?;
        let result = self.install_inner(app, existing, &cancel, quit_open).await;
        self.finish_task(app.id, result)
    }

    fn set_action(&self, id: &str, action: Action) {
        if let Some(task) = self
            .entries
            .lock()
            .get_mut(id)
            .and_then(|e| e.task.as_mut())
        {
            task.action = action;
        }
        self.emit(false);
    }

    /// Quits the app and waits for every one of its processes to end.
    async fn quit_app(&self, app: &'static CatalogApp, pids: &[u32]) -> Result<(), String> {
        let installed = self.installed(app.id).ok_or("The app isn't installed")?;
        platform::request_quit(app, &installed, pids)?;
        let started = Instant::now();
        while !self.pids(app.id).is_empty() {
            if started.elapsed() > QUIT_WAIT {
                return Err(format!(
                    "{} didn't quit, so it wasn't changed. Quit it yourself, then update.",
                    app.name
                ));
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        // Give the app a moment to finish writing its files.
        tokio::time::sleep(Duration::from_millis(800)).await;
        Ok(())
    }

    async fn install_inner(
        &self,
        app: &'static CatalogApp,
        existing: Option<Installed>,
        cancel: &AtomicBool,
        quit_open: bool,
    ) -> Result<String, String> {
        let latest = self.latest_for(app).await?;
        if let Some(installed) = &existing {
            if !version::is_newer(&latest.version, &installed.version) {
                return Ok(format!("{} is up to date", app.name));
            }
        }
        let dir = self.download_dir.join(app.id);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("Could not prepare the download: {e}"))?;
        let cleanup = scopeguard(dir.clone());
        let file = self
            .net
            .fetch_verified(app, &latest, &dir, self.progress(app.id), cancel)
            .await
            .map_err(|e| e.to_string())?;
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled.to_string());
        }
        // One swap at a time, so installers never run side by side.
        let _swap = self.swap_lock.lock().await;
        let pids = self.pids(app.id);
        let reopen = !pids.is_empty();
        if reopen {
            if !quit_open {
                // The user opened the app while it downloaded.
                return Err(format!(
                    "{} was opened, so it wasn't changed. Quit it and try again.",
                    app.name
                ));
            }
            self.set_action(app.id, Action::Quitting);
            self.quit_app(app, &pids).await?;
            self.set_action(
                app.id,
                if existing.is_some() {
                    Action::Updating
                } else {
                    Action::Installing
                },
            );
        }
        let installed =
            tokio::task::spawn_blocking(move || platform::install(app, &file, existing.as_ref()))
                .await
                .map_err(|e| e.to_string())??;
        drop(cleanup);
        let auto = self.settings.lock().apps_auto_update;
        if auto && platform::has_own_auto_update(app) {
            if let Err(err) = platform::write_app_auto_update(app, true) {
                tracing::warn!("{}: {err}", app.name);
            }
        }
        self.update_settings(|s| {
            s.pending_app_settings.remove(app.id);
            s.failed_auto.remove(app.id);
        });
        let label = version_label(app, &installed.version);
        if reopen {
            // It was open before, so open it again on the new version.
            if let Err(err) = platform::launch(&installed) {
                tracing::warn!("{}: {err}", app.name);
            }
        }
        if let Some(entry) = self.entries.lock().get_mut(app.id) {
            entry.installed = Some(installed);
        }
        Ok(format!("{} {label} is installed", app.name))
    }

    /// Updates the chosen apps together: downloads run side by side, open apps are quit, updated
    /// and opened again, and the swaps happen one at a time.
    pub async fn update_apps(&self, ids: &[String]) -> UpdateAllResult {
        self.check_updates(false).await;
        let mut result = UpdateAllResult::default();
        let views = self.views();
        let chosen: Vec<_> = views
            .iter()
            .filter(|v| ids.iter().any(|id| id == v.id))
            .filter(|v| v.update_available && v.task.is_none())
            .collect();
        let runs = chosen
            .iter()
            .map(|v| async move { (v.name, self.update(v.id, true).await) });
        for (name, outcome) in futures_util::future::join_all(runs).await {
            match outcome {
                Ok(_) => result.updated.push(name.to_string()),
                Err(err) if err == Error::Cancelled.to_string() => {}
                Err(_) => result.failed.push(name.to_string()),
            }
        }
        result
    }

    pub async fn uninstall(&self, id: &str, delete_data: bool) -> Result<String, String> {
        let app = find(id)?;
        self.refresh_local();
        let installed = self.installed(app.id).ok_or("The app isn't installed")?;
        if !self.pids(app.id).is_empty() {
            return Err(format!("{} is open. Quit it first.", app.name));
        }
        self.start_task(app.id, Action::Uninstalling)?;
        let result =
            tokio::task::spawn_blocking(move || platform::uninstall(app, &installed, delete_data))
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r);
        if result.is_ok() {
            if let Some(entry) = self.entries.lock().get_mut(app.id) {
                entry.installed = None;
            }
            self.update_settings(|s| {
                s.pending_app_settings.remove(app.id);
                s.failed_auto.remove(app.id);
            });
        }
        self.finish_task(app.id, result.map(|()| format!("{} was removed", app.name)))
    }

    pub fn open(&self, id: &str) -> Result<(), String> {
        let app = find(id)?;
        match app.kind {
            Kind::Web(web) => platform::open_url(web.url),
            _ => {
                self.refresh_local();
                let installed = self.installed(app.id).ok_or("The app isn't installed")?;
                platform::launch(&installed)
            }
        }
    }

    pub fn open_repo(&self, id: &str) -> Result<(), String> {
        let app = find(id)?;
        platform::open_url(&app.repo_url())
    }

    /// The name to suggest when saving an iPhone build.
    pub async fn ipa_file_name(&self, id: &str) -> Result<String, String> {
        let app = find(id)?;
        let Kind::Ios(_) = app.kind else {
            return Err("Only iPhone apps are downloaded as files".into());
        };
        let latest = self.latest_for(app).await?;
        let tag = latest.tag.unwrap_or_default();
        Ok(format!("{}-{tag}.ipa", app.name))
    }

    /// Saves the newest iPhone build to `dest`, after checking it against the release's list.
    pub async fn download_ipa(&self, id: &str, dest: PathBuf) -> Result<String, String> {
        let app = find(id)?;
        let Kind::Ios(_) = app.kind else {
            return Err("Only iPhone apps are downloaded as files".into());
        };
        let cancel = self.start_task(app.id, Action::Downloading)?;
        let result = async {
            let latest = self.latest_for(app).await?;
            let folder = dest.parent().ok_or("Choose a folder to save to")?;
            let tmp = folder.join(format!(".TruongLauncher-{}-{}", app.id, std::process::id()));
            let _ = std::fs::remove_dir_all(&tmp);
            std::fs::create_dir(&tmp).map_err(|e| format!("Could not save there: {e}"))?;
            let cleanup = scopeguard(tmp.clone());
            let file = self
                .net
                .fetch_verified(app, &latest, &tmp, self.progress(app.id), &cancel)
                .await
                .map_err(|e| e.to_string())?;
            std::fs::rename(&file, &dest).map_err(|e| format!("Could not save the file: {e}"))?;
            drop(cleanup);
            let label = latest.label.clone();
            self.update_settings(|s| {
                s.last_downloaded.insert(app.id.to_string(), label);
            });
            let folder_name = folder
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| folder.display().to_string());
            Ok(format!(
                "Saved {} {} to {folder_name}",
                app.name, latest.label
            ))
        }
        .await;
        self.finish_task(app.id, result)
    }

    pub fn cancel(&self, id: &str) {
        if let Some(task) = self.entries.lock().get(id).and_then(|e| e.task.as_ref()) {
            task.cancel.store(true, Ordering::Relaxed);
        }
    }

    pub fn clear_error(&self, id: &str) {
        if let Some(entry) = self.entries.lock().get_mut(id) {
            entry.error = None;
        }
        self.emit(false);
    }

    /// Turns every app's own automatic updates on or off. Apps that are open get the change
    /// when they close, so they can't write their old value back over it.
    pub fn set_apps_auto_update(&self, enabled: bool) -> Settings {
        self.refresh_local();
        let targets: Vec<(&'static CatalogApp, bool)> = {
            let entries = self.entries.lock();
            catalog::APPS
                .iter()
                .filter(|a| platform::has_own_auto_update(a))
                .filter_map(|a| {
                    let entry = entries.get(a.id)?;
                    entry.installed.as_ref()?;
                    // Native apps read their settings live; others only when they start.
                    let wait = !entry.pids.is_empty() && matches!(a.kind, Kind::Desktop(_));
                    Some((a, wait))
                })
                .collect()
        };
        let mut pending = Vec::new();
        for (app, wait) in targets {
            if wait {
                pending.push(app.id);
            } else if let Err(err) = platform::write_app_auto_update(app, enabled) {
                tracing::warn!("{}: {err}", app.name);
                pending.push(app.id);
            }
        }
        self.update_settings(|s| {
            s.apps_auto_update = enabled;
            s.pending_app_settings.clear();
            for id in pending {
                s.pending_app_settings.insert(id.to_string(), enabled);
            }
        });
        self.wake.notify_one();
        self.emit(false);
        self.settings()
    }

    /// Something a restart of the launcher would cut short.
    pub fn busy_reason(&self) -> Option<String> {
        self.entries
            .lock()
            .values()
            .any(|e| e.task.is_some())
            .then(|| "The launcher is installing or downloading an app".to_string())
    }

    /// Installed apps with a newer release that are closed and whose last automatic install of
    /// that version did not fail recently.
    pub fn auto_update_candidates(&self) -> Vec<&'static str> {
        let failed = self.settings.lock().failed_auto.clone();
        let now = unix_now();
        self.views()
            .into_iter()
            .filter(|v| v.update_available && !v.running && v.task.is_none() && v.installable)
            .filter(|v| {
                let latest = v.latest_version.clone().unwrap_or_default();
                !failed.get(v.id).is_some_and(|(version, at)| {
                    *version == latest && now.saturating_sub(*at) < AUTO_RETRY.as_secs()
                })
            })
            .map(|v| v.id)
            .collect()
    }

    pub fn record_auto_failure(&self, id: &str) {
        let latest = self
            .entries
            .lock()
            .get(id)
            .and_then(|e| e.latest.as_ref().map(|l| l.label.clone()))
            .unwrap_or_default();
        self.update_settings(|s| {
            s.failed_auto.insert(id.to_string(), (latest, unix_now()));
        });
    }

    /// For the tray menu: installed apps (name, id) and how many have updates.
    pub fn tray_summary(&self) -> (Vec<(&'static str, &'static str)>, usize) {
        let views = self.views();
        let installed = views
            .iter()
            .filter(|v| v.installed_version.is_some())
            .map(|v| (v.id, v.name))
            .collect();
        let updates = views.iter().filter(|v| v.update_available).count();
        (installed, updates)
    }
}

/// Removes a folder when dropped.
struct Cleanup(PathBuf);

impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn scopeguard(dir: PathBuf) -> Cleanup {
    Cleanup(dir)
}
