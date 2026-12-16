//! The silent warning before an automatic move.
//! macOS and Windows: a small window at the top right that floats above full-screen apps and never takes the
//! keyboard focus. Linux (Wayland allows no such window): a critical desktop notification with two actions.

#[cfg(not(target_os = "linux"))]
pub use window::{create, hide, show, update};
#[cfg(target_os = "linux")]
pub use notification::{create, hide, show, update};

#[cfg(not(target_os = "linux"))]
mod window {
    use serde::Serialize;
    use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, Size, WebviewUrl};

    #[derive(Serialize, Clone)]
    struct Payload<'a> {
        text: &'a str,
        can_postpone: bool,
        /// Only set when the warning appears, so screen readers announce it once and not every second.
        announce: Option<&'a str>,
    }

    const LABEL: &str = "warning";
    const WIDTH: f64 = 380.0;
    const HEIGHT: f64 = 96.0;

    #[cfg(target_os = "macos")]
    tauri_nspanel::tauri_panel! {
        panel!(WarningPanel {
            config: {
                can_become_key_window: false,
                is_floating_panel: true
            }
        })
    }

    pub fn create(app: &AppHandle) -> tauri::Result<()> {
        #[cfg(target_os = "macos")]
        {
            use tauri_nspanel::{CollectionBehavior, PanelBuilder, PanelLevel, StyleMask};
            PanelBuilder::<_, WarningPanel>::new(app, LABEL)
                .url(WebviewUrl::App("warning.html".into()))
                .size(Size::Logical(LogicalSize::new(WIDTH, HEIGHT)))
                .level(PanelLevel::Status)
                // AppKit crashes when a webview window loses its title bar, so keep it and make it invisible.
                .style_mask(StyleMask::empty().titled().full_size_content_view().nonactivating_panel())
                .collection_behavior(CollectionBehavior::new().can_join_all_spaces().full_screen_auxiliary().stationary())
                .hides_on_deactivate(false)
                .no_activate(true)
                .has_shadow(true)
                .build()?
                // The panel builder creates the window visible and centered.
                .hide();
            hide_title_bar(app);
        }
        #[cfg(target_os = "windows")]
        {
            let window = tauri::WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("warning.html".into()))
                .title("DeskShift")
                .inner_size(WIDTH, HEIGHT)
                .decorations(false)
                .resizable(false)
                .always_on_top(true)
                .skip_taskbar(true)
                .focused(false)
                .visible(false)
                .build()?;
            no_activate(&window);
        }
        Ok(())
    }

    pub fn show(app: &AppHandle, text: &str, can_postpone: bool) {
        let _ = app.emit_to(LABEL, "warning", Payload { text, can_postpone, announce: Some(text) });
        let Some(window) = app.get_webview_window(LABEL) else { return };
        if let Ok(Some(monitor)) = window.primary_monitor() {
            let area = monitor.work_area();
            let margin = (16.0 * monitor.scale_factor()) as i32;
            let width = (WIDTH * monitor.scale_factor()) as i32;
            let _ = window.set_position(PhysicalPosition::new(
                area.position.x + area.size.width as i32 - width - margin,
                area.position.y + margin,
            ));
        }
        #[cfg(target_os = "macos")]
        {
            use tauri_nspanel::ManagerExt;
            if let Ok(panel) = app.get_webview_panel(LABEL) {
                panel.order_front_regardless();
            }
        }
        #[cfg(target_os = "windows")]
        show_without_focus(&window);
    }

    pub fn update(app: &AppHandle, text: &str, can_postpone: bool) {
        let _ = app.emit_to(LABEL, "warning", Payload { text, can_postpone, announce: None });
    }

    pub fn hide(app: &AppHandle) {
        if let Some(window) = app.get_webview_window(LABEL) {
            let _ = window.hide();
        }
    }

    #[cfg(target_os = "macos")]
    fn hide_title_bar(app: &AppHandle) {
        use tauri_nspanel::objc2_app_kit::{NSWindowButton, NSWindowTitleVisibility};
        use tauri_nspanel::ManagerExt;
        let Ok(panel) = app.get_webview_panel(LABEL) else { return };
        let window = panel.as_panel();
        window.setTitlebarAppearsTransparent(true);
        window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
        for button in [NSWindowButton::CloseButton, NSWindowButton::MiniaturizeButton, NSWindowButton::ZoomButton] {
            if let Some(button) = window.standardWindowButton(button) {
                button.setHidden(true);
            }
        }
    }

    #[cfg(target_os = "windows")]
    fn hwnd(window: &tauri::WebviewWindow) -> Option<windows_sys::Win32::Foundation::HWND> {
        window.hwnd().ok().map(|h| h.0 as _)
    }

    /// Clicks must not take the focus from the app the user is presenting or typing in.
    #[cfg(target_os = "windows")]
    fn no_activate(window: &tauri::WebviewWindow) {
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        let Some(hwnd) = hwnd(window) else { return };
        // SAFETY: a valid window handle of this process.
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | (WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW) as isize);
        }
    }

    #[cfg(target_os = "windows")]
    fn show_without_focus(window: &tauri::WebviewWindow) {
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        let Some(hwnd) = hwnd(window) else { return };
        // SAFETY: a valid window handle of this process.
        unsafe {
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }
}

