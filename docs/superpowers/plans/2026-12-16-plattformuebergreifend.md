# DeskShift plattformübergreifend – Umsetzungsplan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** DeskShift als eine Tauri-2-App in Rust, die auf macOS, Windows und Kubuntu dasselbe kann wie die Swift-App 1.1, plus Freigabe der Tischverbindung bei Abwesenheit.

**Architecture:** Reine Logik (Protokoll, Fahrende, automatischer Wechsel, Verbindungsfreigabe) in `logic.rs`, vollständig getestet. Ein Bluetooth-Task (`desk.rs`) besitzt die Verbindung und nimmt Befehle über einen Kanal an. Ein Controller (`controller.rs`) prüft jede Sekunde Einstellungen, Leerlaufzeit und Tischzustand und steuert Wechsel, Warnung und Freigabe. Oberfläche in schlichtem HTML/JS, plattformeigene Teile hinter `#[cfg(target_os)]` in `idle.rs` und `warning.rs`.

**Tech Stack:** Rust stable, Tauri 2 (`tauri`, `tauri-plugin-positioner`), `btleplug`, `tokio`, `serde`/`serde_json`, `sys-locale`, macOS: `tauri-nspanel`, Windows: `windows`, Linux: `zbus`. Kein npm, kein Frontend-Framework.

**Spec:** `docs/superpowers/specs/2026-12-16-plattformuebergreifend-design.md`. Verhalten im Zweifel wie `DeskLogic.swift`, `Desk.swift`, `AutoSwitch.swift`, `App.swift` auf diesem Branch.

## Global Constraints
- Bundle-ID `io.github.fbnystn.deskshift`, Produktname `DeskShift`.
- Höhen als Rohwert `u16` 0–6500 (0,1 mm über 62 cm). Anzeige `"{n} cm"` mit n = gerundet(62 + raw/100).
- Timer-Neustart ab 2000, Warnung 60 s, einmal 10 min verschieben, abwesend ab 180 s, Lücke > 10 s setzt zurück, Verbindung freigeben ab 300 s Leerlauf.
- Zielfahrt: Zielwert alle 100 ms. Hoch/Runter: die Oberfläche sendet alle 300 ms einen einzelnen Fahrbefehl, solange gedrückt. Rust wiederholt nichts selbst, damit der Tisch nach ~1 s hält, wenn die Oberfläche hängt.
- Texte Englisch und Deutsch, Schlüssel und deutsche Übersetzungen wie in `de.lproj/Localizable.strings`, zusätzlich „Paused while you are away“ / „Pausiert, solange du weg bist“ und „Automatic switching needs idle detection, which is not available here“ / „Automatischer Wechsel braucht eine Leerlauferkennung, die hier nicht verfügbar ist“.
- Windows unsigniert. Im öffentlichen CI-Protokoll keine Namen oder E-Mail-Adressen.
- Swift-Dateien bleiben unverändert, bis Task 8 sie entfernt.

## Review Focus
1. Oberfläche hängt, Panel schließt oder Fenster verliert den Fokus, während „Up“ gedrückt ist: Der Tisch hält nach spätestens ~1 s (Task 4, JS-Ereignisse `pointerup`, `pointercancel`, `pointerleave`, `blur` und Prüfliste).
2. Leerlaufzeit nicht ermittelbar (z. B. GNOME): Der Tisch fährt nie automatisch, das Menü sagt warum (Test `without_idle_never` in Task 1, Anzeige in Task 5).
3. Einstellungsdatei fehlt oder ist kaputt: Standardwerte, kein Absturz (Test `corrupt_file_gives_defaults` in Task 2).
4. Rechner A ist pausiert, du arbeitest an Rechner B: A verbindet sich nicht, solange A untätig ist, und sofort wieder, wenn du an A zurückkommst (Tests `keep_connection_*` in Task 1).
5. Bluetooth aus oder kein Tisch in Reichweite beim Start: verständlicher Status, kein Absturz, später automatisch verbunden (Task 3, Prüfschritt).

---

