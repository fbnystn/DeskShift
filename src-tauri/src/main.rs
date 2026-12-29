// Hides the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod controller;
mod desk;
mod i18n;
mod idle;
mod logic;
mod settings;
mod update;
mod warning;

use desk::{Command, DeskState, Status};
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, State, WebviewUrl, WebviewWindowBuilder, WindowEvent};
#[cfg(target_os = "linux")]
use gtk::prelude::*;
#[cfg(target_os = "macos")]
use tauri_plugin_positioner::{Position, WindowExt};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_notification::NotificationExt;
use tokio::sync::{mpsc, watch};

pub struct AppState {
    commands: mpsc::UnboundedSender<Command>,
    desk: watch::Receiver<DeskState>,
    settings: Mutex<settings::Settings>,
    settings_path: PathBuf,
    /// What the automatic switch shows; written by the controller.
    view: Mutex<View>,
    auto: Mutex<logic::AutoSwitch>,
    /// A newer released version, e.g. "2.2.0", once GitHub has been asked.
    update: Mutex<Option<String>>,
}

#[derive(Default, Clone, PartialEq)]
pub struct View {
    pub notice: Option<&'static str>,
    pub countdown: Option<u32>,
    /// The warning text while an automatic move is coming.
    pub warning: Option<String>,
    pub can_postpone: bool,
    /// The next automatic move outside a warning: "Stand" or "Sit", and when, in wall-clock seconds.
    pub next_switch: Option<(&'static str, f64)>,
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
    /// The desk's range and exact heights for the input fields, in centimetres.
    lowest_cm: f64,
    highest_cm: f64,
    sitting_cm: Option<f64>,
    standing_cm: Option<f64>,
    store_on_desk: bool,
    /// Whether the connected desk's saved positions could be read.
    desk_memory: bool,
    /// Set while the panel asks whether to overwrite the desk's heights with this computer's.
    copy_offer: Option<CopyOffer>,
    auto: bool,
    sit_minutes: u32,
    stand_minutes: u32,
    warning_seconds: u32,
    postpone_minutes: u32,
    postpone_unlimited: bool,
    notice: Option<String>,
    /// Why the last move ended early.
    fault: Option<String>,
    countdown: Option<u32>,
    warning: Option<String>,
    can_postpone: bool,
    next_target: Option<String>,
    /// Seconds since 1970, formatted by the panel in the system's locale.
    next_at: Option<f64>,
    update: Option<String>,
    /// Whether the system starts DeskShift at login.
    autostart: bool,
    ask_autostart: bool,
}

#[derive(Serialize, Clone)]
struct CopyOffer {
    /// Nothing is saved in the desk yet, so nothing would be overwritten.
    empty: bool,
    rows: Vec<CopyRow>,
}

#[derive(Serialize, Clone)]
struct CopyRow {
    name: &'static str,
    desk: Option<String>,
    computer: String,
    same: bool,
}

impl AppState {
    pub fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }

    fn height(&self) -> Option<u16> {
        self.desk.borrow().height
    }

    fn ui(&self, app: &AppHandle) -> UiState {
        let desk = self.desk.borrow().clone();
        let s = self.settings.lock().unwrap().clone();
        let view = self.view.lock().unwrap().clone();
        let (sitting, standing) = s.heights(desk.memory.as_deref());
        let text = |h| logic::centimeters(h, desk.base);
        let exact = |h| logic::exact_cm(h, desk.base);
        // Asked each time: the user can also change it in the system's settings.
        let autostart = app.autolaunch().is_enabled().unwrap_or(false);
        UiState {
            height: desk.height.map(text),
            // Without a remembered desk, searching only finds one in pairing mode.
            status: i18n::t(if desk.status == Status::Searching && s.desk_id.is_none() {
                "Hold the Bluetooth button on the desk until it blinks"
            } else {
                desk.status.label()
            })
            .into(),
            ready: desk.status == Status::Connected && desk.height.is_some(),
            paired: s.desk_id.is_some(),
            sitting: sitting.map(text),
            standing: standing.map(text),
            sitting_cm: sitting.map(exact),
            standing_cm: standing.map(exact),
            lowest_cm: exact(0),
            highest_cm: exact(logic::HEIGHT_MAX),
            store_on_desk: s.store_on_desk,
            desk_memory: desk.memory.is_some(),
            copy_offer: copy_offer(&s, desk.memory.as_deref(), desk.base),
            auto: s.auto,
            sit_minutes: s.sit_minutes,
            stand_minutes: s.stand_minutes,
            warning_seconds: s.warning_seconds,
            postpone_minutes: s.postpone_minutes,
            postpone_unlimited: s.postpone_unlimited,
            fault: desk.fault.as_ref().map(|(fault, _)| fault_text(fault)),
            notice: view.notice.map(|n| i18n::t(n).into()),
            countdown: view.countdown,
            warning: view.warning,
            can_postpone: view.can_postpone,
            next_target: view.next_switch.map(|(name, _)| i18n::t(name).into()),
            next_at: view.next_switch.map(|(_, at)| at),
            update: self.update.lock().unwrap().clone(),
            autostart,
            ask_autostart: !s.autostart_asked && !autostart,
        }
    }

