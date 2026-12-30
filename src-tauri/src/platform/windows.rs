//! Windows: the apps' own installers (NSIS, or Inno Setup for the native Windows apps), run
//! silently. They install for the current user (no admin prompt) and record themselves under the
//! Uninstall key, which is how they are found.
use super::Installed;
use launcher_core::catalog::{CatalogApp, Kind};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY};
use winreg::RegKey;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const DETACHED_PROCESS: u32 = 0x0000_0008;
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

/// Silent switches for Inno Setup's installer and uninstaller.
const INNO_SILENT: [&str; 3] = ["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"];

/// The name of the app's record under the Uninstall key.
fn record_name(app: &CatalogApp) -> Option<&'static str> {
    match app.kind {
        Kind::Desktop(d) => Some(d.product),
        Kind::WindowsNative(n) => Some(n.uninstall_key),
        _ => None,
    }
}

fn is_inno(app: &CatalogApp) -> bool {
    matches!(app.kind, Kind::WindowsNative(_))
}

fn uninstall_key(record: &str) -> Option<RegKey> {
    let path = format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{record}");
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(&path, KEY_READ)
        .or_else(|_| RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(&path, KEY_READ))
        .or_else(|_| {
            RegKey::predef(HKEY_LOCAL_MACHINE)
                .open_subkey_with_flags(&path, KEY_READ | KEY_WOW64_32KEY)
        })
        .ok()
}

fn unquote(value: &str) -> &str {
    let v = value.trim();
    v.strip_prefix('"')
        .and_then(|v| v.split('"').next())
        .unwrap_or(v)
}

pub fn find_installed(app: &CatalogApp) -> Option<Installed> {
    let key = uninstall_key(record_name(app)?)?;
    let version: String = key.get_value("DisplayVersion").ok()?;
    let location: String = key.get_value("InstallLocation").ok()?;
    let location = PathBuf::from(unquote(&location));
    let exe = key
        .get_value::<String, _>("MainBinaryName")
        .ok()
        .map(|name| location.join(name))
        .or_else(|| {
            key.get_value::<String, _>("DisplayIcon")
                .ok()
                .map(|icon| PathBuf::from(unquote(&icon)))
        })?;
    if !exe.is_file() {
        return None;
    }
    Some(Installed {
        version: version.trim().trim_start_matches('v').to_string(),
        location,
        launch: exe,
    })
}

/// Runs the app's own installer silently. For an update it keeps the existing shortcuts.
pub fn install(
    app: &CatalogApp,
    file: &Path,
    existing: Option<&Installed>,
) -> Result<Installed, String> {
    if record_name(app).is_none() {
        return Err("This app can't be installed on Windows".into());
    }
    let mut cmd = Command::new(file);
    if is_inno(app) {
        cmd.args(INNO_SILENT).args(["/SP-", "/NOCLOSEAPPLICATIONS"]);
    } else {
        cmd.arg("/S");
        if existing.is_some() {
            cmd.arg("/UPDATE");
        }
    }
    let mut child = cmd
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Could not start the installer: {e}"))?;
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if started.elapsed() > Duration::from_secs(10 * 60) {
            let _ = child.kill();
            return Err("The installer did not finish".into());
        }
        std::thread::sleep(Duration::from_millis(250));
    };
    // Inno Setup's code when it can't start, most often because a copy that the launcher didn't
    // install (the extracted ZIP) is running.
    if is_inno(app) && status.code() == Some(1) {
        return Err(format!(
            "The installer couldn't start. If {} is open, quit it from its tray icon and try again.",
            app.name
        ));
    }
    if !status.success() {
        return Err(format!(
            "The installer stopped with code {}",
            status.code().unwrap_or(-1)
        ));
    }
    find_installed(app)
        .ok_or_else(|| "The installer finished, but the app wasn't found".to_string())
}

/// Runs the app's own uninstaller silently and waits for it to finish. With `delete_data` it
/// is the same as ticking "Delete app data" in the uninstaller (`/DELETEAPPDATA`), then what is
/// left of the app's data goes to the Recycle Bin (older uninstallers ignore the switch).
pub fn uninstall(app: &CatalogApp, installed: &Installed, delete_data: bool) -> Result<(), String> {
    let record = record_name(app).ok_or("This app can't be removed here")?;
    let key = uninstall_key(record).ok_or("The app's uninstaller wasn't found")?;
    let command: String = key
        .get_value("UninstallString")
        .map_err(|_| "The app's uninstaller wasn't found".to_string())?;
    drop(key);
    let uninstaller = PathBuf::from(unquote(&command));
    if !uninstaller.starts_with(&installed.location) || !uninstaller.is_file() {
        return Err("The app's uninstaller wasn't found".into());
    }
    let mut command = Command::new(&uninstaller);
    if is_inno(app) {
        command.args(INNO_SILENT);
    } else {
        command.arg("/S");
        if delete_data {
            command.arg("/DELETEAPPDATA");
        }
    }
    let status = command
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| format!("Could not start the uninstaller: {e}"))?;
    if !status.success() {
        return Err("The uninstaller did not finish".into());
    }
    // The uninstaller copies itself to a temporary folder and carries on from there, so wait
    // for its record to disappear.
    let started = Instant::now();
    while uninstall_key(record).is_some() {
        if started.elapsed() > Duration::from_secs(120) {
            return Err(
                "The uninstaller is taking too long. Check Installed apps in Settings.".into(),
            );
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    if delete_data {
        for path in data_paths(app) {
            super::trash_identifier_data(app, &path)?;
        }
        for (path, keep) in super::extra_data_paths(app) {
            super::trash_keeping(&path, keep)?;
        }
    }
    Ok(())
}

pub fn data_paths(app: &CatalogApp) -> Vec<PathBuf> {
    let Kind::Desktop(d) = app.kind else {
        return Vec::new();
    };
    [dirs::data_dir(), dirs::data_local_dir()]
        .into_iter()
        .flatten()
        .map(|root| root.join(d.identifier))
        .collect()
}

pub fn trash_item(path: &Path) -> Result<(), String> {
    trash::delete(path)
        .map_err(|e| format!("Could not move {} to the Recycle Bin: {e}", path.display()))
}

pub fn launch(installed: &Installed) -> Result<(), String> {
    Command::new(&installed.launch)
        .current_dir(&installed.location)
        .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not open the app: {e}"))
}

/// The apps close to the tray when their window is closed, so they are ended outright. The
/// window asks the user first.
pub fn request_quit(_app: &CatalogApp, _installed: &Installed, pids: &[u32]) -> Result<(), String> {
    for pid in pids {
        let _ = Command::new("taskkill")
            .args(["/F", "/T", "/PID", &pid.to_string()])
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    Ok(())
}

pub fn write_user_default(_domain: &str, _key: &str, _enabled: bool) -> Result<(), String> {
    Ok(())
}

/// Is the running process `exe` part of `installed`? Windows paths ignore case.
pub fn owns_process(installed: &Installed, exe: &Path) -> bool {
    let dir = installed.location.to_string_lossy().to_lowercase();
    let dir = dir.trim_end_matches('\\');
    let exe = exe.to_string_lossy().to_lowercase();
    exe.strip_prefix(dir)
        .is_some_and(|rest| rest.starts_with('\\'))
}

/// Opens a web address in the default browser.
pub fn open_url(url: &str) -> Result<(), String> {
    if !url.starts_with("https://") || url.contains(['"', ' ', '^', '&', '|', '<', '>']) {
        return Err("Only web addresses can be opened".into());
    }
    Command::new("rundll32.exe")
        .args(["url.dll,FileProtocolHandler", url])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not open your browser: {e}"))
}