### Task 1: Gerüst und Logik mit Tests

**Files:**
- Create: `src-tauri/Cargo.toml`, `src-tauri/build.rs`, `src-tauri/tauri.conf.json`, `src-tauri/capabilities/default.json`, `src-tauri/src/main.rs` (minimal: leere App mit Tray-Symbol), `src-tauri/src/logic.rs`, `ui/index.html` (Platzhalter; `frontendDist` in `tauri.conf.json` zeigt auf `../ui`), `src-tauri/icons/` (aus `cargo tauri icon` mit einfachem Symbol)
- Modify: `.gitignore` (`src-tauri/target/`, `src-tauri/gen/`)

**Interfaces:**
- Produces (`logic.rs`):
  - `pub const HEIGHT_MAX: u16 = 6500;`
  - `pub fn centimeters(raw: u16) -> String`
  - `pub fn parse_sample(data: &[u8]) -> Option<(u16, i16)>` (Höhe, Geschwindigkeit; genau 4 Byte)
  - `pub fn target_bytes(raw: i32) -> [u8; 2]` (auf 0…6500 begrenzt, little-endian)
  - `pub struct Move` mit `pub fn new(target: u16) -> Move` und `pub fn is_finished(&mut self, height: u16, speed: i16) -> bool`
  - `pub struct AutoSwitch` mit `pub sitting: Option<u16>`, `pub standing: Option<u16>`, `pub sit_secs: f64` (2700), `pub stand_secs: f64` (1200), `pub fn update(&mut self, now: f64, height: u16, idle: Option<f64>) -> Option<u16>`, `pub fn postpone(&mut self, now: f64)`, `pub fn move_now(&mut self, now: f64)`, `pub fn warning_ends(&self) -> Option<f64>`, `pub fn can_postpone(&self) -> bool`, `pub fn target_for(&self, height: u16) -> Option<u16>`
  - `pub fn keep_connection(idle: Option<f64>, moving: bool) -> bool`

- [ ] **Step 1:** Tauri-CLI installieren: `cargo install tauri-cli --version "^2" --locked`. Prüfen: `cargo tauri --version` zeigt 2.x.
- [ ] **Step 2: Tests schreiben** in `logic.rs` (`#[cfg(test)]`), alle Fälle aus `Tests.swift` mit denselben Zahlen (Sitzen 1200, Stehen 5000, Aufruf jede Sekunde ab 0, `idle: Some(0.0)` wenn nicht anders angegeben). Namen: `centimeters_range`, `parse_sample_valid`, `parse_sample_short`, `target_bytes_value`, `target_bytes_clamped`, `move_arrives`, `move_obstacle`, `move_stuck_after_20`, `warning_60s_before`, `sitting_switches_after_45min`, `standing_switches_after_20min`, `small_change_ignored`, `big_change_restarts`, `away_restarts`, `gap_restarts`, `postpone_once`, `move_now`, `without_presets_never`. Neu:
  ```rust
  #[test] fn without_idle_never() { let mut a = auto(); assert_eq!(run(&mut a, 0..=9000, 1200, None), None); }
  #[test] fn keep_connection_active() { assert!(keep_connection(Some(10.0), false)); }
  #[test] fn keep_connection_away() { assert!(!keep_connection(Some(300.0), false)); }
  #[test] fn keep_connection_while_moving() { assert!(keep_connection(Some(9999.0), true)); }
  #[test] fn keep_connection_unknown_idle() { assert!(keep_connection(None, false)); }
  ```
- [ ] **Step 3:** `cargo test --manifest-path src-tauri/Cargo.toml` schlägt fehl (Funktionen fehlen).
- [ ] **Step 4:** Logik umsetzen, Algorithmus wie `DeskLogic.swift`. `idle: None` verhält sich wie Abwesenheit (Neustart, kein Ziel).
- [ ] **Step 5:** Tests laufen grün. `cargo tauri dev` startet eine App mit Tray-Symbol.
- [ ] **Step 6:** Commit „Rust: Gerüst und Fahrlogik mit Tests“.

