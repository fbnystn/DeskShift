//! Seconds since the last keyboard or mouse input, per operating system. `None` when the system cannot tell.

#[cfg(target_os = "macos")]
pub async fn idle_seconds() -> Option<f64> {
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGEventSourceSecondsSinceLastEventType(state: i32, event_type: u32) -> f64;
    }
    const COMBINED_SESSION_STATE: i32 = 0;
    const ANY_INPUT: u32 = !0;
    // SAFETY: a plain C function without pointers.
    Some(unsafe { CGEventSourceSecondsSinceLastEventType(COMBINED_SESSION_STATE, ANY_INPUT) })
}

#[cfg(target_os = "windows")]
pub async fn idle_seconds() -> Option<f64> {
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut info = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: `info` is a valid, correctly sized struct.
    if unsafe { GetLastInputInfo(&mut info) } == 0 {
        return None;
    }
    // Both counters wrap after 49 days, the difference stays right.
    Some(unsafe { GetTickCount() }.wrapping_sub(info.dwTime) as f64 / 1000.0)
}

/// Wayland desktops (KDE Plasma 6, GNOME, Sway, …) tell input idleness through the `ext-idle-notify` protocol on
/// a connection of our own, independent of GTK. KWin on Wayland answers `org.freedesktop.ScreenSaver.GetSessionIdleTime`
/// only with `NotSupported`, so the session bus is just the fallback for X11 sessions.
#[cfg(target_os = "linux")]
pub async fn idle_seconds() -> Option<f64> {
    if let Some(idle) = wayland::idle_seconds() {
        return Some(idle);
    }
    static BUS: tokio::sync::OnceCell<Option<zbus::Connection>> = tokio::sync::OnceCell::const_new();
    let bus = BUS.get_or_init(|| async { zbus::Connection::session().await.ok() }).await.as_ref()?;
    let reply = bus
        .call_method(
            Some("org.freedesktop.ScreenSaver"),
            "/org/freedesktop/ScreenSaver",
            Some("org.freedesktop.ScreenSaver"),
            "GetSessionIdleTime",
            &(),
        )
        .await
        .ok()?;
    let idle: u32 = reply.body().deserialize().ok()?;
    // KDE's implementation answers with KIdleTime's milliseconds despite the name; not measured, since the
    // Kubuntu test machine runs Wayland, where the call is unsupported.
    Some(idle as f64 / 1000.0)
}

#[cfg(target_os = "linux")]
mod wayland {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Mutex, OnceLock};
    use std::time::Instant;
    use wayland_client::globals::{registry_queue_init, GlobalListContents};
    use wayland_client::protocol::{wl_registry, wl_seat};
    use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
    use wayland_protocols::ext::idle_notify::v1::client::{ext_idle_notification_v1, ext_idle_notifier_v1};

    /// The compositor says "idled" after this much time without input, and "resumed" at the next input.
    const TIMEOUT_MS: u32 = 1000;

    /// When the compositor last said "idled"; `None` while the user is active.
    static IDLED_AT: Mutex<Option<Instant>> = Mutex::new(None);
    /// Set when the connection to the compositor breaks.
    static BROKEN: AtomicBool = AtomicBool::new(false);

    /// Seconds since the last input, at most a second too low; `None` without a Wayland compositor that supports it.
    pub fn idle_seconds() -> Option<f64> {
        static STARTED: OnceLock<bool> = OnceLock::new();
        if !*STARTED.get_or_init(|| start().is_some()) || BROKEN.load(Ordering::Relaxed) {
            return None;
        }
        let idled_at = *IDLED_AT.lock().unwrap();
        Some(idled_at.map_or(0.0, |t| t.elapsed().as_secs_f64() + TIMEOUT_MS as f64 / 1000.0))
    }

    fn start() -> Option<()> {
        let conn = Connection::connect_to_env().ok()?;
        let (globals, mut queue) = registry_queue_init::<Listener>(&conn).ok()?;
        let qh = queue.handle();
        let seat: wl_seat::WlSeat = globals.bind(&qh, 1..=1, ()).ok()?;
        let notifier: ext_idle_notifier_v1::ExtIdleNotifierV1 = globals.bind(&qh, 1..=2, ()).ok()?;
        // Version 2 ignores idle inhibitors such as a playing video: only keyboard and mouse count, as on macOS and Windows.
        let notification = if notifier.version() >= 2 {
            notifier.get_input_idle_notification(TIMEOUT_MS, &seat, &qh, ())
        } else {
            notifier.get_idle_notification(TIMEOUT_MS, &seat, &qh, ())
        };
        queue.roundtrip(&mut Listener).ok()?;
        std::thread::Builder::new()
            .name("idle".into())
            .spawn(move || {
                let _keep = (conn, seat, notifier, notification);
                while queue.blocking_dispatch(&mut Listener).is_ok() {}
                BROKEN.store(true, Ordering::Relaxed);
            })
            .ok()?;
        Some(())
    }

    struct Listener;

    impl Dispatch<ext_idle_notification_v1::ExtIdleNotificationV1, ()> for Listener {
        fn event(
            _: &mut Self,
            _: &ext_idle_notification_v1::ExtIdleNotificationV1,
            event: ext_idle_notification_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            let mut idled_at = IDLED_AT.lock().unwrap();
            match event {
                ext_idle_notification_v1::Event::Idled => *idled_at = Some(Instant::now()),
                ext_idle_notification_v1::Event::Resumed => *idled_at = None,
                _ => {}
            }
        }
    }

    impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Listener {
        fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
    }

    impl Dispatch<wl_seat::WlSeat, ()> for Listener {
        fn event(_: &mut Self, _: &wl_seat::WlSeat, _: wl_seat::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
    }

    impl Dispatch<ext_idle_notifier_v1::ExtIdleNotifierV1, ()> for Listener {
        fn event(
            _: &mut Self,
            _: &ext_idle_notifier_v1::ExtIdleNotifierV1,
            _: ext_idle_notifier_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }
}

#[cfg(test)]
mod tests {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    #[test]
    fn idle_is_known() {
        let idle = tauri::async_runtime::block_on(super::idle_seconds()).expect("idle time");
        assert!(idle >= 0.0 && idle < 365.0 * 86400.0, "{idle}");
    }
}
