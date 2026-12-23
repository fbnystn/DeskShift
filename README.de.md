# DeskShift

[English](README.md) · **Deutsch**

**Dein Schreibtisch fährt von selbst, damit du wirklich zwischen Sitzen und Stehen wechselst.** DeskShift steuert den **IKEA IDÅSEN** (und vermutlich andere Linak-Bluetooth-Tische) über Menüleiste oder Tray unter macOS, Windows und Linux (KDE).

[**Neueste Version herunterladen**](https://github.com/fbnystn/DeskShift/releases/latest) · kostenlos und Open Source

<img src="docs/panel.png" width="260" alt="Das DeskShift-Panel unter seinem Symbol in der macOS-Menüleiste, im dunklen Modus">

- **Wechselt für dich:** Nach 45 min Sitzen oder 20 min Stehen fährt der Tisch auf die andere Position. Beide Zeiten sind einstellbar.
- **Nie überraschend:** 60 s vorher erscheint eine Mitteilung. Fahr sofort oder verschiebe um 10 min, auf Wunsch auch länger und beliebig oft.
- **Merkt, wenn du weg bist:** Ohne Tastatur- oder Mauseingabe in letzter Zeit bleibt der Tisch stehen.
- **Ein Klick zur richtigen Höhe:** Speichere eine Sitz- und eine Stehposition auf dem Computer oder im Tisch selbst oder halte „Hoch“ und „Runter“ gedrückt.
- **Privat:** kein Konto, und es werden keine Daten über dich oder den Tisch gesendet.

In Rust mit Tauri geschrieben. Die App spricht Englisch und Deutsch.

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
- **Positionen im Tisch:** Mit „Positionen speichern: Tisch“ nutzt DeskShift die Positionen, die im Tisch selbst gespeichert sind (beim IDÅSEN drei). So haben alle deine Computer dieselben. Der Tisch speichert keine Namen: Die niedrigste Position gilt als Sitzen, die höchste als Stehen. Im Tisch wird nichts überschrieben, bis du eine Höhe speicherst oder es bestätigst: Unterscheiden sich die Höhen, zeigt das Panel beide und fragt, ob die im Tisch überschrieben oder behalten werden sollen. Die Auswahl erscheint, sobald ein passender Tisch verbunden ist.
- **Automatischer Wechsel:** Ändert sich die Höhe 45 min (Sitzen) bzw. 20 min (Stehen) um weniger als 20 cm, fährt der Tisch auf die andere Position. 60 s vorher (15 bis 120 s, im Panel unter „Vorwarnung“ einstellbar) erscheint eine Mitteilung. Ein Klick darauf öffnet das Panel mit „Jetzt fahren“ und „Später verstellen“. Das verschiebt die Fahrt einmal um 10 min; „Verschieben um“ (1 bis 480 min) und „Beliebig oft verschieben“ im Panel ändern das. Der Tisch fährt nur, wenn Tastatur oder Maus in den letzten 3 min benutzt wurden; die Zeit läuft währenddessen weiter, ein Call ohne Tippen setzt sie also nicht zurück. Unter KDE hat die Mitteilung beide Knöpfe direkt.
- **Hinweis für Präsentationen:** macOS blendet Mitteilungen beim Teilen oder Spiegeln des Bildschirms aus. Um die Vorwarnung trotzdem zu sehen, in den Systemeinstellungen unter „Mitteilungen“ „Mitteilungen bei Bildschirmspiegelung oder -freigabe erlauben“ einschalten.
- **Autostart:** Beim ersten Öffnen des Panels fragt DeskShift, ob es beim Anmelden von selbst starten darf. Ohne dein Ja bleibt das aus; „Beim Anmelden starten“ im Panel ändert es später.
- **Updates:** Einmal am Tag fragt DeskShift bei GitHub nach der neuesten Version (dabei werden keine Daten über dich oder den Tisch gesendet). Gibt es eine neuere, erscheint eine Mitteilung; ein Klick darauf öffnet die Download-Seite. Auch das Panel zeigt dafür einen Knopf. Installiert wird nichts automatisch.

## Sicherheit
Ziele nur im Bereich des Tisches, etwa 62–127 cm. Die angezeigte Höhe geht von der niedrigsten Höhe aus, die der Tisch selbst meldet. Stößt der Tisch auf ein Hindernis, weicht er zurück, die Fahrt bricht ab und das Panel zeigt es an; nach einer automatischen Fahrt erscheint zusätzlich eine Mitteilung. Ohne laufende Befehle hält er von selbst. Trotzdem gilt: Fahrweg freihalten, Nutzung auf eigene Gefahr.

## Selbst bauen
Braucht [Rust](https://rustup.rs) und die Tauri-CLI (`cargo install tauri-cli --version "^2" --locked`), unter Linux zusätzlich `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libdbus-1-dev`.

```bash
cargo test --manifest-path src-tauri/Cargo.toml
cd src-tauri && cargo tauri build
```

## Mitmachen
Fehlerberichte, Ideen und Pull Requests sind willkommen, auf Deutsch oder Englisch. Wie es geht, steht in [CONTRIBUTING.md](CONTRIBUTING.md) (Englisch). Sicherheitsprobleme bitte vertraulich melden, siehe [SECURITY.md](SECURITY.md).

## Fehlersuche
DeskShift beenden und aus einem Terminal starten, um zu sehen, was die Verbindung zum Tisch tut, z. B. unter macOS `/Applications/DeskShift.app/Contents/MacOS/deskshift`. Die Einstellungen liegen in `settings.json` im Konfigurationsordner des Systems (`DeskShift`).

## Danke
Das Bluetooth-Protokoll stammt aus [newAM/idasen](https://github.com/newAM/idasen) (MIT).

## Rechtliches
MIT-Lizenz, siehe [LICENSE](LICENSE). Kein offizielles Produkt: Dieses Projekt steht in keiner Verbindung zu IKEA oder Linak. IKEA und IDÅSEN sind Marken der Inter IKEA Systems B.V., Linak ist eine Marke der LINAK A/S.
