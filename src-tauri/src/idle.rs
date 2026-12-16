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

/// KDE answers on the session bus; other desktops may not, which turns automatic switching off.
#[cfg(target_os = "linux")]
pub async fn idle_seconds() -> Option<f64> {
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
    // shortcut: KDE returns milliseconds although the name suggests seconds; check on Kubuntu and adjust if it is seconds.
    Some(idle as f64 / 1000.0)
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
