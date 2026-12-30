//! The apps TruongLauncher knows about. Baked into the launcher on purpose: the keys that every
//! download is checked against ship with the launcher itself and are never read from the network.
use serde::Serialize;

/// The GitHub account every app is published under.
pub const OWNER: &str = "iant4093";

/// How an app is published and installed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Tauri desktop app for Mac and Windows, released with a signed `latest.json` feed.
    Desktop(Desktop),
    /// Native Mac app released as a zip or disk image under a tag.
    MacNative(MacNative),
    /// Native Windows app released as an Inno Setup installer under a `vX.Y.Z` tag.
    WindowsNative(WindowsNative),
    /// iPhone app released as an unsigned IPA the user signs with their own tool.
    Ios(Ios),
    /// A website that opens in the default browser.
    Web(Web),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Desktop {
    /// `productName`: the `.app` bundle name on Mac and the Windows uninstall key.
    pub product: &'static str,
    /// The app's bundle identifier (`identifier` in `tauri.conf.json`).
    pub identifier: &'static str,
    /// `plugins.updater.pubkey` from the app's `tauri.conf.json` (base64 minisign key).
    pub pubkey: &'static str,
    /// Where the app kept `auto_update.json` before it moved to its own `TruongX` folder, or
    /// `None` when it has no automatic updates. Once moved, the file is in [`Desktop::home`].
    pub auto_update: Option<SettingsDir>,
    /// The app's own data folder, the same name on both systems: `~/Library/Application
    /// Support/<home>` on Mac, `%LOCALAPPDATA%\<home>` on Windows. It holds `settings.json`,
    /// `data`, `cache` and `logs` once the app has moved there.
    pub home: &'static str,
    /// Extra data folders to move to the Trash on "Also delete data", besides the
    /// identifier-named ones.
    pub extra_data: &'static [ExtraData],
}

/// A data folder an app keeps outside its identifier-named folders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtraData {
    pub dir: SettingsDir,
    /// Entries inside `dir` that hold the user's own files (photos sent from the phone, for
    /// example) and are never deleted. `a/b` keeps `b` inside `a`.
    pub keep: &'static [&'static str],
}

impl ExtraData {
    pub const fn all(dir: SettingsDir) -> Self {
        Self { dir, keep: &[] }
    }
}

