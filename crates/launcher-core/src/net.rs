//! Talking to GitHub: the newest release of each app, and downloads that are checked as they
//! arrive. Plain HTTPS to github.com only, without the API, so there is no rate limit to hit.
use crate::catalog::{CatalogApp, Kind, TagStyle, OWNER};
use crate::{feed, sums, verify, version, Error, Result};
use futures_util::StreamExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::io::AsyncWriteExt;

/// Largest file the launcher will download (installers are well under this).
pub const MAX_DOWNLOAD: u64 = 4 * 1024 * 1024 * 1024;
/// Largest feed, checksum list or signature file.
const MAX_SMALL: usize = 512 * 1024;

/// The newest release of one app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatestRelease {
    /// For comparing: `0.1.150`, or the build number for `build-N` tags.
    pub version: String,
    /// What the user sees: `0.1.150` or `Build 56`.
    pub label: String,
    /// The release tag, when the app publishes by tag.
    pub tag: Option<String>,
    pub notes: Option<String>,
    /// The signed build for this computer, for Tauri apps.
    pub download: Option<feed::Download>,
}

pub struct Net {
    client: reqwest::Client,
    no_redirect: reqwest::Client,
}

impl Net {
    pub fn new(user_agent: &str) -> Result<Self> {
        let build = |redirects: reqwest::redirect::Policy| {
            reqwest::Client::builder()
                .user_agent(user_agent)
                .connect_timeout(Duration::from_secs(15))
                .read_timeout(Duration::from_secs(60))
                .redirect(redirects)
                .https_only(true)
                .build()
                .map_err(Error::from)
        };
        Ok(Self {
            client: build(reqwest::redirect::Policy::limited(5))?,
            no_redirect: build(reqwest::redirect::Policy::none())?,
        })
    }

    /// The newest release of `app`. `None` for a website, which has no releases.
    pub async fn latest(&self, app: &CatalogApp) -> Result<Option<LatestRelease>> {
        match app.kind {
            Kind::Web(_) => Ok(None),
            Kind::Desktop(_) => {
                let url = app.feed_url().unwrap_or_default();
                let bytes = self.small(&url).await?;
                let release =
                    feed::parse(&bytes, app.repo, feed::platform_key()).map_err(Error::msg)?;
                Ok(Some(LatestRelease {
                    label: release.version.clone(),
                    version: release.version,
                    tag: None,
                    notes: release.notes,
                    download: release.download,
                }))
            }
            Kind::MacNative(m) => {
                let style = m.tags;
                let tag = self.latest_tag(app, style).await?;
                Ok(Some(tagged(tag, style)?))
            }
            Kind::Ios(_) | Kind::WindowsNative(_) => {
                let style = TagStyle::Semver;
                let tag = self.latest_tag(app, style).await?;
                Ok(Some(tagged(tag, style)?))
            }
        }
    }

