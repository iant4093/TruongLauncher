//! macOS: apps are `.app` bundles in /Applications (or ~/Applications when /Applications is not
//! writable). Downloads come straight from GitHub without a quarantine flag, so macOS opens them
//! without the "could not be verified" prompt.
use super::Installed;
use launcher_core::catalog::{CatalogApp, Kind, MacAsset, TagStyle};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const LSREGISTER: &str = "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister";

fn bundle_name(app: &CatalogApp) -> Option<String> {
    match app.kind {
        Kind::Desktop(d) => Some(format!("{}.app", d.product)),
        Kind::MacNative(n) => Some(n.bundle.to_string()),
        Kind::WindowsNative(_) | Kind::Ios(_) | Kind::Web(_) => None,
    }
}

fn identifier(app: &CatalogApp) -> Option<&'static str> {
    match app.kind {
        Kind::Desktop(d) => Some(d.identifier),
        Kind::MacNative(n) => Some(n.identifier),
        Kind::WindowsNative(_) | Kind::Ios(_) | Kind::Web(_) => None,
    }
}

fn home() -> Option<PathBuf> {
    dirs::home_dir()
}

/// The bundle's version as the launcher compares it, when the bundle is this app.
fn read_bundle(app: &CatalogApp, bundle: &Path) -> Option<String> {
    let info: plist::Dictionary = plist::from_file(bundle.join("Contents/Info.plist")).ok()?;
    let get = |key: &str| info.get(key).and_then(plist::Value::as_string);
    if get("CFBundleIdentifier")? != identifier(app)? {
        return None;
    }
    match app.kind {
        Kind::MacNative(n) => match n.tags {
            TagStyle::Build {
                bundle_version_offset,
            } => {
                let build: u64 = get("CFBundleVersion")?.trim().parse().ok()?;
                Some(build.saturating_sub(bundle_version_offset).to_string())
            }
            TagStyle::Semver => get("CFBundleShortVersionString").map(str::to_string),
        },
        _ => get("CFBundleShortVersionString").map(str::to_string),
    }
}

/// Finds the app in /Applications, ~/Applications, or wherever macOS knows it to be.
pub fn find_installed(app: &CatalogApp) -> Option<Installed> {
    let name = bundle_name(app)?;
    let read = |bundle: PathBuf| {
        // Skip copies inside a mounted disk image or the Trash.
        if bundle.starts_with("/Volumes") || bundle.components().any(|c| c.as_os_str() == ".Trash")
        {
            return None;
        }
        let version = read_bundle(app, &bundle)?;
        Some(Installed {
            version,
            location: bundle.clone(),
            launch: bundle,
        })
    };
    let mut usual = vec![PathBuf::from("/Applications").join(&name)];
    if let Some(home) = home() {
        usual.push(home.join("Applications").join(&name));
    }
    // The usual places first: asking Launch Services is slower, so only when they are empty.
    usual.into_iter().find_map(read).or_else(|| {
        identifier(app)
            .and_then(launch_services_path)
            .and_then(read)
    })
}

fn launch_services_path(bundle_id: &str) -> Option<PathBuf> {
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::NSString;
    let workspace = NSWorkspace::sharedWorkspace();
    let url = workspace.URLForApplicationWithBundleIdentifier(&NSString::from_str(bundle_id))?;
    let path = url.path()?;
    Some(PathBuf::from(path.to_string()))
}

/// Where a new app goes: /Applications when this user can write there, otherwise ~/Applications.
fn default_folder() -> Result<PathBuf, String> {
    let system = PathBuf::from("/Applications");
    if folder_is_writable(&system) {
        return Ok(system);
    }
    let home = home().ok_or("Could not find your home folder")?;
    let user = home.join("Applications");
    std::fs::create_dir_all(&user)
        .map_err(|e| format!("Could not create {}: {e}", user.display()))?;
    Ok(user)
}

fn folder_is_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".truonglauncher-probe-{}", std::process::id()));
    let ok = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
        .is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

fn run(cmd: &mut Command, what: &str) -> Result<(), String> {
    let output = cmd
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("Could not {what}: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&output.stderr);
        let err = err.trim();
        Err(if err.is_empty() {
            format!("Could not {what}")
        } else {
            format!(
                "Could not {what}: {}",
                err.chars().take(300).collect::<String>()
            )
        })
    }
}

/// Removes a folder on drop, so a failed install leaves nothing behind.
struct Staging(PathBuf);

impl Drop for Staging {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Unpacks the checked download next to where the app goes and swaps it in. The old copy is
/// put back if the swap fails.
pub fn install(
    app: &CatalogApp,
    file: &Path,
    existing: Option<&Installed>,
) -> Result<Installed, String> {
    let name = bundle_name(app).ok_or("This app can't be installed on a Mac")?;
    let dest = match existing {
        Some(installed) => installed.location.clone(),
        None => default_folder()?.join(&name),
    };
    let folder = dest.parent().ok_or("The app's folder is missing")?;
    let staging =
        Staging(folder.join(format!(".TruongLauncher-{}-{}", app.id, std::process::id())));
    let _ = std::fs::remove_dir_all(&staging.0);
    std::fs::create_dir(&staging.0).map_err(|e| {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            format!("{} needs an admin password to change here. Move it to Applications in Finder first.", app.name)
        } else {
            format!("Could not prepare the install: {e}")
        }
    })?;
    let unpacked = staging.0.join("new");
    std::fs::create_dir(&unpacked).map_err(|e| e.to_string())?;

