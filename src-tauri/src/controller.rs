//! Once a second: lets go of the desk while nobody is here, runs the automatic switch and its warning.

use crate::desk::{Command, Status};
use crate::logic::{self, AutoSwitch};
use crate::{i18n, idle, publish, warning, AppState, View};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager};

pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(1));
        let mut idle_check = logic::IdleCheck::default();
        loop {
            tick.tick().await;
            let idle = idle_check.check(idle::idle_seconds().await);
            step(&app, now(), idle, idle_check.is_unavailable());
        }
    });
}

/// Wall-clock seconds: unlike the monotonic clock on macOS they keep running while the computer sleeps,
/// so the automatic switch sees the gap and starts over.
pub fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

/// The desk name and height the warning names, e.g. "Stand (112 cm)".
fn target_name(auto: &AutoSwitch, target: u16, base: u16) -> String {
    let name = if Some(target) == auto.standing { i18n::t("Stand") } else { i18n::t("Sit") };
    format!("{name} ({})", logic::centimeters(target, base))
}

fn step(app: &AppHandle, now: f64, idle: Option<f64>, idle_unavailable: bool) {
    let state = app.state::<AppState>();
    let desk = state.desk.borrow().clone();
    let settings = state.settings.lock().unwrap().clone();

    let keep = logic::keep_connection(idle, desk.moving);
    if !keep && desk.status != Status::Paused {
        state.send(Command::Pause);
    } else if keep && desk.status == Status::Paused {
        state.send(Command::Resume);
    }

    let mut auto = state.auto.lock().unwrap();
    let mut view = View::default();
    let height = desk.height.filter(|_| settings.auto && desk.status == Status::Connected);
    match height {
        Some(height) => {
            (auto.sitting, auto.standing) = settings.heights(desk.memory.as_deref());
            auto.sit_secs = settings.sit_minutes as f64 * 60.0;
            auto.stand_secs = settings.stand_minutes as f64 * 60.0;
            auto.warning_secs = settings.warning_seconds as f64;
            auto.postpone_secs = settings.postpone_minutes as f64 * 60.0;
            auto.postpone_unlimited = settings.postpone_unlimited;
            if let Some(target) = auto.update(now, height, idle) {
                state.send(Command::MoveTo { target, automatic: true });
            }
            if idle_unavailable {
                view.notice = Some("Automatic switching needs idle detection, which is not available here");
            }
        }
        // Released while nobody is here, or reconnecting: the timer goes on; a big height change restarts it later.
        None if settings.auto => auto.hold(now),
        None => *auto = AutoSwitch::default(),
    }
    view.countdown = auto.warning_ends().map(|ends| logic::seconds_left(ends, now));
    let warning_text = desk.height.and_then(|h| auto.target_for(h)).map(|target| {
        i18n::t("Desk moves to {target} in {seconds} s")
            .replace("{target}", &target_name(&auto, target, desk.base))
            .replace("{seconds}", &view.countdown.unwrap_or(0).to_string())
    });
    let can_postpone = auto.can_postpone();
    view.next_switch = desk.height.and_then(|h| auto.next_switch(h)).map(|(at, target)| {
        (if Some(target) == auto.standing { "Stand" } else { "Sit" }, at)
    });
    drop(auto);
    view.warning = warning_text.clone().filter(|_| view.countdown.is_some());
    view.can_postpone = can_postpone;

    let before = std::mem::replace(&mut *state.view.lock().unwrap(), view.clone());
    match (before.countdown, view.countdown, warning_text) {
        (None, Some(_), Some(text)) => warning::show(app, &text, can_postpone),
        (Some(b), Some(n), Some(text)) if logic::countdown_text_due(b, n) => warning::update(app, &text, can_postpone),
        (Some(_), None, _) => warning::hide(app),
        _ => {}
    }
    if before != view {
        publish(app);
    }
}