    /// The tag `releases/latest` points to. Some repos also publish asset-only releases (such
    /// as model files); when the newest one isn't an app build, the release list is read.
    async fn latest_tag(&self, app: &CatalogApp, style: TagStyle) -> Result<String> {
        let response = self
            .no_redirect
            .get(app.latest_release_url())
            .send()
            .await?;
        let location = response
            .headers()
            .get(reqwest::header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default();
        let tag = location
            .rsplit_once("/releases/tag/")
            .map(|(_, tag)| tag.to_string())
            .unwrap_or_default();
        if version::is_safe_tag(&tag) && tag_matches(&tag, style) {
            return Ok(tag);
        }
        if !response.status().is_redirection() && !response.status().is_success() {
            return Err(Error::Network(format!(
                "the server answered {}",
                response.status()
            )));
        }
        self.latest_tag_from_list(app, style).await
    }

    async fn latest_tag_from_list(&self, app: &CatalogApp, style: TagStyle) -> Result<String> {
        #[derive(serde::Deserialize)]
        struct Item {
            tag_name: String,
            #[serde(default)]
            draft: bool,
            #[serde(default)]
            prerelease: bool,
        }
        let url = format!(
            "https://api.github.com/repos/{OWNER}/{}/releases?per_page=30",
            app.repo
        );
        let bytes = self.small(&url).await?;
        let items: Vec<Item> = serde_json::from_slice(&bytes)
            .map_err(|_| Error::msg("GitHub's release list was unreadable"))?;
        items
            .into_iter()
            .filter(|i| !i.draft && !i.prerelease)
            .map(|i| i.tag_name)
            .filter(|t| version::is_safe_tag(t) && tag_matches(t, style))
            .max_by(|a, b| {
                version::compare(&tag_version(a, style), &tag_version(b, style))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .ok_or_else(|| Error::msg(format!("{} has no release yet", app.name)))
    }

    /// A small file (feed, checksum list, signature), read whole.
    pub async fn small(&self, url: &str) -> Result<Vec<u8>> {
        let response = self
            .client
            .get(url)
            .header(reqwest::header::ACCEPT, "application/json, text/plain, */*")
            .send()
            .await?
            .error_for_status()?;
        if response.content_length().unwrap_or(0) > MAX_SMALL as u64 {
            return Err(Error::msg("A release file was unexpectedly large"));
        }
        let mut body = Vec::new();
        let mut stream = response.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk?;
            if body.len() + chunk.len() > MAX_SMALL {
                return Err(Error::msg("A release file was unexpectedly large"));
            }
            body.extend_from_slice(&chunk);
        }
        Ok(body)
    }

    /// Streams `url` into `dest`, handing every chunk to `check` and reporting
    /// `(downloaded, total)` to `progress`. Stops when `cancel` is set. A partial file is removed.
    pub async fn download(
        &self,
        url: &str,
        dest: &Path,
        mut check: impl FnMut(&[u8]) + Send,
        mut progress: impl FnMut(u64, Option<u64>) + Send,
        cancel: &AtomicBool,
    ) -> Result<u64> {
        let result = async {
            let response = self.client.get(url).send().await?.error_for_status()?;
            let total = response.content_length();
            if total.is_some_and(|t| t > MAX_DOWNLOAD) {
                return Err(Error::msg("The download is too large"));
            }
            let file = tokio::fs::File::create(dest).await?;
            let mut out = tokio::io::BufWriter::with_capacity(1024 * 1024, file);
            let mut done = 0u64;
            let mut stream = response.bytes_stream();
            progress(0, total);
            while let Some(chunk) = stream.next().await {
                if cancel.load(Ordering::Relaxed) {
                    return Err(Error::Cancelled);
                }
                let chunk = chunk?;
                done += chunk.len() as u64;
                if done > MAX_DOWNLOAD {
                    return Err(Error::msg("The download is too large"));
                }
                check(&chunk);
                out.write_all(&chunk).await?;
                progress(done, total);
            }
            if total.is_some_and(|t| t != done) {
                return Err(Error::Network("the download was cut short".into()));
            }
            out.flush().await?;
            out.into_inner().sync_all().await?;
            Ok(done)
        }
        .await;
        if result.is_err() {
            let _ = tokio::fs::remove_file(dest).await;
        }
        result
    }

    /// Downloads the install file for `latest` into `dir` and checks it: the minisign signature
    /// for Tauri apps, the signed checksum list for TruongCleaner, and the checksum list for the
    /// rest. Returns the checked file; nothing that fails a check is kept.
    pub async fn fetch_verified(
        &self,
        app: &CatalogApp,
        latest: &LatestRelease,
        dir: &Path,
        progress: impl FnMut(u64, Option<u64>) + Send,
        cancel: &AtomicBool,
    ) -> Result<PathBuf> {
        match app.kind {
            Kind::Web(_) => Err(Error::msg("A website has nothing to download")),
            Kind::Desktop(desktop) => {
                let download = latest.download.as_ref().ok_or_else(|| {
                    Error::msg(format!("{} has no build for this computer", app.name))
                })?;
                let file_name = safe_file_name(&download.url)?;
                let key =
                    verify::MinisignKey::from_tauri_base64(desktop.pubkey).map_err(Error::msg)?;
                let signature = verify::MinisignSignature::from_tauri_base64(&download.signature)
                    .map_err(|_| Error::BadSignature)?;
                let mut checker = key.stream(&signature)?;
                let dest = dir.join(file_name);
                self.download(
                    &download.url,
                    &dest,
                    |c| checker.update(c),
                    progress,
                    cancel,
                )
                .await?;
                if checker.finalize().is_err() {
                    let _ = tokio::fs::remove_file(&dest).await;
                    return Err(Error::BadSignature);
                }
                Ok(dest)
            }
            Kind::MacNative(native) => {
                self.fetch_by_checksum(
                    app,
                    latest,
                    native.asset.file(),
                    native.sums_keys,
                    dir,
                    progress,
                    cancel,
                )
                .await
            }
            Kind::WindowsNative(native) => {
                self.fetch_by_checksum(app, latest, native.asset, &[], dir, progress, cancel)
                    .await
            }
            Kind::Ios(ios) => {
                self.fetch_by_checksum(app, latest, ios.asset, &[], dir, progress, cancel)
                    .await
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn fetch_by_checksum(
        &self,
        app: &CatalogApp,
        latest: &LatestRelease,
        file: &str,
        sums_keys: &[&str],
        dir: &Path,
        progress: impl FnMut(u64, Option<u64>) + Send,
        cancel: &AtomicBool,
    ) -> Result<PathBuf> {
        let tag = latest
            .tag
            .as_deref()
            .filter(|t| version::is_safe_tag(t))
            .ok_or_else(|| Error::msg("The release has no tag"))?;
        let sums_bytes = self.small(&app.asset_url(tag, "SHA256SUMS")).await?;
        if !sums_keys.is_empty() {
            let signature = self.small(&app.asset_url(tag, "SHA256SUMS.sig")).await?;
            let signature = String::from_utf8_lossy(&signature);
            if !verify::verify_sums(&sums_bytes, &signature, sums_keys) {
                return Err(Error::BadSignature);
            }
        }
        let sums_text = String::from_utf8_lossy(&sums_bytes);
        let expected = sums::find(&sums_text, file).ok_or_else(|| {
            Error::msg(format!("The release does not list a checksum for {file}"))
        })?;
        let dest = dir.join(file);
        let mut hash = verify::Sha256Stream::default();
        self.download(
            &app.asset_url(tag, file),
            &dest,
            |c| hash.update(c),
            progress,
            cancel,
        )
        .await?;
        if hash.finish_hex() != expected {
            let _ = tokio::fs::remove_file(&dest).await;
            return Err(Error::BadSignature);
        }
        Ok(dest)
    }
}

fn tag_matches(tag: &str, style: TagStyle) -> bool {
    match style {
        TagStyle::Build { .. } => version::build_number(tag).is_some(),
        TagStyle::Semver => tag.starts_with('v') && version::parts(tag).is_some(),
    }
}

fn tag_version(tag: &str, style: TagStyle) -> String {
    match style {
        TagStyle::Build { .. } => version::build_number(tag).unwrap_or(0).to_string(),
        TagStyle::Semver => tag.trim_start_matches('v').to_string(),
    }
}

fn tagged(tag: String, style: TagStyle) -> Result<LatestRelease> {
    let version = tag_version(&tag, style);
    let label = match style {
        TagStyle::Build { .. } => format!("Build {version}"),
        TagStyle::Semver => version.clone(),
    };
    Ok(LatestRelease {
        version,
        label,
        tag: Some(tag),
        notes: None,
        download: None,
    })
}

/// The last part of a release address, which names the file. Only plain names are accepted.
fn safe_file_name(url: &str) -> Result<&str> {
    let name = url.rsplit('/').next().unwrap_or_default();
    let ok = !name.is_empty()
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'));
    ok.then_some(name)
        .ok_or_else(|| Error::msg("The download has an unexpected file name"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_are_plain() {
        assert_eq!(
            safe_file_name("https://github.com/a/b/releases/download/v1/App-macOS.app.tar.gz")
                .unwrap(),
            "App-macOS.app.tar.gz"
        );
        assert!(safe_file_name("https://x/%2e%2e").is_err());
        assert!(safe_file_name("https://x/").is_err());
    }

    #[test]
    fn tags_map_to_versions() {
        let build = TagStyle::Build {
            bundle_version_offset: 1000,
        };
        assert!(tag_matches("build-59", build));
        assert!(!tag_matches("model-assets-v1", build));
        assert!(tag_matches("v0.1.5", TagStyle::Semver));
        let release = tagged("build-59".into(), build).unwrap();
        assert_eq!(
            (release.version.as_str(), release.label.as_str()),
            ("59", "Build 59")
        );
        let room = tagged("v0.1.5".into(), TagStyle::Semver).unwrap();
        assert_eq!(room.label, "0.1.5");
    }
}
