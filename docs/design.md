# DeskShift cross-platform (Rust + Tauri)

## Why
DeskShift should run on all three computers where the owner works at the IDÅSEN: a Mac (Apple silicon), a Windows PC and Kubuntu Linux (KDE Plasma on Wayland). The Swift app only runs on the Mac. A single Rust codebase with Tauri was chosen so every change is made only once.

## Goals
- **Feature parity with Swift app 1.1 on all three systems**, details under “Behavior” below.
- **Sharing the connection:** The desk accepts only one Bluetooth connection. When DeskShift runs on several computers, a computer nobody is using must not block the desk.
- **Releases for all three systems** from a version tag in GitHub Actions, as before.

## Non-goals
- **Hardware:** Intel Macs, Windows on ARM, Linux desktops other than KDE Plasma. They may work; only the ones named are tested and supported.
- **Several desks:** No selection dialog; the first desk found is used.
- **Extra features:** Statistics, sounds, calendar integration.
- **Migrating settings** from the Swift app. The two heights are saved once more.

## Anti-goals (would be a failure)
- The desk moves while nobody is at the computer, including when presence cannot be determined.
- The warning can be postponed more than once, unless the user turned that on (setting added 2026-12-23, off by default).
- The warning steals the keyboard focus.
- After the switch, something the Swift app could do is missing on the Mac.
- A computer holds the connection although nobody works there, and the others cannot reach the desk.

## Behavior (taken over from the Swift app unchanged)
- **Menu:** current height in cm, status with “Reconnect” when not connected, “Sit” and “Stand” (click moves there; next to each a field in cm from 62 to 127 and an icon that saves the current height), “Up” and “Down” to press and hold, “Stop”, an “Automatic switching” toggle, minutes for sitting (5–180, step 5, default 45) and standing (5–120, step 5, default 20), a hint if heights are missing, “Quit”.
- **Automatic switching:** The timer restarts only on a height change of ≥ 20 cm. The target is the other saved position (the nearer height decides). A silent 60 s warning with “Move now” and “Move later”. “Move later” postpones once by 10 min, then only “Move now”. Moves only if the last input was < 3 min ago. Being away, or a gap of > 10 s between two checks (sleep, lost connection), resets the timer. Inactive without both heights.
- **Safety:** Targets only 62–127 cm (raw 0–6500). Moving to a target: send the target every 0.1 s; abort if the desk moves > 5 mm away from the closest point so far (obstacle); finish after 3 standstill samples at the target or 20 away from it; hard limit 30 s. Up/Down: a command every 0.4 s while held, stop on release, on losing the pointer and when the panel closes.
- **Language:** English and German by system language, otherwise English. Texts as in `de.lproj/Localizable.strings`.
- **Storage:** Settings as a small JSON file in the system's usual config folder.

## New: sharing the connection (Claude's proposal, open to correction)
- **Release:** After 5 min without mouse or keyboard input, DeskShift disconnects unless a move is running.
- **Take back:** On the next input the app searches and connects again. Until then it shows “Paused while you are away”.
- **If the desk is taken**, the app does not find it and keeps showing “Looking for desk …”. It cannot tell more than that.