    let file_name = file
        .file_name()
        .and_then(|f| f.to_str())
        .unwrap_or_default();
    let dmg = matches!(app.kind, Kind::MacNative(n) if matches!(n.asset, MacAsset::Dmg(_)));
    if file_name.ends_with(".tar.gz") {
        run(
            Command::new("/usr/bin/tar")
                .arg("-xzf")
                .arg(file)
                .arg("-C")
                .arg(&unpacked),
            "unpack the download",
        )?;
    } else if file_name.ends_with(".zip") {
        run(
            Command::new("/usr/bin/ditto")
                .args(["-x", "-k"])
                .arg(file)
                .arg(&unpacked),
            "unpack the download",
        )?;
    } else if dmg {
        copy_from_disk_image(file, &name, &staging.0, &unpacked)?;
    } else {
        return Err("The download is not a file the launcher knows how to install".into());
    }

    let new_bundle = unpacked.join(&name);
    let version = read_bundle(app, &new_bundle)
        .ok_or_else(|| format!("The download does not contain {name}"))?;
    // Downloads made by the launcher carry no quarantine flag; clear any that came inside.
    let _ = Command::new("/usr/bin/xattr")
        .args(["-dr", "com.apple.quarantine"])
        .arg(&new_bundle)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();

    let old = staging.0.join("old.app");
    let had_old = std::fs::symlink_metadata(&dest).is_ok();
    if had_old {
        std::fs::rename(&dest, &old).map_err(|e| {
            if e.kind() == std::io::ErrorKind::PermissionDenied {
                format!(
                    "{} needs an admin password to replace. Update it from inside the app instead.",
                    app.name
                )
            } else {
                format!("Could not move the old copy aside: {e}")
            }
        })?;
    }
    if let Err(e) = std::fs::rename(&new_bundle, &dest) {
        if had_old {
            let _ = std::fs::rename(&old, &dest);
        }
        return Err(format!("Could not put the new copy in place: {e}"));
    }
    let _ = Command::new(LSREGISTER)
        .arg("-f")
        .arg(&dest)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    Ok(Installed {
        version,
        location: dest.clone(),
        launch: dest,
    })
}

fn copy_from_disk_image(dmg: &Path, name: &str, staging: &Path, out: &Path) -> Result<(), String> {
    let mount = staging.join("mnt");
    std::fs::create_dir(&mount).map_err(|e| e.to_string())?;
    run(
        Command::new("/usr/bin/hdiutil")
            .args([
                "attach",
                "-nobrowse",
                "-readonly",
                "-noautoopen",
                "-quiet",
                "-mountpoint",
            ])
            .arg(&mount)
            .arg(dmg),
        "open the disk image",
    )?;
    let copied = run(
        Command::new("/usr/bin/ditto")
            .arg(mount.join(name))
            .arg(out.join(name)),
        "copy the app out of the disk image",
    );
    let _ = Command::new("/usr/bin/hdiutil")
        .args(["detach", "-quiet", "-force"])
        .arg(&mount)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    copied
}

/// Login items made by the app (Tauri's autostart writes a LaunchAgent) that start it from
/// `bundle`.
fn launch_agents_for(bundle: &Path) -> Vec<PathBuf> {
    let Some(dir) = home().map(|h| h.join("Library/LaunchAgents")) else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "plist"))
        .filter(|p| {
            let Ok(dict) = plist::from_file::<_, plist::Dictionary>(p) else {
                return false;
            };
            let mut programs: Vec<&str> = Vec::new();
            if let Some(program) = dict.get("Program").and_then(plist::Value::as_string) {
                programs.push(program);
            }
            if let Some(args) = dict
                .get("ProgramArguments")
                .and_then(plist::Value::as_array)
            {
                programs.extend(args.iter().filter_map(plist::Value::as_string));
            }
            programs.iter().any(|p| Path::new(p).starts_with(bundle))
        })
        .collect()
}

fn user_id() -> Option<u32> {
    use std::os::unix::fs::MetadataExt;
    home()
        .and_then(|h| std::fs::metadata(h).ok())
        .map(|m| m.uid())
}

