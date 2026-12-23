# DeskShift

**English** · [Deutsch](README.de.md)

**Your standing desk moves by itself, so you really do switch between sitting and standing.** DeskShift controls the **IKEA IDÅSEN** (and probably other Linak Bluetooth desks) from the menu bar or tray on macOS, Windows and Linux (KDE).

[**Download the latest version**](https://github.com/fbnystn/DeskShift/releases/latest) · free and open source

<img src="docs/panel.png" width="260" alt="The DeskShift panel under its menu bar icon on macOS, in dark mode">

- **Switches for you:** after 45 min of sitting or 20 min of standing, the desk moves to the other position. You can change both times.
- **Never by surprise:** a notification appears 60 s before. Move now, or postpone it, by 10 min or as long and as often as you like.
- **Notices when you are away:** without recent keyboard or mouse input, the desk stays where it is.
- **One click to your height:** save a sitting and a standing position on the computer or in the desk itself, or hold “Up” and “Down”.
- **Private:** no account, and no data about you or the desk is sent.

Written in Rust with Tauri. The app speaks English and German.

## Install
Download the package for your system from [Releases](https://github.com/fbnystn/DeskShift/releases/latest).

- **macOS** (Apple silicon, macOS 14 or later): unzip `DeskShift-…-macOS.zip` and move `DeskShift.app` to Applications. The app is signed and notarized by Apple.
- **Windows** (64-bit): run `DeskShift-…-Windows-x64.msi`. The installer is not signed, so SmartScreen warns on the first start: choose “More info” → “Run anyway”.
- **Linux** (Debian, Ubuntu, Kubuntu): `sudo apt install ./DeskShift-…-Linux-amd64.deb`. Tested desktop: KDE Plasma.

Tested with a real desk on macOS, Windows and Linux (Kubuntu, KDE Plasma on Wayland).

## Connect the desk
The first time, hold the Bluetooth button on the desk's control panel until it blinks. On Windows and Linux, pair the desk once in the system's Bluetooth settings first. DeskShift remembers the desk and finds it again by itself from then on. “Forget desk” in the panel makes it look for a desk in pairing mode again.

The desk accepts only one Bluetooth connection at a time. DeskShift lets go of it after 5 minutes without keyboard or mouse input, so another computer can connect, and reconnects when you are back.

## Usage
Click the tray or menu bar icon to open the panel.

- **Positions:** Click “Sit” or “Stand” to move there. Type a height in cm next to it, or use the icon to save the current height. Press and hold “Up” and “Down”.
- **Positions in the desk:** With “Save positions: Desk”, DeskShift uses the positions saved in the desk itself (three on the IDÅSEN), so all your computers share them. The desk stores no names: the lowest position is sitting, the highest is standing. Nothing in the desk is overwritten until you save a height or confirm it: if the heights differ, the panel shows both and asks whether to overwrite or keep the ones in the desk. The option appears once a desk that supports it is connected.
- **Automatic switching:** If the height changes by less than 20 cm for 45 min (sitting) or 20 min (standing), the desk moves to the other position. A notification appears 60 s before (15 to 120 s, set under “Notify before” in the panel); click it to open the panel with “Move now” and “Move later”. That postpones the move once by 10 min; “Postpone by” (1 to 480 min) and “Postpone as often as you like” in the panel change this. The desk only moves if the keyboard or mouse was used in the last 3 min; while nobody is at the computer the time keeps running, so a call without typing does not start it over. On KDE the notification has both buttons itself.
- **Note for presentations:** macOS hides notifications while the screen is shared or mirrored. To see the warning anyway, turn on “Allow notifications when mirroring or sharing the display” in System Settings → Notifications.
- **Start at login:** The first time you open the panel, DeskShift asks whether it may start by itself when you log in. It stays off unless you say yes; “Start at login” in the panel changes it later.
- **Updates:** Once a day DeskShift asks GitHub for the latest release (no data about you or the desk is sent). If there is a newer version, a notification appears; click it to open the download page. The panel also shows a button for it. Nothing is installed automatically.

## Safety
Targets are limited to the range of the desk, about 62–127 cm. The height shown starts from the lowest height the desk itself reports. If the desk hits an obstacle, it backs off, the move is aborted and the panel says so; after an automatic move a notification appears as well. Without ongoing commands it stops by itself. Still: keep the path clear, use at your own risk.

## Build it yourself
Needs [Rust](https://rustup.rs) and the Tauri CLI (`cargo install tauri-cli --version "^2" --locked`), on Linux also `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libdbus-1-dev`.

```bash
cargo test --manifest-path src-tauri/Cargo.toml
cd src-tauri && cargo tauri build
```

## Contribute
Bug reports, ideas and pull requests are welcome, in English or German. [CONTRIBUTING.md](CONTRIBUTING.md) explains how. Please report security problems privately, see [SECURITY.md](SECURITY.md).

## Troubleshooting
Quit DeskShift and start it from a terminal to see what the desk connection does, e.g. `/Applications/DeskShift.app/Contents/MacOS/deskshift` on macOS. Settings are in `settings.json` in the system's config folder (`DeskShift`).

## Thanks
The Bluetooth protocol comes from [newAM/idasen](https://github.com/newAM/idasen) (MIT).

## Legal
MIT license, see [LICENSE](LICENSE). Not an official product: this project is not affiliated with IKEA or Linak. IKEA and IDÅSEN are trademarks of Inter IKEA Systems B.V., Linak is a trademark of LINAK A/S.