    /// Saves the given heights where the user keeps them. False if the desk could not hold them as sitting and standing.
    /// Clears the question about the computer's heights: whoever saves a height in the desk has decided.
    fn save_heights(&self, sit: Option<u16>, stand: Option<u16>, app: &AppHandle) -> bool {
        let saved = if self.settings.lock().unwrap().store_on_desk {
            let writes = logic::memory_writes(self.desk.borrow().memory.as_deref().unwrap_or_default(), sit, stand);
            let possible = writes.is_some();
            if possible && sit.or(stand).is_some() {
                self.change_settings(|s| s.ask_copy = false);
            }
            if let Some(writes) = writes.filter(|w| !w.is_empty()) {
                self.send(Command::SaveMemory(writes));
            }
            possible
        } else {
            self.change_settings(|s| {
                s.sitting = sit.or(s.sitting);
                s.standing = stand.or(s.standing);
            });
            true
        };
        publish(app);
        saved
    }

    fn change_settings(&self, change: impl FnOnce(&mut settings::Settings)) {
        let mut s = self.settings.lock().unwrap();
        change(&mut s);
        if let Err(e) = settings::save(&self.settings_path, &s) {
            eprintln!("DeskShift: saving settings failed: {e}");
        }
    }
}

fn fault_text(fault: &logic::Fault) -> String {
    match fault {
        logic::Fault::Obstacle => i18n::t("The desk hit an obstacle and stopped. Clear the path before you move it again.").into(),
        logic::Fault::Other(code) => i18n::t("The desk reported an error and stopped ({code})").replace("{code}", code),
    }
}

/// What the question about this computer's heights shows; `None` if there is nothing to ask.
fn copy_offer(s: &settings::Settings, memory: Option<&[Option<u16>]>, base: u16) -> Option<CopyOffer> {
    let text = |h| logic::centimeters(h, base);
    let memory = memory.filter(|_| s.asks_to_copy(memory))?;
    let (sit, stand) = logic::memory_heights(memory);
    let row = |name, desk: Option<u16>, computer: Option<u16>| {
        computer.map(|c| CopyRow { name: i18n::t(name), desk: desk.map(text), computer: text(c), same: desk == computer })
    };
    Some(CopyOffer {
        empty: memory.iter().all(|h| h.is_none()),
        rows: [row("Stand", stand, s.standing), row("Sit", sit, s.sitting)].into_iter().flatten().collect(),
    })
}

/// Sends the current state to the panel and updates the tray text.
pub fn publish(app: &AppHandle) {
    let state = app.state::<AppState>();
    let ui = state.ui(app);
    if let Some(tray) = app.tray_by_id("main") {
        let text = logic::tray_text(ui.height.as_deref(), ui.countdown);
        let _ = tray.set_tooltip(Some(&text));
        #[cfg(not(target_os = "windows"))]
        let _ = tray.set_title(Some(&text));
    }
    let _ = app.emit("state", ui);
}

/// The panel's content height changes with the connection and the settings shown.
#[tauri::command]
fn fit_panel(height: f64, window: tauri::WebviewWindow) {
    let free = window.current_monitor().ok().flatten().map_or((f64::INFINITY, 1.0), |m| (m.work_area().size.height as f64, m.scale_factor()));
    let size = tauri::LogicalSize::new(260.0, logic::panel_height(height, free.0, free.1));
    // Equal limits keep the user from resizing the panel, see `resizable` where it is created.
    #[cfg(target_os = "linux")]
    {
        let _ = window.set_min_size(Some(size));
        let _ = window.set_max_size(Some(size));
    }
    let _ = window.set_size(size);
}

#[tauri::command]
fn get_state(app: AppHandle, state: State<AppState>) -> UiState {
    state.ui(&app)
}

#[tauri::command]
fn strings() -> HashMap<&'static str, &'static str> {
    i18n::all()
}

