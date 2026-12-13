//! Tauri's `latest.json` update feed.
use serde::Deserialize;
use std::collections::HashMap;

/// The platform key for this computer, or `None` where the apps have no build.
pub const fn platform_key() -> Option<&'static str> {
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        Some("darwin-aarch64")
    } else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        Some("windows-x86_64")
    } else {
        None
    }
}

#[derive(Debug, Deserialize)]
struct RawFeed {
    version: String,
    #[serde(default)]
    notes: Option<String>,
    #[serde(default)]
    platforms: HashMap<String, RawPlatform>,
}

#[derive(Debug, Deserialize)]
struct RawPlatform {
    signature: String,
    url: String,
}

/// What the feed offers for one platform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    pub notes: Option<String>,
    /// `None` when this release has no build for the platform.
    pub download: Option<Download>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Download {
    pub url: String,
    pub signature: String,
}

/// Reads the feed and picks the build for `platform`. The download must come from the app's own
/// GitHub releases; anything else is ignored even though it would also need a valid signature.
pub fn parse(json: &[u8], repo: &str, platform: Option<&str>) -> Result<Release, String> {
    let raw: RawFeed =
        serde_json::from_slice(json).map_err(|e| format!("The update feed is unreadable: {e}"))?;
    let version = raw
        .version
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();
    if crate::version::parts(&version).is_none() {
        return Err(format!(
            "The update feed has an unreadable version: {}",
            raw.version
        ));
    }
    let prefix = format!(
        "https://github.com/{}/{repo}/releases/download/",
        crate::catalog::OWNER
    );
    let download = platform
        .and_then(|p| raw.platforms.get(p))
        .filter(|p| p.url.starts_with(&prefix) && !p.url[prefix.len()..].contains(".."))
        .map(|p| Download {
            url: p.url.clone(),
            signature: p.signature.clone(),
        });
    let notes = raw
        .notes
        .map(|n| n.chars().take(4000).collect::<String>())
        .filter(|n| !n.trim().is_empty());
    Ok(Release {
        version,
        notes,
        download,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FEED: &str = r#"{
      "version": "v0.1.150",
      "notes": "- Automatic updates",
      "platforms": {
        "darwin-aarch64": {"signature": "c2ln", "url": "https://github.com/iant4093/TruongPhoto/releases/download/v0.1.150/TruongPhoto-macOS.app.tar.gz"},
        "windows-x86_64": {"signature": "c2ln", "url": "https://evil.example/TruongPhoto-Windows-Setup.exe"}
      }
    }"#;

    #[test]
    fn picks_the_platform_build_from_the_apps_own_releases() {
        let mac = parse(FEED.as_bytes(), "TruongPhoto", Some("darwin-aarch64")).unwrap();
        assert_eq!(mac.version, "0.1.150");
        assert!(mac
            .download
            .unwrap()
            .url
            .ends_with("TruongPhoto-macOS.app.tar.gz"));
        let win = parse(FEED.as_bytes(), "TruongPhoto", Some("windows-x86_64")).unwrap();
        assert!(win.download.is_none());
        let other_repo = parse(FEED.as_bytes(), "TruongSync", Some("darwin-aarch64")).unwrap();
        assert!(other_repo.download.is_none());
    }

    #[test]
    fn rejects_unreadable_feeds() {
        assert!(parse(b"{}", "TruongPhoto", None).is_err());
        assert!(parse(br#"{"version":"latest"}"#, "TruongPhoto", None).is_err());
    }
}
