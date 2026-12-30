//! What differs between macOS and Windows: finding an installed app, installing, removing,
//! opening and quitting it.
use launcher_core::catalog::{CatalogApp, ExtraData, Kind, SettingsDir};
use std::path::{Path, PathBuf};

#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
pub use mac::*;

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub use windows::*;

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod other;
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub use other::*;

/// An app found on this computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub version: String,
    /// The `.app` bundle on macOS, the install folder on Windows. Every process of the app runs
    /// from inside it.
    pub location: PathBuf,
    /// What to start: the `.app` bundle on macOS, the main `.exe` on Windows.
    pub launch: PathBuf,
}

/// True when this computer can install `app` (as opposed to download or open it).
pub fn installable_here(app: &CatalogApp) -> bool {
    match app.kind {
        Kind::Desktop(_) => cfg!(any(target_os = "macos", target_os = "windows")),
        Kind::MacNative(_) => cfg!(target_os = "macos"),
        Kind::WindowsNative(_) => cfg!(target_os = "windows"),
        Kind::Ios(_) | Kind::Web(_) => false,
    }
}

/// The folder a data root points to on this computer.
pub fn settings_dir(dir: SettingsDir) -> Option<PathBuf> {
    match dir {
        SettingsDir::LocalData(name) => if cfg!(target_os = "windows") {
            dirs::data_local_dir()
        } else {
            dirs::data_dir()
        }
        .map(|d| d.join(name)),
        SettingsDir::RoamingData(name) => dirs::data_dir().map(|d| d.join(name)),
        SettingsDir::PerOs { mac, windows } => {
            if cfg!(target_os = "windows") {
                dirs::data_local_dir().map(|d| windows.split('\\').fold(d, |d, part| d.join(part)))
            } else {
                dirs::data_dir().map(|d| d.join(mac))
            }
        }
    }
}

/// The app's own `TruongX` data folder on this computer (it may not exist yet).
pub fn app_home(app: &CatalogApp) -> Option<PathBuf> {
    match app.kind {
        Kind::Desktop(d) => settings_dir(SettingsDir::LocalData(d.home)),
        _ => None,
    }
}

/// True once the app has moved its files into its own `TruongX` folder: the move writes
/// `layout.json` there last (TruongTemplate `data_home.rs`).
fn has_moved(home: &Path) -> bool {
    #[derive(serde::Deserialize)]
    struct Layout {
        version: u32,
    }
    std::fs::read(home.join("layout.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Layout>(&bytes).ok())
        .is_some_and(|layout| layout.version >= 1)
}

/// Where the app keeps `auto_update.json` right now. Before the move: the folder it used
/// before. After: the `TruongX` folder, or its `data` folder if the app keeps the file there.
pub fn auto_update_dir(app: &CatalogApp) -> Option<PathBuf> {
    let Kind::Desktop(desktop) = app.kind else {
        return None;
    };
    let old = desktop.auto_update.and_then(settings_dir)?;
    match app_home(app) {
        Some(home) if has_moved(&home) => {
            let data = home.join("data");
            Some(
                if data.join("auto_update.json").is_file()
                    && !home.join("auto_update.json").is_file()
                {
                    data
                } else {
                    home
                },
            )
        }
        _ => Some(old),
    }
}

/// Turns an app's own "Install updates automatically" setting on or off. Only call this while
/// the app is closed: a running app keeps the setting in memory and would write its own value
/// back. Other fields in the file (such as a remembered failed update) are kept.
pub fn write_app_auto_update(app: &CatalogApp, enabled: bool) -> Result<(), String> {
    match app.kind {
        Kind::Desktop(_) => {
            let Some(dir) = auto_update_dir(app) else {
                return Ok(());
            };
            write_auto_update_json(&dir, enabled)
        }
        Kind::MacNative(native) => match native.auto_update_default {
            Some(key) => write_user_default(native.identifier, key, enabled),
            None => Ok(()),
        },
        Kind::WindowsNative(_) | Kind::Ios(_) | Kind::Web(_) => Ok(()),
    }
}

/// True when the app has an automatic-update setting the launcher can turn on.
pub fn has_own_auto_update(app: &CatalogApp) -> bool {
    match app.kind {
        Kind::Desktop(d) => d.auto_update.is_some(),
        Kind::MacNative(n) => n.auto_update_default.is_some(),
        Kind::WindowsNative(_) | Kind::Ios(_) | Kind::Web(_) => false,
    }
}

fn write_auto_update_json(dir: &Path, enabled: bool) -> Result<(), String> {
    let path = dir.join("auto_update.json");
    let mut value = std::fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .filter(serde_json::Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}));
    if value.get("enabled").and_then(serde_json::Value::as_bool) == Some(enabled) {
        return Ok(());
    }
    value["enabled"] = serde_json::Value::Bool(enabled);
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.launcher-tmp");
    let bytes = serde_json::to_vec(&value).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })
}

/// Moves `path` to the Trash or Recycle Bin when it exists.
pub fn trash_if_present(path: &Path) -> Result<(), String> {
    if std::fs::symlink_metadata(path).is_err() {
        return Ok(());
    }
    trash_item(path)
}

