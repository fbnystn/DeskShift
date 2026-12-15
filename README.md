# DeskShift

**English** · [Deutsch](README.de.md)

A macOS menu bar app that controls an **IKEA IDÅSEN** desk (and probably other Linak Bluetooth desks) and makes you switch between sitting and standing regularly. Written in Swift, no third-party libraries. The app speaks English and German.

## Requirements
A Mac with Apple silicon, macOS 14 or later. To build it yourself you also need the developer tools: `xcode-select --install`.

## Install
1. Download the latest `DeskShift-….zip` from [Releases](https://github.com/fbnystn/DeskShift/releases/latest), unzip it and move `DeskShift.app` to Applications. The app is signed and notarized by Apple.
2. Open it, allow Bluetooth, hold the Bluetooth button on the desk's control panel and confirm the pairing.

## Build it yourself
`sh build.sh` tests the logic and builds `build/DeskShift.app`, signed ad hoc for your own Mac.

## Publish a new version
Push a tag such as `v1.1`. The workflow `.github/workflows/release.yml` builds, signs with the Developer ID, notarizes and creates a release. It needs these repository secrets: `DEVELOPER_ID_P12` (certificate as Base64), `DEVELOPER_ID_P12_PASSWORD`, `NOTARY_KEY_P8` (App Store Connect API key), `NOTARY_KEY_ID`, `NOTARY_ISSUER_ID`.

## Usage
- **Positions:** Click “Sit” or “Stand” to move there. The icon next to it saves the current height. Press and hold “Up” and “Down”.
- **Automatic switching:** If the height changes by less than 20 cm for 45 min (sitting) or 20 min (standing), the desk moves to the other position. A silent warning appears at the top right 60 s before; you can choose “Move later” (10 min) once. The desk only moves if the mouse or keyboard was used in the last 3 min. Times and the on/off switch are in the menu.
- **One connection only:** The desk accepts only one Bluetooth connection at a time.

## Safety
Targets are limited to 62–127 cm. If the desk backs off from an obstacle, the move is aborted. Without ongoing commands it stops by itself. Still: keep the path clear, use at your own risk.

## Troubleshooting
`/usr/bin/log show --last 10m --predicate 'subsystem == "io.github.fbnystn.deskshift"'`

## Thanks
The Bluetooth protocol comes from [newAM/idasen](https://github.com/newAM/idasen) (MIT).

## Legal
MIT license, see [LICENSE](LICENSE). Not an official product: this project is not affiliated with IKEA or Linak. IKEA and IDÅSEN are trademarks of Inter IKEA Systems B.V., Linak is a trademark of LINAK A/S.