### Task 2: Einstellungen und Sprache

**Files:** Create `src-tauri/src/settings.rs`, `src-tauri/src/i18n.rs`

**Interfaces:**
- Produces: `#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)] pub struct Settings { pub sitting: Option<u16>, pub standing: Option<u16>, pub auto: bool, pub sit_minutes: u32, pub stand_minutes: u32 }` mit `Default` (None, None, true, 45, 20). `pub fn load(path: &Path) -> Settings`, `pub fn save(path: &Path, s: &Settings) -> std::io::Result<()>`, `pub fn default_path() -> PathBuf` (`dirs`-Konfigordner + `DeskShift/settings.json`). `pub fn t(key: &str) -> &'static str` und `pub fn all() -> HashMap<&'static str, &'static str>` (Sprache einmal per `sys-locale` bestimmt: beginnt mit `de` → Deutsch, sonst Englisch). Die Schlüssel sind die englischen Texte.
- [ ] **Step 1: Tests:** `roundtrip` (speichern/laden gleich), `missing_file_gives_defaults`, `corrupt_file_gives_defaults` (Datei `{nonsense`), `minutes_clamped` (geladen 0 → 5, 999 → 180 bzw. 120), `every_key_has_german` (jede deutsche Übersetzung nicht leer und für alle Schlüssel vorhanden).
- [ ] **Step 2:** Rot, dann umsetzen, dann grün.
- [ ] **Step 3:** Commit „Rust: Einstellungen und Sprache“.

### Task 3: Bluetooth-Verbindung

**Files:** Create `src-tauri/src/desk.rs`

**Interfaces:**
- Consumes: `logic::{parse_sample, target_bytes, Move}`
- Produces: `pub enum Status { Starting, Searching, Connecting, Connected, Paused, BluetoothOff, Unauthorized, PairingNeeded, Disconnected }` mit `pub fn label(&self) -> &'static str` (englischer Schlüssel für `i18n::t`). `#[derive(Clone)] pub struct DeskState { pub height: Option<u16>, pub status: Status, pub moving: bool }`. `pub enum Command { MoveTo(u16), Nudge { up: bool }, Stop, Reconnect, Pause, Resume }`. `pub struct Desk { pub commands: tokio::sync::mpsc::Sender<Command>, pub state: tokio::sync::watch::Receiver<DeskState> }` und `pub fn spawn() -> Desk` (Task auf `tauri::async_runtime`).
- [ ] **Step 1:** Umsetzen nach Protokoll im Design und Ablauf wie `Desk.swift`: Scan mit Dienst `0001` und eigener Nachfilterung (BlueZ filtert global), erster Fund, verbinden, Dienste entdecken, `0021` abonnieren und lesen, DPG-Aufwecken falls `0011` existiert. Bei Trennung nach 2 s neu suchen, außer pausiert. `MoveTo`: Aufwecken, Stopp, dann alle 100 ms Ziel schreiben und Höhe lesen, `Move::is_finished` entscheidet, 30 s Obergrenze, danach Stopp (`FF 00` an `0002`, `01 80` an `0031`). `Nudge`: genau ein Befehl `47 00`/`46 00`. `Pause`: Stopp, trennen, Status `Paused`. Schreibart: mit Antwort, wenn die Eigenschaft `WRITE` hat.
- [ ] **Step 2: Prüfen am Mac:** Ein Testkommando in `main.rs` gibt den Zustand ins Log aus. `cargo tauri dev` zeigt „Connected“ und eine plausible Höhe. Mit ausgeschaltetem Bluetooth: Status `BluetoothOff`, kein Absturz, nach Einschalten verbunden.
- [ ] **Step 3:** Commit „Rust: Bluetooth-Verbindung“.

### Task 4: Tray und Panel

**Files:** Modify `src-tauri/src/main.rs`, `src-tauri/tauri.conf.json`; Create `ui/index.html`, `ui/panel.js`, `ui/style.css`