#[tauri::command]
fn move_to_preset(which: String, state: State<AppState>) {
    let (sitting, standing) = state.settings.lock().unwrap().heights(state.desk.borrow().memory.as_deref());
    if let Some(h) = if which == "sit" { sitting } else { standing } {
        state.send(Command::MoveTo { target: h, automatic: false });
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
        state.send(Command::MoveTo { target: logic::shifted(h, delta), automatic: false });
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
    state.change_settings(|s| {
        s.desk_id = None;
        // The next desk may hold other heights.
        s.ask_copy = true;
    });
    state.send(Command::Forget);
    publish(&app);
}

#[tauri::command]
fn save_preset(which: String, app: AppHandle, state: State<AppState>) -> bool {
    let Some(h) = state.height() else { return true };
    state.save_heights((which == "sit").then_some(h), (which != "sit").then_some(h), &app)
}

/// A sitting or standing height typed in by hand; out-of-range values are ignored and the panel shows the old one again.
#[tauri::command]
fn set_preset_cm(which: String, cm: f64, app: AppHandle, state: State<AppState>) -> bool {
    let h = logic::raw_from_cm(cm, state.desk.borrow().base);
    state.save_heights(h.filter(|_| which == "sit"), h.filter(|_| which != "sit"), &app)
}

/// Whether the heights are kept in the desk or on this computer. Nothing is copied by switching.
#[tauri::command]
fn set_store_on_desk(enabled: bool, app: AppHandle, state: State<AppState>) {
    state.change_settings(|s| {
        s.store_on_desk = enabled;
        s.ask_copy = enabled;
    });
    publish(&app);
}

/// The user keeps the desk's heights, so the panel stops asking.
#[tauri::command]
fn keep_desk_heights(app: AppHandle, state: State<AppState>) {
    state.change_settings(|s| s.ask_copy = false);
    publish(&app);
}

/// Overwrites the desk's sitting and standing height with the ones saved on this computer.
#[tauri::command]
fn copy_to_desk(app: AppHandle, state: State<AppState>) -> bool {
    let (sitting, standing) = {
        let s = state.settings.lock().unwrap();
        (s.sitting, s.standing)
    };
    state.save_heights(sitting, standing, &app)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn set_auto(
    enabled: bool,
    sit_minutes: u32,
    stand_minutes: u32,
    warning_seconds: u32,
    postpone_minutes: u32,
    postpone_unlimited: bool,
    app: AppHandle,
    state: State<AppState>,
) {
    state.change_settings(|s| {
        s.auto = enabled;
        s.sit_minutes = sit_minutes.clamp(5, 180);
        s.stand_minutes = stand_minutes.clamp(5, 120);
        s.warning_seconds = warning_seconds.clamp(15, 120);
        s.postpone_minutes = postpone_minutes.clamp(1, 480);
        s.postpone_unlimited = postpone_unlimited;
    });
    publish(&app);
}

/// The answer to the first-run question, or the switch in the panel. If it fails, the panel shows the old state again.
#[tauri::command]
fn set_autostart(enabled: bool, app: AppHandle, state: State<AppState>) {
    let autostart = app.autolaunch();
    match if enabled { autostart.enable() } else { autostart.disable() } {
        Ok(()) => state.change_settings(|s| s.autostart_asked = true),
        Err(e) => eprintln!("DeskShift: changing the start at login failed: {e}"),
    }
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
fn open_releases() {
    update::open_releases();
}

#[tauri::command]
fn quit(app: AppHandle, state: State<AppState>) {
    state.send(Command::Stop);
    app.exit(0);
}

/// Where the tray icon was last clicked, in physical pixels; the panel opens next to it. Not on macOS, where the
/// positioner plugin places it: that one cannot find the tray on Linux, and does not keep the panel on the screen.
/// `None` until the first click or opening.
#[cfg(not(target_os = "macos"))]
static LAST_CLICK: Mutex<Option<PhysicalPosition<f64>>> = Mutex::new(None);

/// The panel's size when it was last placed after a change of size.
#[cfg(not(target_os = "macos"))]
static PANEL_SIZE: Mutex<Option<tauri::PhysicalSize<u32>>> = Mutex::new(None);

/// When the panel last hid because it lost focus. Clicking the tray icon of an open panel first takes the focus
/// away, which hides it, and then reports the click, which must not open it again.
#[cfg(target_os = "linux")]
static HIDDEN_AT: Mutex<Option<std::time::Instant>> = Mutex::new(None);

fn hide_unfocused(panel: &tauri::Window) {
    let _ = panel.hide();
    #[cfg(target_os = "linux")]
    {
        *HIDDEN_AT.lock().unwrap() = Some(std::time::Instant::now());
    }
}

/// Whether a drop-down list or context menu of the panel is open. In GTK these are windows of their own and take the
/// focus from the panel.
#[cfg(target_os = "linux")]
fn popup_open() -> bool {
    gtk::Window::list_toplevels()
        .iter()
        .filter_map(|w| w.downcast_ref::<gtk::Window>())
        .any(|w| w.window_type() == gtk::WindowType::Popup && w.is_visible())
}

/// Closes the panel once its popup is gone, unless it got the focus back. That takes a moment, hence one more round.
#[cfg(target_os = "linux")]
fn hide_after_popup(panel: tauri::Window) {
    let mut closed = false;
    gtk::glib::timeout_add_local(std::time::Duration::from_millis(100), move || {
        if popup_open() {
            closed = false;
        } else if !closed {
            closed = true;
        } else {
            if !panel.is_focused().unwrap_or(false) {
                hide_unfocused(&panel);
            }
            return gtk::glib::ControlFlow::Break;
        }
        gtk::glib::ControlFlow::Continue
    });
}

fn toggle_panel(app: &AppHandle, click: Option<PhysicalPosition<f64>>) {
    #[cfg(target_os = "linux")]
    if HIDDEN_AT.lock().unwrap().take().is_some_and(|t| logic::closed_by_this_click(t.elapsed())) {
        return;
    }
    match app.get_webview_window("panel") {
        Some(panel) if panel.is_visible().unwrap_or(false) => {
            let _ = panel.hide();
        }
        _ => show_panel_at(app, click),
    }
}

pub fn show_panel(app: &AppHandle) {
    show_panel_at(app, None);
}

#[cfg_attr(target_os = "macos", allow(unused_variables))]
fn show_panel_at(app: &AppHandle, click: Option<PhysicalPosition<f64>>) {
    let Some(panel) = app.get_webview_window("panel") else { return };
    #[cfg(target_os = "macos")]
    let _ = panel.move_window(Position::TrayBottomCenter);
    #[cfg(not(target_os = "macos"))]
    {
        // Opened from the menu or a notification: next to where the tray icon was last clicked, or else where the
        // tray most likely is. Not locked while asking for monitors and sizes: off the main thread that waits for the
        // main thread, which may itself be waiting for the lock.
        let last = *LAST_CLICK.lock().unwrap();
        let click = click.or(last).or_else(|| guess_tray(&panel));
        *LAST_CLICK.lock().unwrap() = click;
        if let (Some(click), Ok(size)) = (click, panel.outer_size()) {
            place_at_click(&panel, click, size);
        }
    }
    let _ = panel.show();
    let _ = panel.set_focus();
}

/// Puts the panel next to the tray icon, within the free area of the monitor that was clicked. All in physical pixels.
#[cfg(not(target_os = "macos"))]
fn place_at_click(panel: &tauri::WebviewWindow, click: PhysicalPosition<f64>, size: tauri::PhysicalSize<u32>) {
    let monitor = panel.monitor_from_point(click.x, click.y).ok().flatten().or_else(|| panel.primary_monitor().ok().flatten());
    let Some(monitor) = monitor else { return };
    let (x, y) = logic::panel_position((click.x, click.y), (size.width as f64, size.height as f64), free_area(&monitor));
    let _ = panel.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32));
}

/// The monitor without its panels and taskbars, as (x, y, width, height); the whole monitor if that is unknown.
#[cfg(not(target_os = "macos"))]
fn free_area(monitor: &tauri::Monitor) -> (f64, f64, f64, f64) {
    let work = monitor.work_area();
    let (at, size) = if work.size.width > 0 && work.size.height > 0 {
        (work.position, work.size)
    } else {
        (*monitor.position(), *monitor.size())
    };
    (at.x as f64, at.y as f64, size.width as f64, size.height as f64)
}

/// Where the tray icon probably is before it was ever clicked: at the right end of the primary monitor's taskbar.
#[cfg(not(target_os = "macos"))]
fn guess_tray(panel: &tauri::WebviewWindow) -> Option<PhysicalPosition<f64>> {
    let monitor = panel.primary_monitor().ok().flatten()?;
    let (at, size) = (monitor.position(), monitor.size());
    let whole = (at.x as f64, at.y as f64, size.width as f64, size.height as f64);
    let (x, y) = logic::tray_guess(whole, free_area(&monitor));
    Some(PhysicalPosition::new(x, y))
}

fn main() {
    // Wayland ignores where a window asks to be, so the panel could not open next to the tray icon.
    // Through XWayland it can; text may look a little softer with fractional scaling.
    #[cfg(target_os = "linux")]
    if std::env::var_os("GDK_BACKEND").is_none() {
        std::env::set_var("GDK_BACKEND", "x11");
    }
    // WebKit's GPU painting threads can crash in the NVIDIA driver when the app quits. The CPU is enough for the panel.
    #[cfg(target_os = "linux")]
    if std::env::var_os("WEBKIT_SKIA_ENABLE_CPU_RENDERING").is_none() {
        std::env::set_var("WEBKIT_SKIA_ENABLE_CPU_RENDERING", "1");
    }
    let builder = tauri::Builder::default()
        // Must be the first plugin. Two running copies would each move the desk on their own timer.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show_panel(app)));
    #[cfg(target_os = "macos")]
    let builder = builder.plugin(tauri_plugin_positioner::init());
    builder
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            get_state, fit_panel, strings, move_to_preset, nudge, move_by, stop, reconnect, save_preset, forget_desk, set_preset_cm, set_store_on_desk, copy_to_desk, keep_desk_heights, set_auto, set_autostart, move_now, postpone, open_releases, quit
        ])
        .on_window_event(|window, event| {
            // A panel above a bottom tray must grow and shrink at its top. Only once it has its new size: the window
            // manager would push the old, higher one back up. On Linux `Resized` also comes after every move, with the
            // same size.
            #[cfg(not(target_os = "macos"))]
            if let ("panel", WindowEvent::Resized(size)) = (window.label(), event) {
                let changed = PANEL_SIZE.lock().unwrap().replace(*size) != Some(*size);
                let click = *LAST_CLICK.lock().unwrap();
                if let (true, Some(click), Some(panel)) = (changed, click, window.app_handle().get_webview_window("panel")) {
                    // On Windows the event leaves out the invisible border around the window.
                    let size = if cfg!(windows) { panel.outer_size().unwrap_or(*size) } else { *size };
                    place_at_click(&panel, click, size);
                }
            }
            // The panel closes when it loses focus. A move to a saved height goes on; a held button is stopped by the page,
            // and without further nudges the desk halts by itself.
            if window.label() == "panel" && matches!(event, WindowEvent::Focused(false)) {
                #[cfg(target_os = "linux")]
                if popup_open() {
                    hide_after_popup(window.clone());
                    return;
                }
                hide_unfocused(window);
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
                update: Mutex::new(None),
            });

            WebviewWindowBuilder::new(app, "panel", WebviewUrl::App("index.html".into()))
                .title("DeskShift")
                .inner_size(260.0, 440.0)
                // GTK keeps a window that is not resizable at least as high as WebKit says the page is. That is too high
                // while the panel is hidden and narrow, and never gets smaller again. `fit_panel` fixes the size instead.
                .resizable(cfg!(target_os = "linux"))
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
                    "open" => toggle_panel(app, None),
                    "quit" => quit(app.clone(), app.state::<AppState>()),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    #[cfg(target_os = "macos")]
                    tauri_plugin_positioner::on_tray_event(tray.app_handle(), &event);
                    if let TrayIconEvent::Click { button, button_state, position, rect, .. } = event {
                        // Centred above the icon on Windows, wherever on it the click was.
                        let position = if cfg!(windows) {
                            let (at, size) = (rect.position.to_physical::<f64>(1.0), rect.size.to_physical::<f64>(1.0));
                            PhysicalPosition::new(at.x + size.width / 2.0, at.y)
                        } else {
                            position
                        };
                        // Also for a right click, whose menu opens the panel too.
                        #[cfg(windows)]
                        {
                            *LAST_CLICK.lock().unwrap() = Some(position);
                        }
                        if (button, button_state) == (MouseButton::Left, MouseButtonState::Up) {
                            toggle_panel(tray.app_handle(), Some(position));
                        }
                    }
                })
                .build(app)?;

            // The entry names the place the app ran from when it was made; the app may have been moved since.
            let autostart = app.autolaunch();
            if autostart.is_enabled().unwrap_or(false) {
                if let Err(e) = autostart.enable() {
                    eprintln!("DeskShift: updating the start at login failed: {e}");
                }
            }

            warning::create(app.handle())?;
            controller::start(app.handle().clone());
            update::start(app.handle().clone());
            let handle = app.handle().clone();
            let mut known = handle.state::<AppState>().settings.lock().unwrap().desk_id.clone();
            let mut had_fault = false;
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
                    // Nobody has the panel open during an automatic move.
                    if let Some((fault, true)) = desk.fault.as_ref().filter(|_| !had_fault) {
                        if let Err(e) = handle.notification().builder().title("DeskShift").body(fault_text(fault)).show() {
                            eprintln!("DeskShift: notification failed: {e}");
                        }
                    }
                    had_fault = desk.fault.is_some();
                    publish(&handle);
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running DeskShift");
}
