// Hides the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod controller;
mod desk;
mod i18n;
mod idle;
mod logic;
mod settings;
mod warning;

use desk::{Command, DeskState, Status};
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_positioner::{Position, WindowExt};
use tokio::sync::{mpsc, watch};

pub struct AppState {
    commands: mpsc::UnboundedSender<Command>,
    desk: watch::Receiver<DeskState>,
    settings: Mutex<settings::Settings>,
    settings_path: PathBuf,
    /// What the automatic switch shows; written by the controller.
    view: Mutex<View>,
    auto: Mutex<logic::AutoSwitch>,
}

#[derive(Default, Clone, PartialEq)]
pub struct View {
    pub notice: Option<&'static str>,
    pub countdown: Option<u32>,
    /// The warning text while an automatic move is coming.
    pub warning: Option<String>,
    pub can_postpone: bool,
}

/// Everything the panel shows, already as text in the user's language.
#[derive(Serialize, Clone)]
struct UiState {
    height: Option<String>,
    status: String,
    ready: bool,
    /// Whether a desk is remembered, so it can be forgotten.
    paired: bool,
    sitting: Option<String>,
    standing: Option<String>,
    /// Exact heights for the input fields, in centimetres.
    sitting_cm: Option<f64>,
    standing_cm: Option<f64>,
    auto: bool,
    sit_minutes: u32,
    stand_minutes: u32,
    notice: Option<String>,
    countdown: Option<u32>,
    warning: Option<String>,
    can_postpone: bool,
}

impl AppState {
    pub fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }

    fn height(&self) -> Option<u16> {
        self.desk.borrow().height
    }

    fn ui(&self) -> UiState {
        let desk = self.desk.borrow().clone();
        let s = self.settings.lock().unwrap().clone();
        let view = self.view.lock().unwrap().clone();
        UiState {
            height: desk.height.map(logic::centimeters),
            // Without a remembered desk, searching only finds one in pairing mode.
            status: i18n::t(if desk.status == Status::Searching && s.desk_id.is_none() {
                "Hold the Bluetooth button on the desk until it blinks"
            } else {
                desk.status.label()
            })
            .into(),
            ready: desk.status == Status::Connected && desk.height.is_some(),
            paired: s.desk_id.is_some(),
            sitting: s.sitting.map(logic::centimeters),
            standing: s.standing.map(logic::centimeters),
            sitting_cm: s.sitting.map(|h| 62.0 + h as f64 / 100.0),
            standing_cm: s.standing.map(|h| 62.0 + h as f64 / 100.0),
            auto: s.auto,
            sit_minutes: s.sit_minutes,
            stand_minutes: s.stand_minutes,
            notice: view.notice.map(|n| i18n::t(n).into()),
            countdown: view.countdown,
            warning: view.warning,
            can_postpone: view.can_postpone,
        }
    }

    fn change_settings(&self, change: impl FnOnce(&mut settings::Settings)) {
        let mut s = self.settings.lock().unwrap();
        change(&mut s);
        if let Err(e) = settings::save(&self.settings_path, &s) {
            eprintln!("DeskShift: saving settings failed: {e}");
        }
    }
}

/// Sends the current state to the panel and updates the tray text.
pub fn publish(app: &AppHandle) {
    let state = app.state::<AppState>();
    let ui = state.ui();
    if let Some(tray) = app.tray_by_id("main") {
        let text = logic::tray_text(state.height(), ui.countdown);
        let _ = tray.set_tooltip(Some(&text));
        #[cfg(not(target_os = "windows"))]
        let _ = tray.set_title(Some(&text));
    }
    let _ = app.emit("state", ui);
}

/// The panel's content height changes with the connection and the settings shown.
#[tauri::command]
fn fit_panel(height: f64, window: tauri::WebviewWindow) {
    let _ = window.set_size(tauri::LogicalSize::new(260.0, height.clamp(120.0, 900.0)));
}

#[tauri::command]
fn get_state(state: State<AppState>) -> UiState {
    state.ui()
}

#[tauri::command]
fn strings() -> HashMap<&'static str, &'static str> {
    i18n::all()
}

#[tauri::command]
fn move_to_preset(which: String, state: State<AppState>) {
    let s = state.settings.lock().unwrap().clone();
    if let Some(h) = if which == "sit" { s.sitting } else { s.standing } {
        state.send(Command::MoveTo(h));
    }
}

/// Only from the focused panel: a hidden panel whose page missed the button release must not keep the desk moving.
#[tauri::command]
fn nudge(up: bool, window: tauri::WebviewWindow, state: State<AppState>) {
    if window.is_focused().unwrap_or(false) {
        state.send(Command::Nudge { up, at: std::time::Instant::now() });
    }
}

#[tauri::command]
fn move_by(delta: i32, state: State<AppState>) {
    if let Some(h) = state.height() {
        state.send(Command::MoveTo(logic::shifted(h, delta)));
    }
}

#[tauri::command]
fn stop(state: State<AppState>) {
    state.send(Command::Stop);
}

#[tauri::command]
fn reconnect(state: State<AppState>) {
    state.send(Command::Reconnect);
}