// Older TruongFlix installations save completed downloads alongside the database.
// Only clean known application entries in that directory. The installed app's
// cleanup handles migrated data, credentials and registrations.
fn identifier_entries(app: &CatalogApp, path: &Path) -> Vec<PathBuf> {
    let webview = path.parent().is_some_and(|dir| {
        dir.ends_with("WebKit") || dir.ends_with("HTTPStorages") || dir.ends_with("Caches")
    });
    if app.id != "truongflix" || !path.ends_with("com.iantruong.truongflix") || webview {
        return vec![path.to_owned()];
    }
    if !std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir()) {
        return vec![];
    }
    [
        "truongflix.db",
        "truongflix.db-wal",
        "truongflix.db-shm",
        "truongflix.db-journal",
        "torrent-session",
        "torrent-dht",
        "torrent-download-folders",
        "torrent-file-deletes",
        "file-move-receipts",
        "soulseek-dropped.json",
        "router-off.json",
        "subtitle-fonts",
        "subtitles",
        "stream-cache",
        "restore-pending.db",
        "restore-in-progress.db",
        "restore-next-recovery.db",
        "Before restore.truongflix-backup",
        "tailscale-serve-port",
        "EBWebView",
        ".window-state.json",
    ]
    .iter()
    .map(|s| path.join(s))
    .collect()
}

pub fn trash_identifier_data(app: &CatalogApp, path: &Path) -> Result<(), String> {
    for item in identifier_entries(app, path) {
        trash_if_present(&item)?;
    }
    Ok(())
}

/// The extra data folders an app lists in the catalog, each with the entries to keep.
pub fn extra_data_paths(app: &CatalogApp) -> Vec<(PathBuf, &'static [&'static str])> {
    let extra: &[ExtraData] = match app.kind {
        Kind::Desktop(d) => d.extra_data,
        Kind::MacNative(n) => n.extra_data,
        Kind::WindowsNative(n) => n.extra_data,
        Kind::Ios(_) | Kind::Web(_) => &[],
    };
    let mut paths: Vec<(PathBuf, &'static [&'static str])> = extra
        .iter()
        .filter_map(|e| settings_dir(e.dir).map(|p| (p, e.keep)))
        .collect();
    // The app's own TruongX folder. Only the entries the shared layout creates go, never the
    // folder as a whole: on Windows it is also where the app is installed. Files the catalog
    // keeps (Photo's phone uploads) stay inside `data`. An app still on its old layout that
    // already kept its files in this folder (Photo) is cleared as the catalog says.
    if let Some(home) = app_home(app) {
        let listed = paths.iter().position(|(p, _)| *p == home);
        if has_moved(&home) || listed.is_none() {
            let keep: &'static [&'static str] = listed.map_or(&[], |i| paths[i].1);
            if let Some(i) = listed {
                paths.remove(i);
            }
            for name in crate::data_home::APP_DATA_ENTRIES {
                // TruongFlix removes its database and migration snapshots itself. Leave
                // personal files and exported backups in these directories alone.
                if app.id == "truongflix" && matches!(name, "data" | "backups") {
                    continue;
                }
                paths.push((home.join(name), if name == "data" { keep } else { &[] }));
            }
        }
    }
    paths
}

/// Moves `path` to the Trash or Recycle Bin, except the entries inside it named in `keep` (the
/// user's own files; `a/b` keeps `b` inside `a`). A folder goes when nothing in it is kept.
pub fn trash_keeping(path: &Path, keep: &[&str]) -> Result<(), String> {
    trash_keeping_with(path, keep, &mut |p| trash_item(p))
}