**Interfaces:**
- Consumes: `Desk`, `Settings`, `i18n`
- Produces Tauri-Befehle: `get_state() -> UiState`, `strings() -> HashMap<String,String>`, `move_to_preset(which: String)` (`"sit"`/`"stand"`), `nudge(up: bool)`, `move_by(delta: i32)` (aktuelle Höhe + delta, begrenzt), `stop()`, `reconnect()`, `save_preset(which: String)`, `set_auto(enabled: bool, sit_minutes: u32, stand_minutes: u32)`, `quit()`. Ereignis `state` mit `UiState { height: Option<String>, status: String, ready: bool, sitting: Option<String>, standing: Option<String>, auto: bool, sit_minutes: u32, stand_minutes: u32, notice: Option<String>, countdown: Option<u32> }`.
- [ ] **Step 1:** Panel-Fenster `panel` (unsichtbar, ohne Rahmen, 260 px breit) mit dem Aufbau aus `App.swift`. Klick auf das Tray-Symbol öffnet es am Symbol (`tauri-plugin-positioner`, `TrayCenter`), Fokusverlust versteckt es und schickt `stop`.
- [ ] **Step 2:** Hoch/Runter in `panel.js`: bei `pointerdown` sofort `nudge` und dann alle 300 ms, Ende bei `pointerup`, `pointercancel`, `pointerleave` und `window blur`, danach `stop`. Für Tastatur und Screenreader verschiebt eine Aktivierung per Enter/Leertaste um 1 cm (`move_by(±100)`).
- [ ] **Step 3:** Tray-Anzeige: macOS `set_title("↕ 74 cm")` bzw. Countdown `"↕ 0:59"`. Windows und Linux: Tooltip mit demselben Text, Linux zusätzlich `set_title`.
- [ ] **Step 4: Prüfen am Mac:** Prüfliste Punkte 1–5 aus dem Design. Halten und Loslassen außerhalb des Knopfs stoppt.
- [ ] **Step 5:** Commit „Rust: Tray und Panel“.

### Task 5: Controller, Leerlauf, Verbindung teilen

**Files:** Create `src-tauri/src/controller.rs`, `src-tauri/src/idle.rs`; Modify `main.rs`

**Interfaces:**
- Consumes: `AutoSwitch`, `keep_connection`, `Desk`, `Settings`, `warning::{show, update, hide}` (Task 6, bis dahin Stub, der nur loggt)
- Produces: `pub fn idle_seconds() -> Option<f64>`. `pub fn start(app: AppHandle)` startet die Sekunden-Schleife.
- [ ] **Step 1:** `idle_seconds`: macOS `CGEventSourceSecondsSinceLastEventType(combinedSessionState, kCGAnyInputEventType)`, Windows `GetLastInputInfo` gegen `GetTickCount`, Linux D-Bus `org.freedesktop.ScreenSaver` `/org/freedesktop/ScreenSaver` `GetSessionIdleTime`. Auf Kubuntu prüfen, ob die Antwort Sekunden oder Millisekunden sind, und entsprechend umrechnen. Fehler → `None`.
- [ ] **Step 2:** Schleife jede Sekunde: Einstellungen in `AutoSwitch` übernehmen. `keep_connection` falsch → `Pause`, sonst `Resume` falls pausiert. Bei automatischem Wechsel an und `Connected`: `update(now, height, idle)`, Ziel → `MoveTo`. Warnung zeigen, aktualisieren oder ausblenden nach `warning_ends()`. `notice` setzen, wenn automatischer Wechsel an, aber `idle_seconds()` `None` liefert. Zustand als `state`-Ereignis senden.
- [ ] **Step 3: Prüfen am Mac:** Sitzzeit 5 min, Warnung kommt nach 4 min (Log), Abwesenheit > 3 min verhindert Fahrt, nach 5 min Leerlauf Status „Paused“ und der Tisch ist für die Swift-App frei.
- [ ] **Step 4:** Commit „Rust: automatischer Wechsel und Verbindungsfreigabe“.

### Task 6: Vorwarnung je System

