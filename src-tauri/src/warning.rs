//! The silent warning before an automatic move. Replaced per platform in the next step.

use tauri::AppHandle;

pub fn show(_app: &AppHandle, text: &str, can_postpone: bool) {
    eprintln!("DeskShift: warning shown: {text} (postpone: {can_postpone})");
}

pub fn update(_app: &AppHandle, _text: &str, _can_postpone: bool) {}

pub fn hide(_app: &AppHandle) {
    eprintln!("DeskShift: warning hidden");
}
