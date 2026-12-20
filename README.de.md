# DeskShift

[English](README.md) · **Deutsch**

Tray- und Menüleisten-App für macOS, Windows und Linux (KDE), die einen **IKEA IDÅSEN** (und vermutlich andere Linak-Bluetooth-Tische) steuert und dich regelmäßig zwischen Sitzen und Stehen wechseln lässt. In Rust mit Tauri. Die App spricht Englisch und Deutsch. DeskShift ist kostenlos und Open Source unter der MIT-Lizenz.

<img src="docs/panel.png" width="260" alt="Das DeskShift-Panel unter seinem Symbol in der macOS-Menüleiste, im dunklen Modus">

## Installieren
Lade das Paket für dein System unter [Releases](https://github.com/fbnystn/DeskShift/releases/latest).

- **macOS** (Apple-Chip, macOS 14 oder neuer): `DeskShift-…-macOS.zip` entpacken und `DeskShift.app` in „Programme“ ziehen. Die App ist signiert und von Apple notarisiert.
- **Windows** (64 Bit): `DeskShift-…-Windows-x64.msi` ausführen. Der Installer ist nicht signiert, SmartScreen warnt beim ersten Start: „Weitere Informationen“ → „Trotzdem ausführen“.
- **Linux** (Debian, Ubuntu, Kubuntu): `sudo apt install ./DeskShift-…-Linux-amd64.deb`. Getestete Oberfläche: KDE Plasma.

Mit einem echten Tisch getestet auf macOS, Windows und Linux (Kubuntu, KDE Plasma unter Wayland).

## Tisch verbinden
Beim ersten Mal die Bluetooth-Taste am Bedienteil gedrückt halten, bis sie blinkt. Unter Windows und Linux den Tisch vorher einmal in den Bluetooth-Einstellungen des Systems koppeln. DeskShift merkt sich den Tisch und findet ihn danach von selbst. „Tisch entkoppeln“ im Panel lässt die App wieder nach einem Tisch im Kopplungsmodus suchen.

Der Tisch nimmt nur eine Bluetooth-Verbindung gleichzeitig an. DeskShift gibt ihn nach 5 Minuten ohne Tastatur- oder Mauseingabe frei, damit sich ein anderer Rechner verbinden kann, und verbindet sich wieder, wenn du zurück bist.

## Bedienen
Ein Klick auf das Symbol in Tray oder Menüleiste öffnet das Panel.

- **Positionen:** „Sitzen“ oder „Stehen“ anklicken, um dorthin zu fahren. Daneben eine Höhe in cm eintippen oder mit dem Symbol die aktuelle Höhe speichern. „Hoch“ und „Runter“ gedrückt halten.
- **Automatischer Wechsel:** Ändert sich die Höhe 45 min (Sitzen) bzw. 20 min (Stehen) um weniger als 20 cm, fährt der Tisch auf die andere Position. 60 s vorher (15 bis 120 s, im Panel unter „Vorwarnung“ einstellbar) erscheint eine Mitteilung. Ein Klick darauf öffnet das Panel mit „Jetzt fahren“ und „Später verstellen“ (10 min, einmal). Der Tisch fährt nur, wenn Tastatur oder Maus in den letzten 3 min benutzt wurden; die Zeit läuft währenddessen weiter, ein Call ohne Tippen setzt sie also nicht zurück. Unter KDE hat die Mitteilung beide Knöpfe direkt.
- **Hinweis für Präsentationen:** macOS blendet Mitteilungen beim Teilen oder Spiegeln des Bildschirms aus. Um die Vorwarnung trotzdem zu sehen, in den Systemeinstellungen unter „Mitteilungen“ „Mitteilungen bei Bildschirmspiegelung oder -freigabe erlauben“ einschalten.
- **Autostart:** Beim ersten Öffnen des Panels fragt DeskShift, ob es beim Anmelden von selbst starten darf. Ohne dein Ja bleibt das aus; „Beim Anmelden starten“ im Panel ändert es später.
- **Updates:** Einmal am Tag fragt DeskShift bei GitHub nach der neuesten Version (dabei werden keine Daten über dich oder den Tisch gesendet). Gibt es eine neuere, zeigt das Panel einen Knopf, der die Download-Seite öffnet. Installiert wird nichts automatisch.

## Sicherheit
Ziele nur 62–127 cm. Weicht der Tisch vor einem Hindernis zurück, bricht die Fahrt ab. Ohne laufende Befehle hält er von selbst. Trotzdem gilt: Fahrweg freihalten, Nutzung auf eigene Gefahr.

## Selbst bauen
Braucht [Rust](https://rustup.rs) und die Tauri-CLI (`cargo install tauri-cli --version "^2" --locked`), unter Linux zusätzlich `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libdbus-1-dev`.

```bash
cargo test --manifest-path src-tauri/Cargo.toml
cd src-tauri && cargo tauri build
```

## Mitmachen
Fehlerberichte, Ideen und Pull Requests sind willkommen, auf Deutsch oder Englisch.

- **Fehler und Ideen:** Ein [Issue](https://github.com/fbnystn/DeskShift/issues) eröffnen. Bei Fehlern bitte System, DeskShift-Version (unten im Panel), Tischmodell und bei Verbindungsproblemen die Terminal-Ausgabe angeben (siehe [Fehlersuche](#fehlersuche)).
- **Sicherheitsprobleme:** Bitte kein öffentliches Issue eröffnen, sondern [vertraulich melden](https://github.com/fbnystn/DeskShift/security/advisories/new).
- **Pull Requests:** Das Repository forken, die Änderung auf einem Branch machen und einen Pull Request gegen `main` öffnen. Für Größeres bitte vorher ein Issue eröffnen. Die Tests und Builds für alle drei Systeme müssen durchlaufen; bei einem Fork starten sie erst nach Freigabe durch den Maintainer.
- **Gut zu wissen:** Neue Logik braucht einen Test in derselben Datei. Texte der App gehören in beiden Sprachen in `src-tauri/src/i18n.rs`, Änderungen an dieser Seite auch in `README.md`. Bitte im Pull Request angeben, ob und auf welchem System du mit einem echten Tisch getestet hast.
- **Nicht geplant:** Statistiken, Töne, Kalenderanbindung und mehrfaches Verschieben eines Wechsels fehlen mit Absicht, siehe [Design](docs/superpowers/specs/2026-12-16-cross-platform-design.md) (Englisch).

## Neue Version veröffentlichen
Für den Maintainer. `version` in `src-tauri/Cargo.toml` per Pull Request setzen. Nach dem Merge den passenden Tag wie `v2.1.0` pushen. Versions-Tags lassen sich danach weder verschieben noch löschen. Der Workflow `.github/workflows/release.yml` baut alle drei Systeme, signiert und notarisiert die macOS-App und legt ein Release an. Er braucht diese Repository-Secrets: `DEVELOPER_ID_P12` (Zertifikat als Base64), `DEVELOPER_ID_P12_PASSWORD`, `NOTARY_KEY_P8` (App-Store-Connect-API-Schlüssel), `NOTARY_KEY_ID`, `NOTARY_ISSUER_ID`.

## Fehlersuche
DeskShift beenden und aus einem Terminal starten, um zu sehen, was die Verbindung zum Tisch tut, z. B. unter macOS `/Applications/DeskShift.app/Contents/MacOS/deskshift`. Die Einstellungen liegen in `settings.json` im Konfigurationsordner des Systems (`DeskShift`).

## Danke
Das Bluetooth-Protokoll stammt aus [newAM/idasen](https://github.com/newAM/idasen) (MIT).

## Rechtliches
MIT-Lizenz, siehe [LICENSE](LICENSE). Kein offizielles Produkt: Dieses Projekt steht in keiner Verbindung zu IKEA oder Linak. IKEA und IDÅSEN sind Marken der Inter IKEA Systems B.V., Linak ist eine Marke der LINAK A/S.
