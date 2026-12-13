//! Other systems (development and tests only): nothing can be installed.
use super::Installed;
use launcher_core::catalog::CatalogApp;
use std::path::{Path, PathBuf};

const UNSUPPORTED: &str = "Installing apps needs macOS or Windows";

pub fn find_installed(_app: &CatalogApp) -> Option<Installed> {
    None
}

pub fn install(
    _app: &CatalogApp,
    _file: &Path,
    _existing: Option<&Installed>,
) -> Result<Installed, String> {
    Err(UNSUPPORTED.into())
}

pub fn uninstall(
    _app: &CatalogApp,
    _installed: &Installed,
    _delete_data: bool,
) -> Result<(), String> {
    Err(UNSUPPORTED.into())
}

pub fn data_paths(_app: &CatalogApp) -> Vec<PathBuf> {
    Vec::new()
}

pub fn trash_item(_path: &Path) -> Result<(), String> {
    Err(UNSUPPORTED.into())
}

pub fn launch(_installed: &Installed) -> Result<(), String> {
    Err(UNSUPPORTED.into())
}

pub fn request_quit(
    _app: &CatalogApp,
    _installed: &Installed,
    _pids: &[u32],
) -> Result<(), String> {
    Err(UNSUPPORTED.into())
}

pub fn write_user_default(_domain: &str, _key: &str, _enabled: bool) -> Result<(), String> {
    Ok(())
}

pub fn owns_process(installed: &Installed, exe: &Path) -> bool {
    exe.starts_with(&installed.location)
}

pub fn open_url(_url: &str) -> Result<(), String> {
    Err(UNSUPPORTED.into())
}
