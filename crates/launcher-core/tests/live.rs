//! Checks against the real GitHub releases. Run with `cargo test -p launcher-core -- --ignored`.
use launcher_core::catalog::{find, APPS};
use launcher_core::net::{LatestRelease, Net};
use launcher_core::{feed, Error};
use std::sync::atomic::AtomicBool;

fn net() -> Net {
    Net::new("TruongLauncher-tests").unwrap()
}

#[tokio::test]
#[ignore]
async fn every_app_has_a_readable_latest_release() {
    let net = net();
    for app in APPS {
        let latest = net
            .latest(app)
            .await
            .unwrap_or_else(|e| panic!("{}: {e}", app.name));
        println!("{}: {:?}", app.name, latest.as_ref().map(|l| &l.label));
    }
}

#[tokio::test]
#[ignore]
async fn downloads_pass_their_checks() {
    let net = net();
    let dir = tempfile::tempdir().unwrap();
    let cancel = AtomicBool::new(false);
    for id in ["truongcleaner", "truongroom", "truongradar", "truongcam"] {
        let app = find(id).unwrap();
        let latest = net.latest(app).await.unwrap().unwrap();
        let path = net
            .fetch_verified(app, &latest, dir.path(), |_, _| {}, &cancel)
            .await
            .unwrap_or_else(|e| panic!("{id}: {e}"));
        println!("{id}: {} bytes", std::fs::metadata(path).unwrap().len());
    }

    // A Tauri app's Windows build, checked against its minisign key.
    let app = find("truongflix").unwrap();
    let url = app.feed_url().unwrap();
    let release = feed::parse(
        &net.small(&url).await.unwrap(),
        app.repo,
        Some("windows-x86_64"),
    )
    .unwrap();
    let mut latest = LatestRelease {
        version: release.version.clone(),
        label: release.version,
        tag: None,
        notes: None,
        download: release.download,
    };
    net.fetch_verified(app, &latest, dir.path(), |_, _| {}, &cancel)
        .await
        .unwrap();

    // The same file with another app's signature must fail.
    let photo = find("truongphoto").unwrap();
    let other = feed::parse(
        &net.small(&photo.feed_url().unwrap()).await.unwrap(),
        photo.repo,
        Some("windows-x86_64"),
    )
    .unwrap();
    latest.download.as_mut().unwrap().signature = other.download.unwrap().signature;
    let err = net
        .fetch_verified(app, &latest, dir.path(), |_, _| {}, &cancel)
        .await;
    assert!(matches!(err, Err(Error::BadSignature)), "{err:?}");
}
