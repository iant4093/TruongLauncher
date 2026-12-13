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

/// Turns an app's own "Install updates automatically" setting on or off. Only call this while
/// the app is closed: a running app keeps the setting in memory and would write its own value
/// back. Other fields in the file (such as a remembered failed update) are kept.
pub fn write_app_auto_update(app: &CatalogApp, enabled: bool) -> Result<(), String> {
    match app.kind {
        Kind::Desktop(desktop) => {
            let Some(dir) = desktop.auto_update.and_then(settings_dir) else {
                return Ok(());
            };
            write_auto_update_json(&dir, enabled)
        }
        Kind::MacNative(native) => match native.auto_update_default {
            Some(key) => write_user_default(native.identifier, key, enabled),
            None => Ok(()),
        },
        Kind::Ios(_) | Kind::Web(_) => Ok(()),
    }
}

/// True when the app has an automatic-update setting the launcher can turn on.
pub fn has_own_auto_update(app: &CatalogApp) -> bool {
    match app.kind {
        Kind::Desktop(d) => d.auto_update.is_some(),
        Kind::MacNative(n) => n.auto_update_default.is_some(),
        Kind::Ios(_) | Kind::Web(_) => false,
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

/// The extra data folders an app lists in the catalog, each with the entries to keep.
pub fn extra_data_paths(app: &CatalogApp) -> Vec<(PathBuf, &'static [&'static str])> {
    let extra: &[ExtraData] = match app.kind {
        Kind::Desktop(d) => d.extra_data,
        Kind::MacNative(n) => n.extra_data,
        Kind::Ios(_) | Kind::Web(_) => &[],
    };
    extra
        .iter()
        .filter_map(|e| settings_dir(e.dir).map(|p| (p, e.keep)))
        .collect()
}

/// Moves `path` to the Trash or Recycle Bin, except the entries directly inside it named in
/// `keep` (the user's own files). The folder itself goes when nothing in it is kept.
pub fn trash_keeping(path: &Path, keep: &[&str]) -> Result<(), String> {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return Ok(());
    };
    if keep.is_empty() || !meta.is_dir() {
        return trash_item(path);
    }
    let entries = std::fs::read_dir(path).map_err(|e| e.to_string())?;
    let mut kept = false;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let keep_it = name
            .to_str()
            .is_some_and(|n| keep.iter().any(|k| n.eq_ignore_ascii_case(k)));
        let empty_dir = entry.file_type().is_ok_and(|t| t.is_dir())
            && std::fs::read_dir(entry.path()).is_ok_and(|mut e| e.next().is_none());
        if keep_it && !empty_dir {
            kept = true;
            continue;
        }
        trash_item(&entry.path())?;
    }
    if !kept {
        trash_item(path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
