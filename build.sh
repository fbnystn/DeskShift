#!/bin/sh
# Testet die Fahrlogik und baut DeskShift.app
set -e
cd "$(dirname "$0")"
mkdir -p build
swiftc -parse-as-library DeskLogic.swift Tests.swift -o build/tests
build/tests
app=build/DeskShift.app
mkdir -p "$app/Contents/MacOS"
cp Info.plist "$app/Contents/"
mkdir -p "$app/Contents/Resources"
cp -R en.lproj de.lproj "$app/Contents/Resources/"
swiftc -O -parse-as-library -target arm64-apple-macos14.0 DeskLogic.swift Desk.swift AutoSwitch.swift App.swift -o "$app/Contents/MacOS/DeskShift"
codesign --force --sign - "$app"
echo "Fertig: $app"