#[tauri::command]
fn forget_desk(app: AppHandle, state: State<AppState>) {
    state.change_settings(|s| s.desk_id = None);
    state.send(Command::Forget);
    publish(&app);
}

#[tauri::command]
fn save_preset(which: String, app: AppHandle, state: State<AppState>) {
    let Some(h) = state.height() else { return };
    state.change_settings(|s| if which == "sit" { s.sitting = Some(h) } else { s.standing = Some(h) });
    publish(&app);
}

/// A sitting or standing height typed in by hand; out-of-range values are ignored and the panel shows the old one again.
#[tauri::command]
fn set_preset_cm(which: String, cm: f64, app: AppHandle, state: State<AppState>) {
    if let Some(h) = logic::raw_from_cm(cm) {
        state.change_settings(|s| if which == "sit" { s.sitting = Some(h) } else { s.standing = Some(h) });
    }
    publish(&app);
}

#[tauri::command]
fn set_auto(enabled: bool, sit_minutes: u32, stand_minutes: u32, app: AppHandle, state: State<AppState>) {
    state.change_settings(|s| {
        s.auto = enabled;
        s.sit_minutes = sit_minutes.clamp(5, 180);
        s.stand_minutes = stand_minutes.clamp(5, 120);
    });
    publish(&app);
}

#[tauri::command]
fn move_now(state: State<AppState>) {
    state.auto.lock().unwrap().move_now(controller::now());
}

#[tauri::command]
fn postpone(state: State<AppState>) {
    state.auto.lock().unwrap().postpone(controller::now());
}

#[tauri::command]
fn quit(app: AppHandle, state: State<AppState>) {
    state.send(Command::Stop);
    app.exit(0);
}

fn toggle_panel(app: &AppHandle) {
    match app.get_webview_window("panel") {
        Some(panel) if panel.is_visible().unwrap_or(false) => {
            let _ = panel.hide();
        }
        _ => show_panel(app),
    }
}

pub fn show_panel(app: &AppHandle) {
    let Some(panel) = app.get_webview_window("panel") else { return };
    // Linux trays report no clicks or position, so the panel opens at the top right there.
    #[cfg(target_os = "macos")]
    let _ = panel.move_window(Position::TrayBottomCenter);
    #[cfg(target_os = "windows")]
    let _ = panel.move_window(Position::TrayCenter);
    #[cfg(target_os = "linux")]
    let _ = panel.move_window(Position::TopRight);
    let _ = panel.show();
    let _ = panel.set_focus();
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_positioner::init())
        .plugin(tauri_plugin_notification::init())
        .invoke_handler(tauri::generate_handler![
            get_state, fit_panel, strings, move_to_preset, nudge, move_by, stop, reconnect, save_preset, forget_desk, set_preset_cm, set_auto, move_now, postpone, quit
        ])
        .on_window_event(|window, event| {
            // The panel closes when it loses focus, and a held button must not keep the desk moving.
            if window.label() == "panel" && matches!(event, WindowEvent::Focused(false)) {
                let _ = window.hide();
                window.state::<AppState>().send(Command::Stop);
            }
        })
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let settings_path = settings::default_path();
            let loaded = settings::load(&settings_path);
            let desk = desk::spawn(loaded.desk_id.clone());
            let mut changes = desk.state.clone();
            app.manage(AppState {
                commands: desk.commands,
                desk: desk.state,
                settings: Mutex::new(loaded),
                settings_path,
                view: Mutex::new(View::default()),
                auto: Mutex::new(logic::AutoSwitch::default()),
            });

            WebviewWindowBuilder::new(app, "panel", WebviewUrl::App("index.html".into()))
                .title("DeskShift")
                .inner_size(260.0, 440.0)
                .resizable(false)
                .decorations(false)
                .always_on_top(true)
                .skip_taskbar(true)
                .visible(false)
                .build()?;

            let open = MenuItem::with_id(app, "open", i18n::t("Open DeskShift"), true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", i18n::t("Quit"), true, None::<&str>)?;
            TrayIconBuilder::with_id("main")
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("DeskShift")
                .menu(&Menu::with_items(app, &[&open, &quit_item])?)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => toggle_panel(app),
                    "quit" => quit(app.clone(), app.state::<AppState>()),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    tauri_plugin_positioner::on_tray_event(tray.app_handle(), &event);
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                        toggle_panel(tray.app_handle());
                    }
                })
                .build(app)?;

            warning::create(app.handle())?;
            controller::start(app.handle().clone());
            let handle = app.handle().clone();
            let mut known = handle.state::<AppState>().settings.lock().unwrap().desk_id.clone();
            tauri::async_runtime::spawn(async move {
                publish(&handle);
                while changes.changed().await.is_ok() {
                    // For troubleshooting: visible when started from a terminal.
                    let desk = changes.borrow().clone();
                    eprintln!("DeskShift: {desk:?}");
                    let state = handle.state::<AppState>();
                    if logic::remember_desk(known.as_deref(), desk.id.as_deref()) {
                        state.change_settings(|s| s.desk_id = desk.id.clone());
                    }
                    known = desk.id.clone();
                    publish(&handle);
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running DeskShift");
}
