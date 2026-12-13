//! The launcher's own saved choices, in `launcher.json` in its data folder.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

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

pub struct Store {
    path: PathBuf,
}

impl Store {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            path: data_dir.join("launcher.json"),
        }
    }

    pub fn load(&self) -> Settings {
        std::fs::read(&self.path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, settings: &Settings) -> Result<(), String> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let bytes = serde_json::to_vec_pretty(settings).map_err(|e| e.to_string())?;
        let tmp = self.path.with_extension("json.tmp");
        std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &self.path).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_survives_a_bad_file() {
        let dir = std::env::temp_dir().join(format!("launcher-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::new(&dir);
        assert_eq!(store.load(), Settings::default());
        let mut s = Settings {
            apps_auto_update: true,
            ..Default::default()
        };
        s.pending_app_settings.insert("truongclips".into(), true);
        s.last_downloaded
            .insert("truongcam".into(), "Build 30".into());
        store.save(&s).unwrap();
        assert_eq!(store.load(), s);
        std::fs::write(dir.join("launcher.json"), b"{").unwrap();
        assert_eq!(store.load(), Settings::default());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
