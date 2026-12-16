# DeskShift cross-platform – implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** DeskShift as one Tauri 2 app in Rust that does on macOS, Windows and Kubuntu what Swift app 1.1 does, plus releasing the desk connection while the user is away.

**Architecture:** Pure logic (protocol, end of a move, automatic switching, releasing the connection) in `logic.rs`, fully tested. A Bluetooth task (`desk.rs`) owns the connection and takes commands over a channel. A controller (`controller.rs`) checks settings, idle time and desk state every second and drives switching, the warning and the release. UI in plain HTML/JS; platform-specific parts behind `#[cfg(target_os)]` in `idle.rs` and `warning.rs`.

**Tech Stack:** stable Rust, Tauri 2 (`tauri`, `tauri-plugin-positioner`), `btleplug`, `tokio`, `serde`/`serde_json`, `sys-locale`; macOS: `tauri-nspanel`, Windows: `windows`, Linux: `zbus`. No npm, no frontend framework.

**Spec:** `docs/superpowers/specs/2026-12-16-cross-platform-design.md`. When in doubt, behave like `DeskLogic.swift`, `Desk.swift`, `AutoSwitch.swift`, `App.swift` on this branch.

> Note: during implementation the macOS/Windows warning became a system notification (owner's decision), so `tauri-nspanel` and the Windows window code were dropped; see the spec's “Changes after this design”.

## Global Constraints
- Bundle ID `io.github.fbnystn.deskshift`, product name `DeskShift`.
- Heights as raw `u16` 0–6500 (0.1 mm above 62 cm). Display `"{n} cm"` with n = round(62 + raw/100).
- Timer restarts from 2000, warning 60 s, postpone once by 10 min, away from 180 s, a gap > 10 s resets, release the connection from 300 s idle.
- Moving to a target: target every 100 ms. Up/Down: the UI sends a single move command every 300 ms while held. Rust repeats nothing itself, so the desk stops after ~1 s if the UI hangs.
- Texts in English and German, keys and German translations as in `de.lproj/Localizable.strings`, plus “Paused while you are away” / „Pausiert, solange du weg bist“ and “Automatic switching needs idle detection, which is not available here” / „Automatischer Wechsel braucht eine Leerlauferkennung, die hier nicht verfügbar ist“.
- Windows unsigned. No names or email addresses in the public CI log.
- The Swift files stay unchanged until Task 8 removes them.

## Review Focus
1. The UI hangs, the panel closes or the window loses focus while “Up” is held: the desk stops within ~1 s (Task 4, JS events `pointerup`, `pointercancel`, `pointerleave`, `blur`, and the checklist).
2. Idle time not available (e.g. GNOME): the desk never moves automatically and the menu says why (test `without_idle_never` in Task 1, display in Task 5).
3. Settings file missing or broken: defaults, no crash (test `corrupt_file_gives_defaults` in Task 2).
4. Computer A is paused while you work on computer B: A does not connect while A is idle, and connects again as soon as you are back at A (tests `keep_connection_*` in Task 1).
5. Bluetooth off or no desk in range at start: understandable status, no crash, connects later by itself (Task 3, check step).

---

### Task 1: Scaffold and logic with tests

**Files:**
- Create: `src-tauri/Cargo.toml`, `src-tauri/build.rs`, `src-tauri/tauri.conf.json`, `src-tauri/capabilities/default.json`, `src-tauri/src/main.rs` (minimal: empty app with a tray icon), `src-tauri/src/logic.rs`, `ui/index.html` (placeholder; `frontendDist` in `tauri.conf.json` points to `../ui`), `src-tauri/icons/` (from `cargo tauri icon` with a simple icon)
- Modify: `.gitignore` (`src-tauri/target/`, `src-tauri/gen/`)

**Interfaces:**
- Produces (`logic.rs`):
  - `pub const HEIGHT_MAX: u16 = 6500;`
  - `pub fn centimeters(raw: u16) -> String`
  - `pub fn parse_sample(data: &[u8]) -> Option<(u16, i16)>` (height, speed; exactly 4 bytes)
  - `pub fn target_bytes(raw: i32) -> [u8; 2]` (clamped to 0…6500, little-endian)
  - `pub struct Move` with `pub fn new(target: u16) -> Move` and `pub fn is_finished(&mut self, height: u16, speed: i16) -> bool`
  - `pub struct AutoSwitch` with `pub sitting: Option<u16>`, `pub standing: Option<u16>`, `pub sit_secs: f64` (2700), `pub stand_secs: f64` (1200), `pub fn update(&mut self, now: f64, height: u16, idle: Option<f64>) -> Option<u16>`, `pub fn postpone(&mut self, now: f64)`, `pub fn move_now(&mut self, now: f64)`, `pub fn warning_ends(&self) -> Option<f64>`, `pub fn can_postpone(&self) -> bool`, `pub fn target_for(&self, height: u16) -> Option<u16>`
  - `pub fn keep_connection(idle: Option<f64>, moving: bool) -> bool`

- [ ] **Step 1:** Install the Tauri CLI: `cargo install tauri-cli --version "^2" --locked`. Check: `cargo tauri --version` shows 2.x.
- [ ] **Step 2: Write tests** in `logic.rs` (`#[cfg(test)]`), all cases from `Tests.swift` with the same numbers (sitting 1200, standing 5000, called every second from 0, `idle: Some(0.0)` unless stated). Names: `centimeters_range`, `parse_sample_valid`, `parse_sample_short`, `target_bytes_value`, `target_bytes_clamped`, `move_arrives`, `move_obstacle`, `move_stuck_after_20`, `warning_60s_before`, `sitting_switches_after_45min`, `standing_switches_after_20min`, `small_change_ignored`, `big_change_restarts`, `away_restarts`, `gap_restarts`, `postpone_once`, `move_now`, `without_presets_never`. New:
  ```rust
  #[test] fn without_idle_never() { let mut a = auto(); assert_eq!(run(&mut a, 0..=9000, 1200, None), None); }
  #[test] fn keep_connection_active() { assert!(keep_connection(Some(10.0), false)); }
  #[test] fn keep_connection_away() { assert!(!keep_connection(Some(300.0), false)); }
  #[test] fn keep_connection_while_moving() { assert!(keep_connection(Some(9999.0), true)); }
  #[test] fn keep_connection_unknown_idle() { assert!(keep_connection(None, false)); }
  ```
- [ ] **Step 3:** `cargo test --manifest-path src-tauri/Cargo.toml` fails (functions missing).
- [ ] **Step 4:** Implement the logic, algorithm as in `DeskLogic.swift`. `idle: None` behaves like being away (restart, no target).
- [ ] **Step 5:** Tests pass. `cargo tauri dev` starts an app with a tray icon.
- [ ] **Step 6:** Commit.

### Task 2: Settings and language

**Files:** Create `src-tauri/src/settings.rs`, `src-tauri/src/i18n.rs`

**Interfaces:**
- Produces: `#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)] pub struct Settings { pub sitting: Option<u16>, pub standing: Option<u16>, pub auto: bool, pub sit_minutes: u32, pub stand_minutes: u32 }` with `Default` (None, None, true, 45, 20). `pub fn load(path: &Path) -> Settings`, `pub fn save(path: &Path, s: &Settings) -> std::io::Result<()>`, `pub fn default_path() -> PathBuf` (`dirs` config folder + `DeskShift/settings.json`). `pub fn t(key: &str) -> &'static str` and `pub fn all() -> HashMap<&'static str, &'static str>` (language decided once via `sys-locale`: starts with `de` → German, otherwise English). The keys are the English texts.
- [ ] **Step 1: Tests:** `roundtrip` (save and load equal), `missing_file_gives_defaults`, `corrupt_file_gives_defaults` (file `{nonsense`), `minutes_clamped` (loaded 0 → 5, 999 → 180 or 120), `every_key_has_german` (every German translation present and not empty).
- [ ] **Step 2:** Red, then implement, then green.
- [ ] **Step 3:** Commit.

### Task 3: Bluetooth connection

**Files:** Create `src-tauri/src/desk.rs`

**Interfaces:**
- Consumes: `logic::{parse_sample, target_bytes, Move}`
- Produces: `pub enum Status { Starting, Searching, Connecting, Connected, Paused, BluetoothOff, Unauthorized, PairingNeeded, Disconnected }` with `pub fn label(&self) -> &'static str` (English key for `i18n::t`). `#[derive(Clone)] pub struct DeskState { pub height: Option<u16>, pub status: Status, pub moving: bool }`. `pub enum Command { MoveTo(u16), Nudge { up: bool }, Stop, Reconnect, Pause, Resume }`. `pub struct Desk { pub commands: tokio::sync::mpsc::Sender<Command>, pub state: tokio::sync::watch::Receiver<DeskState> }` and `pub fn spawn() -> Desk` (task on `tauri::async_runtime`).
- [ ] **Step 1:** Implement following the protocol in the spec and the flow of `Desk.swift`: scan for service `0001` with our own post-filter (BlueZ filters globally), first match, connect, discover services, subscribe to and read `0021`, DPG wake-up if `0011` exists. On disconnect, search again after 2 s unless paused. `MoveTo`: wake, stop, then every 100 ms write the target and read the height; `Move::is_finished` decides; 30 s limit; then stop (`FF 00` to `0002`, `01 80` to `0031`). `Nudge`: exactly one `47 00`/`46 00` command. `Pause`: stop, disconnect, status `Paused`. Write type: with response if the characteristic has `WRITE`.
- [ ] **Step 2: Check on the Mac:** a test hook in `main.rs` logs the state. `cargo tauri dev` shows “Connected” and a plausible height. With Bluetooth off: status `BluetoothOff`, no crash, connected after turning it on.
- [ ] **Step 3:** Commit.

### Task 4: Tray and panel

**Files:** Modify `src-tauri/src/main.rs`, `src-tauri/tauri.conf.json`; Create `ui/index.html`, `ui/panel.js`, `ui/style.css`

**Interfaces:**
- Consumes: `Desk`, `Settings`, `i18n`
- Produces Tauri commands: `get_state() -> UiState`, `strings() -> HashMap<String,String>`, `move_to_preset(which: String)` (`"sit"`/`"stand"`), `nudge(up: bool)`, `move_by(delta: i32)` (current height + delta, clamped), `stop()`, `reconnect()`, `save_preset(which: String)`, `set_auto(enabled: bool, sit_minutes: u32, stand_minutes: u32)`, `quit()`. Event `state` with `UiState { height: Option<String>, status: String, ready: bool, sitting: Option<String>, standing: Option<String>, auto: bool, sit_minutes: u32, stand_minutes: u32, notice: Option<String>, countdown: Option<u32> }`.
- [ ] **Step 1:** Panel window `panel` (hidden, frameless, 260 px wide) laid out like `App.swift`. A click on the tray icon opens it at the icon (`tauri-plugin-positioner`, `TrayCenter`); losing focus hides it and sends `stop`.
- [ ] **Step 2:** Up/Down in `panel.js`: on `pointerdown` send `nudge` at once and then every 300 ms; end on `pointerup`, `pointercancel`, `pointerleave` and `window blur`, then `stop`. For keyboard and screen readers, activating with Enter/Space moves by 1 cm (`move_by(±100)`).
- [ ] **Step 3:** Tray display: macOS `set_title("↕ 74 cm")` or countdown `"↕ 0:59"`. Windows and Linux: tooltip with the same text; Linux also `set_title`.
- [ ] **Step 4: Check on the Mac:** checklist items 1–5 from the spec. Holding and releasing outside the button stops.
- [ ] **Step 5:** Commit.

### Task 5: Controller, idle time, sharing the connection

**Files:** Create `src-tauri/src/controller.rs`, `src-tauri/src/idle.rs`; Modify `main.rs`

**Interfaces:**
- Consumes: `AutoSwitch`, `keep_connection`, `Desk`, `Settings`, `warning::{show, update, hide}` (Task 6; until then a stub that only logs)
- Produces: `pub fn idle_seconds() -> Option<f64>`. `pub fn start(app: AppHandle)` starts the one-second loop.
- [ ] **Step 1:** `idle_seconds`: macOS `CGEventSourceSecondsSinceLastEventType(combinedSessionState, kCGAnyInputEventType)`, Windows `GetLastInputInfo` against `GetTickCount`, Linux D-Bus `org.freedesktop.ScreenSaver` `/org/freedesktop/ScreenSaver` `GetSessionIdleTime`. On Kubuntu, check whether the answer is seconds or milliseconds and convert accordingly. Errors → `None`.
- [ ] **Step 2:** Loop every second: copy settings into `AutoSwitch`. `keep_connection` false → `Pause`, otherwise `Resume` if paused. With automatic switching on and `Connected`: `update(now, height, idle)`, a target → `MoveTo`. Show, update or hide the warning according to `warning_ends()`. Set `notice` when automatic switching is on but `idle_seconds()` returns `None`. Send the state as a `state` event.
- [ ] **Step 3: Check on the Mac:** sitting time 5 min, warning after 4 min (log), being away > 3 min prevents the move, after 5 min idle the status is “Paused” and the desk is free for the Swift app.
- [ ] **Step 4:** Commit.

### Task 6: Warning per system

**Files:** Create `src-tauri/src/warning.rs`, `ui/warning.html`; Modify `tauri.conf.json`

**Interfaces:**
- Produces: `pub fn show(app: &AppHandle, text: &str, can_postpone: bool)`, `pub fn update(app: &AppHandle, text: &str, can_postpone: bool)`, `pub fn hide(app: &AppHandle)`. The buttons call the commands `move_now()` and `postpone()` (new in `main.rs`, calling `AutoSwitch::move_now/postpone`).
- [ ] **Step 1: macOS:** turn the `warning` window into a non-activating panel with `tauri-nspanel`, status bar level, on all spaces and above full screen, top right with a 16 px margin. A click must work without focus first.
- [ ] **Step 2: Windows:** the same window with `WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW`, shown with `SW_SHOWNOACTIVATE`.
- [ ] **Step 3: Linux:** `org.freedesktop.Notifications.Notify` with actions `move-now`/`move-later`, hint `urgency` = 2, `replaces_id` for updates at most every 10 s. Subscribe to `ActionInvoked`, `CloseNotification` when hiding.
- [ ] **Step 4: Check on the Mac:** checklist items 6–8, also above a full-screen Keynote presentation.
- [ ] **Step 5:** Commit.

### Task 7: Test builds for all three systems

**Files:** Create `.github/workflows/ci.yml`

- [ ] **Step 1:** On every push to `rust-rewrite` and on pull requests: matrix `macos-15`, `windows-latest`, `ubuntu-24.04`. On Ubuntu first install `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libdbus-1-dev pkg-config`. Then `cargo test` and `cargo tauri build` (macOS `.app`, Windows `.msi`, Linux `.deb`, unsigned). Upload the results with `actions/upload-artifact` as `DeskShift-<os>`.
- [ ] **Step 2:** Push; the run is green; three artifacts exist.
- [ ] **Step 3: Check by the owner:** Windows PC and Kubuntu, checklist 1–9. Fix any bugs found as new steps in Tasks 3–6.
- [ ] **Step 4:** Commit.

### Task 8: Release 2.0 and replacing the Swift app

Start only when the checklist has passed on all three computers.

**Files:** Modify `.github/workflows/release.yml`, `README.md`, `README.de.md`; Delete `App.swift`, `AutoSwitch.swift`, `Desk.swift`, `DeskLogic.swift`, `Tests.swift`, `Info.plist`, `build.sh`, `en.lproj/`, `de.lproj/`

- [ ] **Step 1:** `release.yml` as a matrix like `ci.yml`. macOS signed and notarized through Tauri's environment variables, filled from the existing secrets: `APPLE_CERTIFICATE` ← `DEVELOPER_ID_P12`, `APPLE_CERTIFICATE_PASSWORD` ← `DEVELOPER_ID_P12_PASSWORD`, `APPLE_SIGNING_IDENTITY` by fingerprint as before, `APPLE_API_KEY`/`APPLE_API_ISSUER`/`APPLE_API_KEY_PATH` from `NOTARY_*`. Attach all packages to one release.
- [ ] **Step 2:** README in both languages: installation per system including pairing through the system settings (Windows, Linux) and the SmartScreen note, building it yourself with `cargo tauri build`.
- [ ] **Step 3:** Delete the Swift files, pull request `rust-rewrite` → `main`. After the merge, tag `v2.0.0`.