## Bluetooth protocol (as in the Swift app)
UUID pattern `99FAxxxx-338A-1024-8A49-009C0215F78A`. Scan for service `0001`. Commands to `0002`: up `47 00`, down `46 00`, stop `FF 00`, wake `FE 00`. Height and speed from `0021` (4 bytes, little-endian, height in 0.1 mm above 62 cm, signed speed), with notifications. Target height to `0031` (2 bytes), cancel there with `01 80`. Before moving to a target: wake, then stop. Write without response where the desk allows it (tested on the IDÅSEN: `0002` and `0031` allow it); with responses, the macOS backend holds back the height notifications and the display lags. Do not read actively during a move, because `btleplug` on macOS mixes up read replies and notifications. The desk only reports changes; 0.3 s without a report means standstill. If `0011` exists, read the user id with `7F 86 00` after connecting; only if its first byte is not 1, write it back with `7F 86 80` and that byte set to 1. (Until 2.3.2 a fixed id was written, which probably cleared the desk's saved positions.)

## Approaches
- **Rust + Tauri, one codebase (chosen):** keeps every feature including press-and-hold; web UI for the panel and the warning; a little platform code per system.
- **Rust with a native tray menu only:** rejected because press-and-hold would be lost and the warning would disappear on the Mac while screen sharing.
- **Keep Swift, Rust only for Windows and Linux:** rejected because of double maintenance.
- **Go + Wails:** equivalent, but weaker Bluetooth support on Windows and no example like [trayasen](https://github.com/golota60/trayasen).

## Decided implementation
- **Stack:** Tauri 2, stable Rust, `btleplug` for Bluetooth. UI in plain HTML/CSS/JavaScript without a framework and without an npm build. The Tauri CLI comes from `cargo`.
- **Movement logic:** `AutoSwitch` and `Move` are ported 1:1 from `DeskLogic.swift` to Rust, with all tests from `Tests.swift` as Rust unit tests.
- **Height display:** On the Mac, height and countdown are text in the menu bar. Windows tray icons cannot show text, so they go into the tooltip. On KDE they go into the tooltip and, if possible, the icon's title.
- **Panel:** A click on the icon opens a small window with the menu next to the icon. It closes when it loses focus.
- **Presence:** Mac via `CGEventSourceSecondsSinceLastEventType`, Windows via `GetLastInputInfo`, KDE via D-Bus `org.freedesktop.ScreenSaver.GetSessionIdleTime`. If it cannot be determined, automatic switching is off and the menu says so.
- **Warning:**
  - **Mac and Windows:** a system notification via `tauri-plugin-notification`. Decided by the owner after the first Mac test, instead of a window of its own. A click opens the panel, which shows the countdown, “Move now” and “Move later” during the warning. Accepted trade-off: macOS hides notifications by default while the screen is shared or mirrored; the system setting “Allow notifications when mirroring or sharing the display” changes that.
  - **KDE/Wayland:** a notification via `org.freedesktop.Notifications` with “critical” urgency and the actions “Move now”/“Move later”. The countdown is updated through `replaces_id`, every 10 s and then each of the last 5 s.
- **Pairing:** The Mac pairs automatically on first access. On Windows and Linux, the desk is paired once in the system's Bluetooth settings (the README explains it).
- **Releases:** A new version in `Cargo.toml` on `main` is tagged once CI has passed there. The `v2.*` tag builds in a matrix:
  - **Mac:** `.app` as a ZIP, signed and notarized with the existing secrets.
  - **Windows:** `.msi` installer, unsigned. Decided by the owner: SmartScreen warns on the first start; signing can be added later.
  - **Linux:** `.deb` for Kubuntu.

  Tests run on every push on all three systems.
- **Repo:** The work happens on branch `rust-rewrite`. The Swift app stays on `main` until the Rust version passes the checklist below on all three computers. Then the Swift files are removed and version 2.0 is released.
- **Identity:** Bundle ID and program name stay `io.github.fbnystn.deskshift` and `DeskShift`.

## Positions saved in the desk (added 2026-12-23)
- Requests go to `0011` and are answered there as notifications. `7F 80 00` reads the capabilities (the low 3 bits of the first data byte are the number of slots, 3 on the IDÅSEN). `7F 89+slot 00` reads a slot: `01 05 00 …` is empty, `01 07 01`, height (2 bytes, as in `0021`) and 4 more bytes is set. `7F 89+slot 80 01`, height, `00 00 00 00` writes it. Tested on the IDÅSEN; the positions survive a reconnect.
- The desk stores no names. The lowest position is sitting, the highest standing; a single one is sitting below 95 cm. This way every computer agrees without extra data. A height that would be read back differently is refused.
- “Computer” stays the default. Switching copies nothing, but asks once if the heights differ, showing both; an empty desk is always offered this computer's heights; the heights of the computer are kept but never used for a desk whose positions are unread.

## Base height (added 2026-12-23)
`7F 81 00` reads the height of the lowest position: `01 03 01` and 2 bytes in 0.1 mm, 62.5 cm on the IDÅSEN. Raw heights above it stay the unit for saving and moving, so only the numbers shown depend on it. Without a usable reply 62 cm is assumed. It is never written.

## Errors from the desk (added 2026-12-23)
`0003` notifies `01 00 3B` when the desk meets something, going down or up, seen six times on one IDÅSEN. The desk then backs off 1 to 4 cm by itself and sends an empty value within 2 s. An error ends the move without a stop, so the desk can finish backing off, and a held button does nothing until it is released. Other codes are shown as they are. The check for a desk that backs off without an error stays.

## Checklist at the real desk (per system)
1. Connect.
2. Height is correct.
3. Up and Down stop, also when released outside the button.
4. Save and move to sit/stand.
5. Stop during a move.
6. The warning appears as a notification; a click opens the panel with the countdown and both buttons.
7. “Move later” works once.
8. Being away prevents the move.
9. After 5 min idle, the desk is free for another computer.

## Claude's decisions (open to correction)
- 5 min idle before releasing: longer than the 3 min presence limit, so a short break does not cost the connection.
- Presence cannot be determined → automatic switching off, rather than moving when in doubt.
- Package formats `.msi` and `.deb`: the usual formats for Windows and Kubuntu; Tauri builds both directly.
- UI without a framework: the panel has about a dozen controls; a framework would be more code than the app.
- Test builds: every push to `rust-rewrite` produces test packages for all three systems as downloads in the Actions run, so the owner can check them on their computers.

## Left to the implementer
Split into modules and files, choice of helper crates (e.g. `zbus`, `windows`, `objc2`, `tauri-plugin-positioner`), look of the panel and the warning, settings file format, icons.

## Changes after this design (2.0.0 – 2.0.1)
- **Paired desk:** A paired Linak desk leaves the Linak service out of its advertisement, so DeskShift remembers the desk's id after the first connection and finds it by id; “Forget desk” in the panel drops it.
- **Typed heights** and **standing above sitting** in the panel, with small icons.
- **Linux tray:** Tauri's `linux-ksni` backend reports left clicks with their position; the panel window runs through XWayland (`GDK_BACKEND=x11`) so it can open next to the icon.
- **KDE idle time:** KWin on Wayland answers `GetSessionIdleTime` with `NotSupported`, so idle time comes from the Wayland protocol `ext-idle-notify`; D-Bus stays as the fallback for X11.

## Changes in 2.4.0
- **Postponing:** “Postpone by” (1–480 min, default 10) sets how long “Move later” waits. With “Postpone as often as you like” (off by default) the same move can be postponed again and again.
- **Updates:** A newer release is announced with a system notification, once per version while the app runs. A click opens the download page; the button in the panel stays.
- **Positions in the desk** and the **user id** that is no longer overwritten: see “Positions saved in the desk” and “Bluetooth protocol”.
