<div align="center">

<img src="public/app-icon.png" width="96" alt="TruongLauncher app icon">

# TruongLauncher

One place to install, open and update every Truong app.

[![Download for macOS](https://img.shields.io/badge/Download_for_macOS-0A84FF?style=for-the-badge&logo=apple&logoColor=white)](https://github.com/iant4093/TruongLauncher/releases/latest/download/TruongLauncher-macOS.dmg)
[![Download for Windows](https://img.shields.io/badge/Download_for_Windows-0A84FF?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/iant4093/TruongLauncher/releases/latest/download/TruongLauncher-Windows-Setup.exe)

[![CI](https://github.com/iant4093/TruongLauncher/actions/workflows/ci.yml/badge.svg)](https://github.com/iant4093/TruongLauncher/actions/workflows/ci.yml)
![Platforms](https://img.shields.io/badge/macOS_(Apple_Silicon)_%7C_Windows_x64-555555)

</div>

TruongLauncher lists TruongPhoto, TruongSync, TruongClips, TruongStream, TruongPaper, TruongFlix, TruongCode, TruongChat, TruongCleaner, TruongRoom and TruongRadar, the iPhone apps TruongCam, TruongNoiser and TruongScaler, and the Ian Truong Photography website, with your version and the newest one for each. Every download is checked before anything changes, and an app that is open is never replaced.

## Screenshots

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/1-apps.webp" alt="All apps with installed and newest versions"><p align="center"><sub><b>Apps</b></sub></p></td>
    <td width="50%"><img src="docs/screenshots/2-updates.webp" alt="Two selected apps ready to update"><p align="center"><sub><b>Updates</b></sub></p></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/3-installing.webp" alt="An app installing from its card"><p align="center"><sub><b>Installing</b></sub></p></td>
    <td width="50%"><img src="docs/screenshots/4-iphone-website.webp" alt="TruongRadar for Windows, iPhone downloads and the website"><p align="center"><sub><b>Windows, iPhone and Website</b></sub></p></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/5-uninstall.webp" alt="Uninstall question that keeps settings unless ticked"><p align="center"><sub><b>Uninstall</b></sub></p></td>
    <td width="50%"><img src="docs/screenshots/6-themes.webp" alt="The app list in the Ocean theme"><p align="center"><sub><b>Themes</b></sub></p></td>
  </tr>
</table>

## Features

- **One list:** installed and newest versions and whether each app is open, grouped into Mac and Windows, Mac only, Windows only, iPhone and Website.
- **Install and update:** Install, Open, Update, Quit and update, Update all (closed apps only), and several at once.
- **Uninstall:** removes the app and anything it runs at login; tick **Also delete data** to remove its settings and library too (your own photos, clips and exports are kept, and so are TruongCode's sessions and sign-ins, which its terminal app shares).
- **Verified downloads:** Tauri apps against their own updater keys, native apps against signed or published SHA-256 checksums.
- **Automatic updates:** closed apps update while you're away; open apps use their own updater. Checks every 6 hours from the menu bar or tray.
- **iPhone and web:** saves the newest `.ipa` where you choose and opens the website in your browser.

## Install

- **macOS** (Apple Silicon, macOS 14+): open the `.dmg` and drag TruongLauncher to Applications. The first time, open it from **System Settings › Privacy & Security › Open Anyway** (builds are ad-hoc signed, not notarized).
- **Windows** (x64, Windows 10 1809+ or 11): run the setup `.exe`. If SmartScreen appears, choose **More info › Run anyway**.

## Tech

| Area | Stack |
|---|---|
| App | Tauri 2 (Rust), React 19, TypeScript, Vite, Zustand |
| Data | One small JSON settings file and a size-limited error log, no database |
| Delivery | GitHub Actions, `.dmg` and NSIS installers, signed updater (`latest.json`), `SHA256SUMS` |

## Build and test

Needs Node 22.12+, Rust 1.90+ and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

```bash
npm install
npm run app:dev        # run with hot reload
npm test               # Vitest
cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
```

CI runs the same checks and builds both installers on every push. Releases are published by running **CI** on `main` with **publish** on; installed apps update from that release. Publishing needs the `TAURI_SIGNING_PRIVATE_KEY` secret and the `TAURI_UPDATER_PUBKEY` variable.

TruongLauncher is licensed under the [MIT License](LICENSE).
