//! The launcher's own saved choices: the `"launcher"` key of `settings.json` in its TruongLauncher
//! folder (`settings_file.rs`). Builds before that kept them in `launcher.json` in Tauri's
//! identifier folder, which is read once and left alone so an older build still finds it.
use crate::settings_file::Settings as SettingsFile;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Turn on each app's own automatic updates, and update closed apps at a quiet moment.
    pub apps_auto_update: bool,
    /// App settings still to write, kept until the app is closed (a running app would write its
    /// own value back over ours).
    pub pending_app_settings: BTreeMap<String, bool>,
    /// The last iPhone build saved from each app, as shown ("Build 30").
    pub last_downloaded: BTreeMap<String, String>,
    /// A version whose automatic install failed, and when (seconds since 1970), so it is not
    /// retried for a while.
    pub failed_auto: BTreeMap<String, (String, u64)>,
}

/// The settings key the launcher's choices are saved under.
const KEY: &str = "launcher";

pub struct Store {
    handle: AppHandle,
    legacy_file: PathBuf,
}

impl Store {
    pub fn new(handle: AppHandle, legacy_dir: &Path) -> Self {
        Self {
            handle,
            legacy_file: legacy_dir.join("launcher.json"),
        }
    }

    pub fn load(&self) -> Settings {
        let file = self.handle.try_state::<SettingsFile>();
        if let Some(saved) = file.as_ref().and_then(|f| f.get(KEY)) {
            return from_value(saved);
        }
        // First start with settings.json: bring the old file's choices over once.
        let settings = read_legacy(&self.legacy_file);
        if settings != Settings::default() {
            if let Some(file) = file {
                if let Err(err) = file.set(KEY, to_value(&settings)) {
                    tracing::error!("Couldn't save the launcher's settings: {err}");
                }
            }
        }
        settings
    }

    pub fn save(&self, settings: &Settings) -> Result<(), String> {
        let file = self
            .handle
            .try_state::<SettingsFile>()
            .ok_or("No settings file")?;
        file.set(KEY, to_value(settings))
    }
}

fn from_value(value: Value) -> Settings {
    serde_json::from_value(value).unwrap_or_default()
}

fn to_value(settings: &Settings) -> Value {
    serde_json::to_value(settings).unwrap_or(Value::Null)
}

fn read_legacy(path: &Path) -> Settings {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_old_file_and_survives_bad_ones() {
        let dir = std::env::temp_dir().join(format!("launcher-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("launcher.json");
        assert_eq!(read_legacy(&file), Settings::default());
        let mut s = Settings {
            apps_auto_update: true,
            ..Default::default()
        };
        s.pending_app_settings.insert("truongclips".into(), true);
        s.last_downloaded
            .insert("truongcam".into(), "Build 30".into());
        s.failed_auto
            .insert("truongphoto".into(), ("1.0.4".into(), 12));
        std::fs::write(&file, serde_json::to_vec(&s).unwrap()).unwrap();
        assert_eq!(read_legacy(&file), s);
        assert_eq!(from_value(to_value(&s)), s);
        std::fs::write(&file, b"{").unwrap();
        assert_eq!(read_legacy(&file), Settings::default());
        assert_eq!(from_value(Value::from("junk")), Settings::default());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