/// Moves the app to the Trash, with its login items and helpers, and with its data when asked.
pub fn uninstall(app: &CatalogApp, installed: &Installed, delete_data: bool) -> Result<(), String> {
    run_app_cleanup(&installed.location, delete_data);
    for agent in launch_agents_for(&installed.location) {
        if let Some(uid) = user_id() {
            let _ = Command::new("/bin/launchctl")
                .arg("bootout")
                .arg(format!("gui/{uid}"))
                .arg(&agent)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        let _ = std::fs::remove_file(&agent);
    }
    trash_item(&installed.location)?;
    // Caches and logs rebuild by themselves, so they go on every uninstall.
    if let (Some(id), Some(home)) = (identifier(app), home()) {
        for dir in ["Caches", "Logs"] {
            let path = home.join("Library").join(dir).join(id);
            if app.id == "truongflix" && dir == "Caches" && !delete_data {
                // Legacy builds kept custom playlist covers and offline copies here.
                super::trash_keeping(&path, &["music-art", "optimized"])?;
            } else {
                super::trash_if_present(&path)?;
            }
        }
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

/// Runs the app's own uninstall clean-up (`--uninstall-cleanup`, plus `--delete-data`), which
/// stops its helpers, removes what it registered and, when asked, data it keeps elsewhere
/// (sign-ins, a replay buffer on another drive). Only builds whose Info.plist has
/// `TruongUninstallCleanup` know the switch; older ones would open their window instead.
fn run_app_cleanup(bundle: &Path, delete_data: bool) {
    let Ok(info) = plist::from_file::<_, plist::Dictionary>(bundle.join("Contents/Info.plist"))
    else {
        return;
    };
    if info
        .get("TruongUninstallCleanup")
        .and_then(plist::Value::as_boolean)
        != Some(true)
    {
        return;
    }
    let Some(exe) = info
        .get("CFBundleExecutable")
        .and_then(plist::Value::as_string)
        .filter(|e| !e.is_empty() && !e.contains('/') && *e != "..")
    else {
        return;
    };
    let mut command = Command::new(bundle.join("Contents/MacOS").join(exe));
    command.arg("--uninstall-cleanup");
    if delete_data {
        command.arg("--delete-data");
    }
    let Ok(mut child) = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return;
    };
    let started = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(None) if started.elapsed() < std::time::Duration::from_secs(60) => {
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            Ok(None) | Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return;
            }
            Ok(Some(_)) => return,
        }
    }
}

/// The app's settings, caches and saved state, by its identifier.
pub fn data_paths(app: &CatalogApp) -> Vec<PathBuf> {
    let (Some(id), Some(home)) = (identifier(app), home()) else {
        return Vec::new();
    };
    let lib = home.join("Library");
    vec![
        lib.join("Application Support").join(id),
        lib.join("Caches").join(id),
        lib.join("WebKit").join(id),
        lib.join("HTTPStorages").join(id),
        lib.join("Saved Application State")
            .join(format!("{id}.savedState")),
        lib.join("Preferences").join(format!("{id}.plist")),
    ]
}

pub fn trash_item(path: &Path) -> Result<(), String> {
    use trash::macos::{DeleteMethod, TrashContextExtMacos};
    let mut ctx = trash::TrashContext::default();
    ctx.set_delete_method(DeleteMethod::NsFileManager);
    ctx.delete(path)
        .map_err(|e| format!("Could not move {} to the Trash: {e}", path.display()))
}

/// `open` returns at once; wait for it on a side thread so it doesn't linger as a zombie
/// process while the launcher keeps running.
fn reap(mut child: std::process::Child) {
    std::thread::spawn(move || {
        let _ = child.wait();
    });
}

pub fn launch(installed: &Installed) -> Result<(), String> {
    Command::new("/usr/bin/open")
        .arg(&installed.launch)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(reap)
        .map_err(|e| format!("Could not open the app: {e}"))
}

/// Asks the app to quit the way the Dock's Quit does, so it saves and closes properly.
pub fn request_quit(app: &CatalogApp, _installed: &Installed, pids: &[u32]) -> Result<(), String> {
    use objc2_app_kit::NSRunningApplication;
    use objc2_foundation::NSString;
    let mut asked = false;
    if let Some(id) = identifier(app) {
        let running =
            NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(id));
        for instance in running.iter() {
            asked |= instance.terminate();
        }
    }
    if !asked {
        // Helpers without a window: ask them to stop too.
        for pid in pids {
            let _ = Command::new("/bin/kill")
                .args(["-TERM", &pid.to_string()])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
    Ok(())
}

/// Sets a switch in a native app's own settings. `defaults` goes through the settings service,
/// so this is safe even while the app is open.
pub fn write_user_default(domain: &str, key: &str, enabled: bool) -> Result<(), String> {
    let value = if enabled { "YES" } else { "NO" };
    run(
        Command::new("/usr/bin/defaults").args(["write", domain, key, "-bool", value]),
        "change the app's update setting",
    )?;
    // Installing on its own needs the app's update check on too.
    if enabled && key == "installUpdatesAutomatically" {
        run(
            Command::new("/usr/bin/defaults").args([
                "write",
                domain,
                "checkForUpdatesAutomatically",
                "-bool",
                "YES",
            ]),
            "change the app's update setting",
        )?;
    }
    Ok(())
}

/// Is the running process `exe` part of `installed`?
pub fn owns_process(installed: &Installed, exe: &Path) -> bool {
    exe.starts_with(&installed.location)
}

/// Opens a web address in the default browser.
pub fn open_url(url: &str) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("Only web addresses can be opened".into());
    }
    Command::new("/usr/bin/open")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(reap)
        .map_err(|e| format!("Could not open your browser: {e}"))
}
