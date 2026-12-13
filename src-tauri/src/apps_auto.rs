//! The background schedule: checks every app's newest release a few minutes after launch and
//! then every 6 hours, and, when "Update apps automatically" is on, updates closed apps at a
//! quiet moment (nobody at the keyboard for 10 minutes, no full-screen game or presentation).
//! Open apps are left to update themselves. Timers only; nothing is polled while waiting.
use crate::apps::Launcher;
use crate::auto_update::{system, QUIET_FOR};
use std::sync::Arc;
use std::time::Duration;

const FIRST_CHECK: Duration = Duration::from_secs(3 * 60);
const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// How often a waiting update looks for a quiet moment.
const TICK: Duration = Duration::from_secs(15 * 60);
/// How often an app's waiting setting change looks for the app to be closed.
const PENDING_TICK: Duration = Duration::from_secs(5 * 60);

pub fn start(launcher: Arc<Launcher>) {
    if cfg!(debug_assertions) {
        return;
    }
    tauri::async_runtime::spawn(async move { run(launcher).await });
}

fn quiet() -> bool {
    !system::fullscreen_app_running() && system::idle_time().is_some_and(|idle| idle >= QUIET_FOR)
}

async fn run(launcher: Arc<Launcher>) {
    sleep_or_wake(&launcher, FIRST_CHECK).await;
    loop {
        if launcher
            .last_check_age()
            .is_none_or(|age| age >= CHECK_EVERY)
        {
            launcher.check_updates(true).await;
        } else {
            launcher.refresh_local();
        }
        if launcher.settings().apps_auto_update {
            for id in launcher.auto_update_candidates() {
                if !quiet() || !launcher.settings().apps_auto_update {
                    break;
                }
                match launcher.install(id).await {
                    Ok(_) => {}
                    // Opened in the meantime: it updates itself or waits for the next quiet moment.
                    Err(err) if err.contains("is open") || err.contains("was opened") => {}
                    Err(err) => {
                        tracing::warn!("automatic update of {id} failed: {err}");
                        launcher.record_auto_failure(id);
                    }
                }
            }
        }
        let mut wait = if launcher.settings().apps_auto_update
            && !launcher.auto_update_candidates().is_empty()
        {
            TICK
        } else {
            CHECK_EVERY.saturating_sub(launcher.last_check_age().unwrap_or_default())
        };
        if !launcher.settings().pending_app_settings.is_empty() {
            wait = wait.min(PENDING_TICK);
        }
        sleep_or_wake(&launcher, wait.max(Duration::from_secs(60))).await;
    }
}

async fn sleep_or_wake(launcher: &Launcher, duration: Duration) {
    tokio::select! {
        _ = tokio::time::sleep(duration) => {}
        _ = launcher.wake.notified() => {}
    }
}
