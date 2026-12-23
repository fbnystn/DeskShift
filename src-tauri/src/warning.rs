//! The silent warning before an automatic move, as a system notification.
//! macOS and Windows: a plain notification; clicking it opens the panel with "Move now" and "Move later".
//! Linux: a critical KDE notification with both actions as buttons.

#[cfg(not(target_os = "linux"))]
pub use desktop::{create, hide, show, update};
#[cfg(target_os = "linux")]
pub use notification::{create, hide, show, update};

#[cfg(not(target_os = "linux"))]
mod desktop {
    use tauri::AppHandle;
    use tauri_plugin_notification::NotificationExt;

    /// A click on the notification opens the panel, where "Move now" and "Move later" are.
    pub fn create(app: &AppHandle) -> tauri::Result<()> {
        let handle = app.clone();
        let _ = app.notification().on_action(move |action| {
            // The update notification has its own click handler.
            if !crate::update::is_update_notification(action) {
                crate::show_panel(&handle);
            }
        });
        Ok(())
    }

    pub fn show(app: &AppHandle, text: &str, _can_postpone: bool) {
        let body = format!("{text}\n{}", crate::i18n::t("Click to move now or later"));
        if let Err(e) = app.notification().builder().title("DeskShift").body(body).show() {
            eprintln!("DeskShift: notification failed: {e}");
        }
    }

    /// macOS and Windows cannot change or remove a shown notification; the panel shows the live countdown.
    pub fn update(_app: &AppHandle, _text: &str, _can_postpone: bool) {}

    pub fn hide(_app: &AppHandle) {}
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
