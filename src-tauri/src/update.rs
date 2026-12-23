//! Once a day: asks GitHub for the latest release and announces a newer version with a system notification and a
//! button in the panel. Nothing is installed.

use crate::{i18n, publish, AppState};
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::{ActionPerformed, NotificationExt};

/// The page with the newest packages; opened from the panel and the notification.
const RELEASES: &str = "https://github.com/fbnystn/DeskShift/releases/latest";
const API: &str = "https://api.github.com/repos/fbnystn/DeskShift/releases/latest";

/// Tells the update notification apart from the warning before a move.
const NOTIFICATION_ID: i32 = 1;

pub fn start(app: AppHandle) {
    let _ = app.notification().on_action(|action| {
        if is_update_notification(action) {
            open_releases();
        }
    });
    std::thread::spawn(move || loop {
        // Offline, e.g. no Wi-Fi yet right after login, or rate-limited: keep what is known and try again soon.
        let mut wait_hours = 1;
        if let Some(latest) = latest() {
            wait_hours = 24;
            let current = app.package_info().version.to_string();
            let newer = is_newer(&latest, &current).then_some(latest);
            let before = std::mem::replace(&mut *app.state::<AppState>().update.lock().unwrap(), newer.clone());
            publish(&app);
            // Once per version while the app runs, not every day.
            if let Some(version) = newer.filter(|v| before.as_ref() != Some(v)) {
                notify(&app, &version);
            }
        }
        std::thread::sleep(Duration::from_secs(wait_hours * 60 * 60));
    });
}

fn notify(app: &AppHandle, version: &str) {
    let body = i18n::t("Version {version} is available. Click to download it.").replace("{version}", version);
    if let Err(e) = app.notification().builder().id(NOTIFICATION_ID).title("DeskShift").body(body).show() {
        eprintln!("DeskShift: notification failed: {e}");
    }
}

pub fn is_update_notification(action: &ActionPerformed) -> bool {
    action.notification().is_some_and(|n| n.id() == NOTIFICATION_ID)
}

/// The version of the latest release, e.g. "2.2.0" for the tag "v2.2.0".
fn latest() -> Option<String> {
    // Without a limit, a connection that goes silent would end the daily check for good.
    let request = ureq::get(API).config().timeout_global(Some(Duration::from_secs(30))).build();
    let text = request.header("User-Agent", "DeskShift").call().ok()?.body_mut().read_to_string().ok()?;
    let release: serde_json::Value = serde_json::from_str(&text).ok()?;
    Some(release["tag_name"].as_str()?.trim_start_matches('v').to_string())
}

/// Whether `latest` is a higher version than `current`; anything that is not plain numbers counts as not newer.
fn is_newer(latest: &str, current: &str) -> bool {
    let parse = |v: &str| v.split('.').map(|p| p.parse::<u32>().ok()).collect::<Option<Vec<_>>>();
    matches!((parse(latest), parse(current)), (Some(l), Some(c)) if l > c)
}

/// Opens the release page in the default browser. The address is fixed, never taken from the response.
pub fn open_releases() {
    #[cfg(target_os = "macos")]
    let opener = "open";
    #[cfg(target_os = "windows")]
    let opener = "explorer";
    #[cfg(target_os = "linux")]
    let opener = "xdg-open";
    let _ = std::process::Command::new(opener).arg(RELEASES).spawn();
}

#[cfg(test)]
mod tests {
    use super::{is_newer, latest};

    #[test]
    #[ignore = "needs the network"]
    fn asks_github() {
        assert!(latest().is_some_and(|v| is_newer(&v, "0.0.1")));
    }

    #[test]
    fn compares_numbers_not_text() {
        assert!(is_newer("2.10.0", "2.9.1"));
        assert!(is_newer("3.0.0", "2.1.1"));
        assert!(!is_newer("2.1.1", "2.1.1"));
        assert!(!is_newer("2.1.0", "2.1.1"));
    }

    #[test]
    fn odd_tags_are_not_newer() {
        assert!(!is_newer("3.0.0-beta", "2.1.1"));
        assert!(!is_newer("", "2.1.1"));
    }
}
