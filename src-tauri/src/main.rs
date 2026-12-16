// Hides the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod desk;
mod i18n;
mod logic;
mod settings;

use tauri::{tray::TrayIconBuilder, Manager};

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            TrayIconBuilder::with_id("main")
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("DeskShift")
                .build(app)?;
            // Temporary until the panel exists: log every desk state change.
            let desk = desk::spawn();
            let mut state = desk.state.clone();
            app.manage(desk);
            tauri::async_runtime::spawn(async move {
                while state.changed().await.is_ok() {
                    eprintln!("DeskShift: {:?}", *state.borrow());
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running DeskShift");
}
