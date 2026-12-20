# DeskShift

**English** · [Deutsch](README.de.md)

A tray and menu bar app for macOS, Windows and Linux (KDE) that controls an **IKEA IDÅSEN** desk (and probably other Linak Bluetooth desks) and makes you switch between sitting and standing regularly. Written in Rust with Tauri. The app speaks English and German. DeskShift is free and open source under the MIT license.

<img src="docs/panel.png" width="260" alt="The DeskShift panel under its menu bar icon on macOS, in dark mode">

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
- **Automatic switching:** If the height changes by less than 20 cm for 45 min (sitting) or 20 min (standing), the desk moves to the other position. A notification appears 60 s before (15 to 120 s, set under “Notify before” in the panel); click it to open the panel with “Move now” and “Move later” (10 min, once). The desk only moves if the keyboard or mouse was used in the last 3 min; while nobody is at the computer the time keeps running, so a call without typing does not start it over. On KDE the notification has both buttons itself.
- **Note for presentations:** macOS hides notifications while the screen is shared or mirrored. To see the warning anyway, turn on “Allow notifications when mirroring or sharing the display” in System Settings → Notifications.
- **Start at login:** The first time you open the panel, DeskShift asks whether it may start by itself when you log in. It stays off unless you say yes; “Start at login” in the panel changes it later.
- **Updates:** Once a day DeskShift asks GitHub for the latest release (no data about you or the desk is sent). If there is a newer version, the panel shows a button that opens the download page. Nothing is installed automatically.

## Safety
Targets are limited to 62–127 cm. If the desk backs off from an obstacle, the move is aborted. Without ongoing commands it stops by itself. Still: keep the path clear, use at your own risk.

## Build it yourself
Needs [Rust](https://rustup.rs) and the Tauri CLI (`cargo install tauri-cli --version "^2" --locked`), on Linux also `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libdbus-1-dev`.

```bash
cargo test --manifest-path src-tauri/Cargo.toml
cd src-tauri && cargo tauri build
```

## Contribute
Bug reports, ideas and pull requests are welcome, in English or German.

- **Bugs and ideas:** Open an [issue](https://github.com/fbnystn/DeskShift/issues). For a bug, please add your system, the DeskShift version (at the bottom of the panel), the desk model and, for connection problems, the terminal output (see [Troubleshooting](#troubleshooting)).
- **Security problems:** Please do not open a public issue, [report them privately](https://github.com/fbnystn/DeskShift/security/advisories/new).
- **Pull requests:** Fork the repository, make the change on a branch and open a pull request against `main`. For anything bigger, open an issue first. The tests and builds for all three systems have to pass; for a fork they start once the maintainer has approved them.
- **Good to know:** New logic needs a test in the same file. Texts in the app go into `src-tauri/src/i18n.rs` in both languages, and changes to this page also into `README.de.md`. Say in the pull request whether you tried it with a real desk, and on which system.
- **Out of scope:** Statistics, sounds, calendar integration and postponing a switch more than once are left out on purpose, see the [design](docs/superpowers/specs/2026-12-16-cross-platform-design.md).

## Publish a new version
For the maintainer. Set `version` in `src-tauri/Cargo.toml` with a pull request. After the merge, push the matching tag, such as `v2.1.0`. Version tags cannot be moved or deleted afterwards. The workflow `.github/workflows/release.yml` builds all three systems, signs and notarizes the macOS app and creates a release. It needs these repository secrets: `DEVELOPER_ID_P12` (certificate as Base64), `DEVELOPER_ID_P12_PASSWORD`, `NOTARY_KEY_P8` (App Store Connect API key), `NOTARY_KEY_ID`, `NOTARY_ISSUER_ID`.

## Troubleshooting
Quit DeskShift and start it from a terminal to see what the desk connection does, e.g. `/Applications/DeskShift.app/Contents/MacOS/deskshift` on macOS. Settings are in `settings.json` in the system's config folder (`DeskShift`).

## Thanks
The Bluetooth protocol comes from [newAM/idasen](https://github.com/newAM/idasen) (MIT).

## Legal
MIT license, see [LICENSE](LICENSE). Not an official product: this project is not affiliated with IKEA or Linak. IKEA and IDÅSEN are trademarks of Inter IKEA Systems B.V., Linak is a trademark of LINAK A/S.