#[cfg(target_os = "linux")]
mod notification {
    use crate::{controller, AppState};
    use futures::StreamExt;
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Mutex;
    use tauri::{AppHandle, Manager};
    use zbus::Variant;

    const SERVICE: &str = "org.freedesktop.Notifications";
    const PATH: &str = "/org/freedesktop/Notifications";

    /// The shown notification's id and when its text last changed.
    static SHOWN: Mutex<Option<(u32, f64)>> = Mutex::new(None);
    /// Counts hides, so a Notify reply that arrives after a hide closes its notification instead of keeping it.
    static HIDES: AtomicU64 = AtomicU64::new(0);

    /// One connection for everything: the desktop sends button clicks only to the connection that showed the notification.
    async fn bus() -> Option<&'static zbus::Connection> {
        static BUS: tokio::sync::OnceCell<zbus::Connection> = tokio::sync::OnceCell::const_new();
        BUS.get_or_try_init(zbus::Connection::session).await.ok()
    }

    pub fn create(app: &AppHandle) -> tauri::Result<()> {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(e) = listen(app).await {
                eprintln!("DeskShift: notification actions unavailable: {e}");
            }
        });
        Ok(())
    }

    pub fn show(_app: &AppHandle, text: &str, can_postpone: bool) {
        send(text, can_postpone);
    }

    /// KDE redraws a replaced notification visibly, so the countdown changes at most every 10 s.
    pub fn update(_app: &AppHandle, text: &str, can_postpone: bool) {
        let due = SHOWN.lock().unwrap().is_some_and(|(_, at)| controller::now() - at >= 10.0);
        if due {
            send(text, can_postpone);
        }
    }

    pub fn hide(_app: &AppHandle) {
        HIDES.fetch_add(1, Ordering::SeqCst);
        let Some((id, _)) = SHOWN.lock().unwrap().take() else { return };
        tauri::async_runtime::spawn(close(id));
    }

    async fn close(id: u32) {
        if let Some(bus) = bus().await {
            let _ = bus.call_method(Some(SERVICE), PATH, Some(SERVICE), "CloseNotification", &(id,)).await;
        }
    }

    fn send(text: &str, can_postpone: bool) {
        let replaces = SHOWN.lock().unwrap().map_or(0, |(id, _)| id);
        let text = text.to_string();
        let hides = HIDES.load(Ordering::SeqCst);
        tauri::async_runtime::spawn(async move {
            let Some(bus) = bus().await else { return };
            let mut actions = vec!["move-now", crate::i18n::t("Move now")];
            if can_postpone {
                actions.extend(["move-later", crate::i18n::t("Move later")]);
            }
            // Critical urgency also shows during "Do not disturb".
            let hints = HashMap::from([("urgency", Variant::U8(2))]);
            let reply = bus
                .call_method(
                    Some(SERVICE),
                    PATH,
                    Some(SERVICE),
                    "Notify",
                    &("DeskShift", replaces, "", "DeskShift", text.as_str(), actions, hints, 0i32),
                )
                .await;
            let Some(id) = reply.ok().and_then(|r| r.body().deserialize::<u32>().ok()) else { return };
            if HIDES.load(Ordering::SeqCst) == hides {
                *SHOWN.lock().unwrap() = Some((id, controller::now()));
            } else {
                close(id).await;
            }
        });
    }

    async fn listen(app: AppHandle) -> zbus::Result<()> {
        let bus = bus().await.ok_or(zbus::Error::Unsupported)?;
        let rule = zbus::MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .interface(SERVICE)
            .member("ActionInvoked")
            .build()?;
        let mut signals = zbus::MessageStream::for_match_rule(rule, bus, None).await?;
        while let Some(Ok(message)) = signals.next().await {
            let Ok((id, action)) = message.body().deserialize::<(u32, String)>() else { continue };
            if SHOWN.lock().unwrap().map(|(shown, _)| shown) != Some(id) {
                continue;
            }
            let state = app.state::<AppState>();
            let mut auto = state.auto.lock().unwrap();
            match action.as_str() {
                "move-now" => auto.move_now(controller::now()),
                "move-later" => auto.postpone(controller::now()),
                _ => {}
            }
        }
        Ok(())
    }
}