/// A folder under the per-user data roots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsDir {
    /// `~/Library/Application Support/<id>` on Mac, `%LOCALAPPDATA%\<id>` on Windows
    /// (Tauri's `app_local_data_dir`).
    LocalData(&'static str),
    /// `~/Library/Application Support/<name>` on Mac, `%APPDATA%\<name>` on Windows
    /// (`dirs::data_dir`).
    RoamingData(&'static str),
    /// `~/Library/Application Support/<mac>` on Mac, `%LOCALAPPDATA%\<windows>` on Windows,
    /// for folders named differently on each (the `directories` crate's `ProjectDirs`).
    /// `windows` may hold more than one folder, separated by `\`.
    PerOs {
        mac: &'static str,
        windows: &'static str,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MacNative {
    /// The bundle name, for example `TruongCleaner.app`.
    pub bundle: &'static str,
    pub identifier: &'static str,
    /// The release file to install.
    pub asset: MacAsset,
    /// Tag style and how a tag maps to the installed version.
    pub tags: TagStyle,
    /// Raw Ed25519 public keys (base64) that `SHA256SUMS.sig` must verify against. Empty means
    /// the release carries only `SHA256SUMS`, which is still checked.
    pub sums_keys: &'static [&'static str],
    /// `UserDefaults` key for the app's own "install updates automatically" switch.
    pub auto_update_default: Option<&'static str>,
    /// Data folders besides the identifier-named ones, moved to the Trash on "Also delete data".
    pub extra_data: &'static [ExtraData],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MacAsset {
    Zip(&'static str),
    Dmg(&'static str),
}

impl MacAsset {
    pub fn file(self) -> &'static str {
        match self {
            MacAsset::Zip(f) | MacAsset::Dmg(f) => f,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagStyle {
    /// `build-N`; the app's `CFBundleVersion` is `N + offset`.
    Build { bundle_version_offset: u64 },
    /// `vX.Y.Z`; the app's `CFBundleShortVersionString` is `X.Y.Z`.
    Semver,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ios {
    pub asset: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Web {
    pub url: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowsNative {
    /// The installer's record under the Windows Uninstall key: Inno Setup's `AppId` plus `_is1`.
    pub uninstall_key: &'static str,
    /// The installer in the release, checked against the release's `SHA256SUMS`.
    pub asset: &'static str,
    /// Data folders moved to the Recycle Bin on "Also delete data".
    pub extra_data: &'static [ExtraData],
}

/// Which computers an app can be installed on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Platforms {
    MacAndWindows,
    MacOnly,
    WindowsOnly,
    Iphone,
    Web,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CatalogApp {
    pub id: &'static str,
    pub name: &'static str,
    pub repo: &'static str,
    pub blurb: &'static str,
    pub kind: Kind,
}

impl CatalogApp {
    pub fn platforms(&self) -> Platforms {
        match self.kind {
            Kind::Desktop(_) => Platforms::MacAndWindows,
            Kind::MacNative(_) => Platforms::MacOnly,
            Kind::WindowsNative(_) => Platforms::WindowsOnly,
            Kind::Ios(_) => Platforms::Iphone,
            Kind::Web(_) => Platforms::Web,
        }
    }

    pub fn repo_url(&self) -> String {
        format!("https://github.com/{OWNER}/{}", self.repo)
    }

    /// The address `releases/latest` redirects from, which names the newest tag.
    pub fn latest_release_url(&self) -> String {
        format!("https://github.com/{OWNER}/{}/releases/latest", self.repo)
    }

    pub fn asset_url(&self, tag: &str, file: &str) -> String {
        format!(
            "https://github.com/{OWNER}/{}/releases/download/{tag}/{file}",
            self.repo
        )
    }

    pub fn feed_url(&self) -> Option<String> {
        matches!(self.kind, Kind::Desktop(_)).then(|| {
            format!(
                "https://github.com/{OWNER}/{}/releases/latest/download/latest.json",
                self.repo
            )
        })
    }
}

const fn desktop(
    id: &'static str,
    name: &'static str,
    blurb: &'static str,
    identifier: &'static str,
    pubkey: &'static str,
    auto_update: Option<SettingsDir>,
    extra_data: &'static [ExtraData],
) -> CatalogApp {
    CatalogApp {
        id,
        name,
        repo: name,
        blurb,
        kind: Kind::Desktop(Desktop {
            product: name,
            home: name,
            identifier,
            pubkey,
            auto_update,
            extra_data,
        }),
    }
}

/// Every app, in the order the library shows them.
pub const APPS: &[CatalogApp] = &[
    desktop(
        "truongphoto",
        "TruongPhoto",
        "Self-hosted photo library with on-device search.",
        "com.iantruong.truongphoto",
        "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDU5N0Y3OEMzM0FBNkM0NUMKUldSY3hLWTZ3M2gvV1ZMVnBOUUgrY05zR1ZDMnlrbTBDUmFvRzFOVjVaR0p1K1V0RXFtQlhBRjgK",
        Some(SettingsDir::LocalData("com.iantruong.truongphoto")),
        // Library, thumbnails, caches and models; `uploads` (`data/uploads` once moved) holds
        // photos sent from the phone.
        &[ExtraData {
            dir: SettingsDir::LocalData("TruongPhoto"),
            keep: &["uploads", "data/uploads"],
        }],
    ),
    desktop(
        "truongsync",
        "TruongSync",
        "SD card import, Google Drive sync and geotagging.",
        "com.iantruong.truongsync",
        "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDE1M0FBQTJDMUZBRTUwQkIKUldTN1VLNGZMS282RmVjMDVxb3IvcWJiMjZEcXBmMXNBNDVkb2hpaXFZZFB2NXJtZUxGaUFVT1gK",
        Some(SettingsDir::RoamingData("TruongSync")),
        &[ExtraData::all(SettingsDir::RoamingData("TruongSync"))],
    ),
    desktop(
        "truongclips",
        "TruongClips",
        "Instant replay recorder with a clip library and editor.",
        "com.truong.clips",
        "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDlBOTM1NzZGNjQ4MEMxRTQKUldUa3dZQmtiMWVUbWc4bnRzV3k0ZGlOVSt5VXhMNVJ1U0xsK1hPakdmYlJzUVpxUC84RnVYZVMK",
        Some(SettingsDir::LocalData("com.truong.clips")),
        // Settings, library, replay buffer, previews and models. Saved clips are elsewhere.
        &[ExtraData::all(SettingsDir::PerOs {
            mac: "com.truong.TruongClips",
            windows: "truong\\TruongClips",
        })],
    ),
    desktop(
        "truongstream",
        "TruongStream",
        "Turns Canon, Sony, Nikon and Fujifilm cameras into webcams.",
        "com.iantruong.truongstream",
        "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDE3OUI4MTM0QTBGREM4NTEKUldSUnlQMmdOSUdiRi94K0dMYlhlQTBuUjJaRzNiSzV6Vk5PbzFlVEFkZ2wrRy9ncFRnaGRTQ2gK",
        Some(SettingsDir::LocalData("com.iantruong.truongstream")),
        &[],
    ),
    desktop(
        "truongpaper",
        "TruongPaper",
        "Wallpapers from your photos and Wallpaper Engine.",
        "com.iantruong.truongpaper",
        "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEU4NTMyRDQ1NTdDOTYxMTcKUldRWFljbFhSUzFUNkZ5Wm43anhwUmdYWUgvYTdsR3ZWUWU4Y3c4aDNpUmx0TFBjUkZuTHFJZ1QK",
        Some(SettingsDir::LocalData("com.iantruong.truongpaper")),
        &[],
    ),
    desktop(
        "truongflix",
        "TruongFlix",
        "Media server and player for your movies, shows and music.",
        "com.iantruong.truongflix",
        "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEI3OEU3OUFFQzM4NzQ3N0MKUldSOFI0ZkRybm1PdHloTEcwMFAzMTZJVGJuN3phMk10TG5HS085WFRJQ3pxN3hPcjFJMHN3VHMK",
        Some(SettingsDir::LocalData("TruongFlix")),
        &[],
    ),
    desktop(
        "truongcode",
        "TruongCode",
        "AI coding workbench for the desktop and the terminal.",
        "com.iantruong.truongcode",
        "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDFFMEM5Mzk1Rjc1RUJCOEYKUldTUHUxNzNsWk1NSHUxUUhoT2VYSFF4WkRUSDhGbGtjd1V5V3pxV1pZN3pYdXhnSTh3TSthNWwK",
        None,
        // Sessions and sign-ins are in the `opencode-rs` folders, which its terminal app shares,
        // so they stay.
        &[],
    ),
    desktop(
        "truongchat",
        "TruongChat",
        "Private voice, text and screen sharing for small groups.",
        "com.iantruong.truongchat",
        "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDAyMTYwNDc1QUY0QzIxQUQKUldTdElVeXZkUVFXQXY1eFJTZ0x2TzRvQ2lRTzJxQklKMzMxT21ad3FtQm9DQTVXbmI5bjZEUDEK",
        Some(SettingsDir::LocalData("TruongChat")),
        &[],
    ),
    CatalogApp {
        id: "truongcleaner",
        name: "TruongCleaner",
        repo: "TruongCleaner",
        blurb: "Disk cleanup for your Mac.",
        kind: Kind::MacNative(MacNative {
            bundle: "TruongCleaner.app",
            identifier: "com.iant4093.TruongCleaner",
            asset: MacAsset::Zip("TruongCleaner.zip"),
            tags: TagStyle::Semver,
            sums_keys: &["pXOVZv2innD/hYJWcZzApiY/QbiqiHYfsRI5f4JGf5k="],
            auto_update_default: Some("installUpdatesAutomatically"),
            extra_data: &[ExtraData::all(SettingsDir::RoamingData("TruongCleaner"))],
        }),
    },
    CatalogApp {
        id: "truongroom",
        name: "TruongRoom",
        repo: "TruongRoom",
        blurb: "Organize and develop RAW photos on your Mac.",
        kind: Kind::MacNative(MacNative {
            bundle: "TruongRoom.app",
            identifier: "app.truongroom.TruongRoom",
            asset: MacAsset::Dmg("TruongRoom-macOS.dmg"),
            tags: TagStyle::Semver,
            sums_keys: &[],
            auto_update_default: None,
            extra_data: &[],
        }),
    },
    CatalogApp {
        id: "truongradar",
        name: "TruongRadar",
        repo: "TruongRadar",
        blurb: "Shows game sounds on screen for Deaf and hard-of-hearing players.",
        kind: Kind::WindowsNative(WindowsNative {
            uninstall_key: "IanTruong.TruongRadar_is1",
            asset: "TruongRadar-Windows-Setup.exe",
            extra_data: &[ExtraData::all(SettingsDir::LocalData("TruongRadar"))],
        }),
    },
    CatalogApp {
        id: "truongcam",
        name: "TruongCam",
        repo: "TruongCam",
        blurb: "RAW camera for iPhone.",
        kind: Kind::Ios(Ios {
            asset: "TruongCam.ipa",
        }),
    },
    CatalogApp {
        id: "truongnoiser",
        name: "TruongNoiser",
        repo: "TruongNoiser",
        blurb: "On-device photo noise reduction for iPhone.",
        kind: Kind::Ios(Ios {
            asset: "TruongNoiser.ipa",
        }),
    },
    CatalogApp {
        id: "truongscaler",
        name: "TruongScaler",
        repo: "TruongScaler",
        blurb: "On-device 2x photo upscaling for iPhone.",
        kind: Kind::Ios(Ios {
            asset: "TruongScaler.ipa",
        }),
    },
    CatalogApp {
        id: "photography",
        name: "Ian Truong Photography",
        repo: "photographywebsite",
        blurb: "Photography portfolio and client galleries.",
        kind: Kind::Web(Web {
            url: "https://iantruongphotography.com",
        }),
    },
];

pub fn find(id: &str) -> Option<&'static CatalogApp> {
    APPS.iter().find(|app| app.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn ids_names_and_identifiers_are_unique() {
        let ids: HashSet<_> = APPS.iter().map(|a| a.id).collect();
        assert_eq!(ids.len(), APPS.len());
        let names: HashSet<_> = APPS.iter().map(|a| a.name).collect();
        assert_eq!(names.len(), APPS.len());
    }

    #[test]
    fn every_desktop_key_decodes() {
        for app in APPS {
            if let Kind::Desktop(d) = app.kind {
                crate::verify::MinisignKey::from_tauri_base64(d.pubkey)
                    .unwrap_or_else(|e| panic!("{}: {e}", app.name));
            }
            if let Kind::MacNative(m) = app.kind {
                for key in m.sums_keys {
                    crate::verify::Ed25519Key::from_base64(key)
                        .unwrap_or_else(|e| panic!("{}: {e}", app.name));
                }
            }
        }
    }

    #[test]
    fn urls_point_at_the_owner() {
        let app = find("truongphoto").unwrap();
        assert_eq!(
            app.feed_url().unwrap(),
            "https://github.com/iant4093/TruongPhoto/releases/latest/download/latest.json"
        );
        assert_eq!(
            app.asset_url("v1.0.2", "x.zip"),
            "https://github.com/iant4093/TruongPhoto/releases/download/v1.0.2/x.zip"
        );
        assert!(find("truongcam").unwrap().feed_url().is_none());
        let radar = find("truongradar").unwrap();
        assert!(radar.feed_url().is_none());
        assert_eq!(radar.platforms(), Platforms::WindowsOnly);
    }
}