**Files:** Create `src-tauri/src/warning.rs`, `ui/warning.html`; Modify `tauri.conf.json`

**Interfaces:**
- Produces: `pub fn show(app: &AppHandle, text: &str, can_postpone: bool)`, `pub fn update(app: &AppHandle, text: &str, can_postpone: bool)`, `pub fn hide(app: &AppHandle)`. Knopfaktionen rufen die Befehle `move_now()` und `postpone()` (neu in `main.rs`, rufen `AutoSwitch::move_now/postpone`).
- [ ] **Step 1: macOS:** Fenster `warning` mit `tauri-nspanel` in ein nicht aktivierendes Panel umwandeln, Ebene Statusleiste, auf allen Spaces und über Vollbild, oben rechts mit 16 px Abstand. Ein Klick muss ohne vorherigen Fokus wirken.
- [ ] **Step 2: Windows:** dasselbe Fenster mit `WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW`, Anzeige mit `SW_SHOWNOACTIVATE`.
- [ ] **Step 3: Linux:** `org.freedesktop.Notifications.Notify` mit Aktionen `move-now`/`move-later`, Hinweis `urgency` = 2, `replaces_id` für Aktualisierungen höchstens alle 10 s. `ActionInvoked` abonnieren, `CloseNotification` beim Ausblenden.
- [ ] **Step 4: Prüfen am Mac:** Prüfliste Punkte 6–8, auch über einer Keynote-Präsentation im Vollbild.
- [ ] **Step 5:** Commit „Rust: Vorwarnung je System“.

### Task 7: Test-Builds für alle drei Systeme

**Files:** Create `.github/workflows/ci.yml`

- [ ] **Step 1:** Bei jedem Push auf `rust-rewrite` und bei Pull Requests: Matrix `macos-15`, `windows-latest`, `ubuntu-24.04`. Unter Ubuntu vorher `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libdbus-1-dev pkg-config` installieren. Dann `cargo test` und `cargo tauri build` (macOS `.app`, Windows `.msi`, Linux `.deb`, unsigniert). Ergebnisse mit `actions/upload-artifact` als `DeskShift-<os>` hochladen.
- [ ] **Step 2:** Pushen, Lauf grün, drei Artefakte vorhanden.
- [ ] **Step 3: Prüfen durch den Besitzer:** Windows-PC und Kubuntu, Prüfliste 1–9. Gefundene Fehler als neue Schritte in Task 3–6 beheben.
- [ ] **Step 4:** Commit „CI: Tests und Test-Builds für macOS, Windows, Linux“.

### Task 8: Release 2.0 und Ablösung der Swift-App

Erst beginnen, wenn die Prüfliste auf allen drei Rechnern bestanden ist.

**Files:** Modify `.github/workflows/release.yml`, `README.md`, `README.de.md`; Delete `App.swift`, `AutoSwitch.swift`, `Desk.swift`, `DeskLogic.swift`, `Tests.swift`, `Info.plist`, `build.sh`, `en.lproj/`, `de.lproj/`

- [ ] **Step 1:** `release.yml` als Matrix wie `ci.yml`. macOS signiert und notarisiert über Tauris Umgebungsvariablen, gefüllt aus den vorhandenen Secrets: `APPLE_CERTIFICATE` ← `DEVELOPER_ID_P12`, `APPLE_CERTIFICATE_PASSWORD` ← `DEVELOPER_ID_P12_PASSWORD`, `APPLE_SIGNING_IDENTITY` per Fingerabdruck wie heute, `APPLE_API_KEY`/`APPLE_API_ISSUER`/`APPLE_API_KEY_PATH` aus `NOTARY_*`. Alle Pakete an ein Release hängen.
- [ ] **Step 2:** README beider Sprachen: Installation je System inklusive Kopplung über die Systemeinstellungen (Windows, Linux) und SmartScreen-Hinweis, Selbstbauen mit `cargo tauri build`.
- [ ] **Step 3:** Swift-Dateien löschen, Pull Request `rust-rewrite` → `main`. Nach dem Merge Tag `v2.0.0`.
