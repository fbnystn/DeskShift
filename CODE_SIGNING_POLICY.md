# Code signing policy

Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org)

Status: signing through the SignPath Foundation is planned but not applied for yet; until it is approved, Windows installers are unsigned.

This policy applies to the Windows installer (`DeskShift-…-Windows-x64.msi`) published under [Releases](https://github.com/fbnystn/DeskShift/releases). The macOS app is signed with the maintainer's own Apple Developer ID and notarized by Apple; the Linux package is not signed.

## How releases are built
- Every release is built from the source code in this repository by the GitHub Actions workflow [`.github/workflows/release.yml`](.github/workflows/release.yml), triggered by a version tag. No binaries are built or signed on a personal computer.
- The workflow, the build scripts and all source files are part of this repository and are open source under the [MIT license](LICENSE).
- Every signing request is approved manually by an approver before the signed installer is published.

## Team roles
- Committers and reviewers: [fbnystn](https://github.com/fbnystn)
- Approvers: [fbnystn](https://github.com/fbnystn)

Changes from anyone else (pull requests) are reviewed by a committer before they are merged. All team members use multi-factor authentication for GitHub and SignPath.

## Privacy
This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it.

DeskShift talks only to the desk over Bluetooth, on the user's request. It has no telemetry, does not connect to the internet and stores its settings only on the user's computer.

## Installation and removal
The Windows installer adds DeskShift to the Start menu and makes no other system changes. It can be removed under Settings → Apps → Installed apps.
