<div align="center">

<img src="public/app-icon.png" width="96" alt="TruongLauncher app icon">

# TruongLauncher

A native macOS and Windows home for all of my apps built in Rust and Tauri 2 — combining one-click installs, signed updates for every app, and iPhone builds and the website in one list inside a unified dark studio interface.

[Download for macOS](https://github.com/iant4093/TruongLauncher/releases/latest/download/TruongLauncher-macOS.dmg) · [Download for Windows](https://github.com/iant4093/TruongLauncher/releases/latest/download/TruongLauncher-Windows-Setup.exe) · [Releases](https://github.com/iant4093/TruongLauncher/releases) · [Build status](https://github.com/iant4093/TruongLauncher/actions) · [Report an issue](https://github.com/iant4093/TruongLauncher/issues)

[![Download for macOS](https://img.shields.io/badge/Download_for_macOS-0A84FF?style=for-the-badge&logo=apple&logoColor=white)](https://github.com/iant4093/TruongLauncher/releases/latest/download/TruongLauncher-macOS.dmg)
[![Download for Windows](https://img.shields.io/badge/Download_for_Windows-0A84FF?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/iant4093/TruongLauncher/releases/latest/download/TruongLauncher-Windows-Setup.exe)

![Tauri](https://img.shields.io/badge/Tauri-2-24C8DB?logo=tauri&logoColor=white)
![React](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black)
![Rust](https://img.shields.io/badge/Rust-1.90%2B-000000?logo=rust&logoColor=white)
![Platforms](https://img.shields.io/badge/platforms-macOS_(Apple_Silicon)_%7C_Windows_x64-555555)
[![CI](https://github.com/iant4093/TruongLauncher/actions/workflows/ci.yml/badge.svg)](https://github.com/iant4093/TruongLauncher/actions/workflows/ci.yml)

</div>

---

TruongLauncher lists every Truong app in one window: TruongPhoto, TruongSync, TruongClips, TruongStream, TruongPaper, TruongFlix, TruongCleaner and TruongRoom on the computer, the iPhone apps TruongCam, TruongNoiser and TruongScaler, and the Ian Truong Photography website. For each one it shows the version you have, the newest version on GitHub Releases and whether the app is open, with Install, Open, Update and Uninstall a click away. iPhone apps download as `.ipa` files to any folder you pick, and the website opens in your browser.

Every download is checked before anything on disk changes: Tauri apps against their own updater keys, native apps against their signed or published SHA-256 checksums. The launcher never replaces an app that is open. It updates closed apps itself, offers Quit and update for an open one, and with **Update apps automatically** on it switches on each app's own updater too, so open apps update themselves when they are quiet. Uninstall keeps an app's settings and library unless you ask for them to go.

## Features

**One list for every app**

- Your version, the newest version and whether each app is open, grouped into Mac and Windows, Mac only, iPhone and Website
- Install, Open, Update, Quit and update, and Uninstall (with an optional "also delete data")
- Update all updates every closed app and leaves open apps alone
- iPhone apps save the newest `.ipa` wherever you choose; the website opens in your default browser

**Safe, quiet updates**

- Downloads are verified before installing, and an app that is open is never replaced
- Update apps automatically: closed apps update after 10 minutes away from the computer; open apps use their own updater
- Checks when the window opens and every 6 hours, stays in the menu bar or system tray, and can open at login

## Install

Download the latest installers from [GitHub Releases](https://github.com/iant4093/TruongLauncher/releases/latest). Installed apps update themselves from there.

**macOS** (Apple Silicon, macOS 14.0 or later)

1. Download [TruongLauncher-macOS.dmg](https://github.com/iant4093/TruongLauncher/releases/latest/download/TruongLauncher-macOS.dmg) and drag TruongLauncher into Applications.
2. Open TruongLauncher. macOS will say it can't verify the developer, because release builds are ad-hoc signed rather than notarized. Click **Done**, then go to **System Settings › Privacy & Security**, scroll down to the message about TruongLauncher and click **Open Anyway**, then confirm with your password. You only need to do this once.

**Windows** (x64, Windows 10 1809 or later / Windows 11)

1. Download [TruongLauncher-Windows-Setup.exe](https://github.com/iant4093/TruongLauncher/releases/latest/download/TruongLauncher-Windows-Setup.exe) and run it.
2. If SmartScreen appears, choose **More info › Run anyway**. The installer is not code-signed.

Installed copies can check for updates from **Settings › Updates**, inspect release notes, and install signed updates in place.

## Tech stack

| Area | Technologies |
|---|---|
| App shell | Tauri 2 (Rust), WKWebView on macOS, WebView2 on Windows |
| Interface | React 19, TypeScript, Vite, Zustand, `lucide-react`, Codex neutral dark theme |
| Storage | One small JSON settings file; no database and no log files |
| Delivery | GitHub Actions, macOS `.dmg`, Windows NSIS installer, signed auto-updates (`latest.json`), SHA-256 checksums |

## Build locally

Requires **Node 22.12+**, **Rust 1.90 or newer** (CI pins clippy/rustfmt to 1.94.0) and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your platform.

```bash
npm install

# Desktop app with hot reload
npm run app:dev

# Release build: builds installers, signs updates, writes latest.json
npm run app:build
```

`app:build` signs updates with `~/.tauri/truonglauncher.key` or `$TAURI_SIGNING_PRIVATE_KEY`. Generate a key once with `npx tauri signer generate -w ~/.tauri/truonglauncher.key`. Without it, use `npx tauri build --config '{"bundle":{"createUpdaterArtifacts":false}}'` for an unsigned local build.

## Tests

```bash
# Frontend unit and component tests (Vitest)
npm test

# TypeScript check and production frontend build
npm run build

# Rust format, strict Clippy lints, and workspace unit/integration tests
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

## CI and releases

Pull requests and pushes to `main` run:

1. Vitest unit tests, a TypeScript check and a production frontend build.
2. macOS and Windows builds: `rustfmt` check, strict `clippy` lints across all workspace crates, Rust unit and integration tests, and Tauri installer packaging.

Pushes to `main` produce test installers in the Actions artifacts. After desktop acceptance testing, manually run **CI** on `main` with **publish** enabled to publish a GitHub Release `v<major>.<minor>.<run number>` containing `TruongLauncher-macOS.dmg`, `TruongLauncher-Windows-Setup.exe`, the macOS updater archive (`TruongLauncher-macOS.app.tar.gz`), `latest.json` (with the update signatures) and `SHA256SUMS`. The release notes are generated from the commit messages since the previous release, and the same list appears in the app's update prompt. Installed apps pick up the new version through `latest.json`. Pull requests and ordinary pushes never publish.

The updater signing key is stored as the `TAURI_SIGNING_PRIVATE_KEY` repository secret, and its public key as the `TAURI_UPDATER_PUBKEY` repository variable, which CI writes into the app at build time. Set both once:

```bash
npx tauri signer generate --ci -p "" -w ~/.tauri/truonglauncher.key
gh secret set TAURI_SIGNING_PRIVATE_KEY -R iant4093/TruongLauncher < ~/.tauri/truonglauncher.key
gh variable set TAURI_UPDATER_PUBKEY -R iant4093/TruongLauncher < ~/.tauri/truonglauncher.key.pub
```

Publishing refuses to run without them. Builds without it (such as fork pull requests) still produce installers, just without update signatures. GitHub Actions are pinned to commit SHAs, and Dependabot checks them weekly.

## Repository layout

```text
.
├── src/                    React desktop UI
├── crates/                 Rust workspace crates
├── src-tauri/              Tauri 2 desktop host (IPC commands, tray, updater, bundle config)
├── tests/                  Vitest unit and component tests
├── scripts/                Local release and helper scripts
├── public/                 App icon (app-icon.png)
├── .github/                CI/release workflow and Dependabot
├── index.html              Main desktop window entry
└── README.md
```

TruongLauncher is licensed under the [MIT License](LICENSE).