fn trash_keeping_with(
    path: &Path,
    keep: &[&str],
    trash: &mut dyn FnMut(&Path) -> Result<(), String>,
) -> Result<(), String> {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return Ok(());
    };
    if keep.is_empty() || !meta.is_dir() {
        return trash(path);
    }
    let entries = std::fs::read_dir(path).map_err(|e| e.to_string())?;
    let mut kept = false;
    for entry in entries.flatten() {
        let entry_path = entry.path();
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            trash(&entry_path)?;
            continue;
        };
        let is_dir = entry.file_type().is_ok_and(|t| t.is_dir());
        let empty_dir =
            is_dir && std::fs::read_dir(&entry_path).is_ok_and(|mut e| e.next().is_none());
        if keep.iter().any(|k| name.eq_ignore_ascii_case(k)) {
            if empty_dir {
                trash(&entry_path)?;
            } else {
                kept = true;
            }
            continue;
        }
        // Keep entries deeper inside this one (`data/uploads` keeps `uploads` in `data`).
        let inner: Vec<&str> = keep
            .iter()
            .filter_map(|k| {
                let (head, rest) = k.split_once('/')?;
                head.eq_ignore_ascii_case(&name).then_some(rest)
            })
            .collect();
        if is_dir && !inner.is_empty() {
            trash_keeping_with(&entry_path, &inner, trash)?;
            if std::fs::symlink_metadata(&entry_path).is_ok() {
                kept = true;
            }
            continue;
        }
        trash(&entry_path)?;
    }
    if !kept {
        trash(path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trash_keeps_nested_user_files() {
        let dir = std::env::temp_dir().join(format!("launcher-keep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("data/uploads")).unwrap();
        std::fs::create_dir_all(dir.join("cache")).unwrap();
        std::fs::write(dir.join("data/uploads/IMG_1.heic"), b"x").unwrap();
        std::fs::write(dir.join("data/library.db"), b"x").unwrap();
        std::fs::write(dir.join("settings.json"), b"{}").unwrap();
        // Delete for real in the test instead of moving to the Trash.
        let mut remove = |p: &Path| {
            if p.is_dir() {
                std::fs::remove_dir_all(p)
            } else {
                std::fs::remove_file(p)
            }
            .map_err(|e| e.to_string())
        };
        trash_keeping_with(&dir, &["uploads", "data/uploads"], &mut remove).unwrap();
        assert!(dir.join("data/uploads/IMG_1.heic").is_file());
        assert!(!dir.join("data/library.db").exists());
        assert!(!dir.join("cache").exists());
        assert!(!dir.join("settings.json").exists());
        // With nothing left to keep, the folder itself goes.
        std::fs::remove_file(dir.join("data/uploads/IMG_1.heic")).unwrap();
        trash_keeping_with(&dir, &["uploads", "data/uploads"], &mut remove).unwrap();
        assert!(!dir.exists());
    }

    #[test]
    fn radar_installs_on_windows_only() {
        let app = launcher_core::catalog::find("truongradar").unwrap();
        assert_eq!(installable_here(app), cfg!(target_os = "windows"));
        assert!(!has_own_auto_update(app));
        assert!(app_home(app).is_none());
        // Its settings folder, not the folder it is installed in.
        let data = extra_data_paths(app);
        assert_eq!(data.len(), 1);
        assert!(data[0].0.ends_with("TruongRadar") && data[0].1.is_empty());
    }

    #[test]
    fn has_moved_needs_the_layout_file() {
        let dir = std::env::temp_dir().join(format!("launcher-moved-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("data")).unwrap();
        std::fs::write(dir.join("settings.json"), b"{}").unwrap();
        assert!(!has_moved(&dir));
        std::fs::write(dir.join("layout.json"), br#"{"version":0}"#).unwrap();
        assert!(!has_moved(&dir));
        std::fs::write(dir.join("layout.json"), br#"{"version":1,"movedAt":5}"#).unwrap();
        assert!(has_moved(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn flix_shares_update_preferences_and_keeps_legacy_downloads() {
        let app = launcher_core::catalog::find("truongflix").unwrap();
        assert!(has_own_auto_update(app));
        let Kind::Desktop(flix) = app.kind else {
            panic!()
        };
        assert!(matches!(
            flix.auto_update,
            Some(SettingsDir::LocalData("TruongFlix"))
        ));
        assert_eq!(flix.home, "TruongFlix");
        assert!(!extra_data_paths(app).iter().any(|(path, _)| {
            path.ends_with("TruongFlix/data") || path.ends_with("TruongFlix/backups")
        }));
        let web = Path::new("Library/WebKit/com.iantruong.truongflix");
        assert_eq!(identifier_entries(app, web), vec![web.to_owned()]);
        let dir = std::env::temp_dir()
            .join(format!("launcher-flix-{}", std::process::id()))
            .join(flix.identifier);
        std::fs::create_dir_all(dir.join("downloads")).unwrap();
        std::fs::write(dir.join("downloads/movie.mp4"), b"video").unwrap();
        std::fs::write(dir.join("other.txt"), b"keep").unwrap();
        std::fs::write(dir.join("truongflix.db"), b"database").unwrap();
        for file in identifier_entries(app, &dir) {
            if file.is_file() {
                std::fs::remove_file(file).unwrap();
            }
        }
        assert!(!dir.join("truongflix.db").exists());
        assert!(dir.join("downloads/movie.mp4").is_file());
        assert!(dir.join("other.txt").is_file());
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }

    #[test]
    fn auto_update_json_keeps_other_fields() {
        let dir = std::env::temp_dir().join(format!("launcher-au-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        write_auto_update_json(&dir, true).unwrap();
        let read = |d: &Path| -> serde_json::Value {
            serde_json::from_slice(&std::fs::read(d.join("auto_update.json")).unwrap()).unwrap()
        };
        assert_eq!(read(&dir)["enabled"], true);
        std::fs::write(
            dir.join("auto_update.json"),
            br#"{"enabled":true,"failed":{"version":"1.0.0","at":1,"error":"x"}}"#,
        )
        .unwrap();
        write_auto_update_json(&dir, false).unwrap();
        let value = read(&dir);
        assert_eq!(value["enabled"], false);
        assert_eq!(value["failed"]["version"], "1.0.0");
        std::fs::write(dir.join("auto_update.json"), b"not json").unwrap();
        write_auto_update_json(&dir, true).unwrap();
        assert_eq!(read(&dir)["enabled"], true);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
