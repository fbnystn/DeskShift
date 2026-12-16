# DeskShift plattformübergreifend (Rust + Tauri)

## Warum
DeskShift soll auf allen drei Rechnern laufen, an denen der Besitzer am IDÅSEN arbeitet: Mac (Apple-Chip), Windows-PC und Kubuntu-Linux (KDE Plasma unter Wayland). Die heutige Swift-App läuft nur auf dem Mac. Gewählt wurde eine einzige Codebasis in Rust mit Tauri, damit jede Änderung nur einmal gemacht wird.

## Ziele
- **Funktionsgleichheit mit der Swift-App 1.1 auf allen drei Systemen**, Details unten unter „Verhalten“.
- **Verbindung teilen:** Der Tisch nimmt nur eine Bluetooth-Verbindung an. Läuft DeskShift auf mehreren Rechnern, darf ein Rechner, an dem gerade niemand sitzt, den Tisch nicht blockieren.
- **Releases für alle drei Systeme** per Versions-Tag aus GitHub Actions, wie heute.

## Nicht-Ziele
- **Hardware:** Intel-Macs, Windows auf ARM, andere Linux-Desktops als KDE Plasma. Sie dürfen funktionieren, getestet und unterstützt wird nur das Genannte.
- **Mehrere Tische:** Kein Auswahldialog, es bleibt beim ersten gefundenen Tisch.
- **Zusatzfunktionen:** Statistik, Töne, Kalender-Anbindung.
- **Übernahme der Einstellungen** aus der Swift-App. Die zwei Höhen werden einmal neu gespeichert.

## Anti-Ziele (wäre ein Fehlschlag)
- Der Tisch fährt, während niemand am Rechner ist, auch wenn die Anwesenheit nicht ermittelt werden kann.
- Die Vorwarnung lässt sich mehr als einmal verschieben.
- Die Vorwarnung stiehlt den Tastaturfokus.
- Auf dem Mac fehlt nach dem Umstieg etwas, das die Swift-App kann.
- Ein Rechner hält die Verbindung, obwohl dort niemand arbeitet, und die anderen kommen nicht an den Tisch.

## Verhalten (übernommen aus der Swift-App, unverändert)
- **Menü:** aktuelle Höhe in cm, Status bei fehlender Verbindung mit „Reconnect“, „Sit“ und „Stand“ (Klick fährt hin, daneben ein Eingabefeld in cm von 62 bis 127 und ein Symbol, das die aktuelle Höhe speichert), „Up“ und „Down“ zum Gedrückthalten, „Stop“, Schalter „Automatic switching“, Minuten für Sitzen (5–180, Schritt 5, Standard 45) und Stehen (5–120, Schritt 5, Standard 20), Hinweis falls Höhen fehlen, „Quit“.
- **Automatischer Wechsel:** Timer startet erst bei ≥ 20 cm Höhenänderung neu. Ziel ist die andere gespeicherte Position (nächste Höhe entscheidet). 60 s stille Vorwarnung mit „Move now“ und „Move later“. „Move later“ verschiebt einmal um 10 min, danach nur noch „Move now“. Fährt nur, wenn die letzte Eingabe < 3 min her ist. Abwesenheit oder eine Lücke > 10 s zwischen zwei Prüfungen (Ruhezustand, Verbindungsabbruch) setzt den Timer zurück. Ohne beide Höhen inaktiv.
- **Sicherheit:** Ziele nur 62–127 cm (Rohwert 0–6500). Fahrt zur Zielhöhe: Zielwert alle 0,1 s senden, Abbruch wenn sich der Tisch > 5 mm vom bisher nächsten Punkt entfernt (Hindernis), Ende nach 3 Stillstands-Messungen am Ziel oder 20 fern vom Ziel, harte Grenze 30 s. Hoch/Runter: Befehl alle 0,4 s, solange gedrückt, Stopp beim Loslassen, beim Verlust des Zeigers und beim Schließen des Panels.
- **Sprache:** Englisch und Deutsch nach Systemsprache, sonst Englisch. Texte wie in `de.lproj/Localizable.strings`.
- **Speicherorte:** Einstellungen als kleine JSON-Datei im üblichen Konfigurationsordner des Systems.

## Neu: Verbindung teilen (Claudes Vorschlag, korrigierbar)
- **Freigeben:** Nach 5 min ohne Maus- oder Tastatureingabe trennt DeskShift die Verbindung, außer eine Fahrt läuft.
- **Zurückholen:** Bei der nächsten Eingabe sucht und verbindet die App wieder. Bis dahin zeigt sie „Paused while you are away“.
- **Ist der Tisch belegt**, findet die App ihn nicht und zeigt weiter „Looking for desk …“. Mehr kann sie nicht unterscheiden.

## Bluetooth-Protokoll (wie Swift-App)
UUID-Muster `99FAxxxx-338A-1024-8A49-009C0215F78A`. Suche über Dienst `0001`. Befehle an `0002`: hoch `47 00`, runter `46 00`, Stopp `FF 00`, Aufwecken `FE 00`. Höhe und Geschwindigkeit aus `0021` (4 Byte, little-endian, Höhe in 0,1 mm über 62 cm, Geschwindigkeit vorzeichenbehaftet), mit Benachrichtigungen. Zielhöhe an `0031` (2 Byte), Abbruch dort mit `01 80`. Vor einer Zielfahrt: Aufwecken, dann Stopp. Befehle ohne Bestätigung schreiben, wo der Tisch es erlaubt (am IDÅSEN getestet: `0002` und `0031` erlauben es). Mit Bestätigung staut die macOS-Anbindung die Höhenmeldungen, die Anzeige hinkt dann hinterher. Während einer Fahrt nicht aktiv lesen, denn `btleplug` vermischt auf macOS Lese-Antworten und Meldungen. Der Tisch meldet nur Änderungen, 0,3 s ohne Meldung heißt Stillstand. Falls `0011` existiert, nach dem Verbinden `7F 86 00` und `7F 86 80 01…11` senden.

## Varianten
- **Rust + Tauri, eine Codebasis (gewählt):** behält alle Funktionen inklusive Gedrückthalten, Web-Oberfläche für Panel und Warnung, je System etwas eigener Code.
- **Rust nur mit nativem Tray-Menü:** verworfen, weil Gedrückthalten wegfällt und die Warnung auf dem Mac beim Bildschirmteilen verschwände.
- **Swift behalten, Rust nur für Windows und Linux:** verworfen wegen doppelter Pflege.
- **Go + Wails:** gleichwertig, aber schwächere Bluetooth-Unterstützung unter Windows und kein Vorbild wie [trayasen](https://github.com/golota60/trayasen).

## Festgelegte Umsetzung
- **Stack:** Tauri 2, Rust stable, `btleplug` für Bluetooth. Oberfläche in schlichtem HTML/CSS/JavaScript ohne Framework und ohne npm-Build. Die Tauri-CLI kommt über `cargo`.
- **Fahrlogik:** `AutoSwitch` und `Move` werden 1:1 aus `DeskLogic.swift` nach Rust übertragen, samt aller Tests aus `Tests.swift` als Rust-Unit-Tests.
- **Anzeige der Höhe:** Auf dem Mac stehen Höhe und Countdown als Text in der Menüleiste. Windows-Tray-Symbole können keinen Text zeigen, dort stehen sie im Tooltip. Unter KDE stehen sie im Tooltip, und wenn möglich im Titel des Symbols.
- **Panel:** Ein Klick auf das Symbol öffnet ein kleines Fenster mit dem Menü neben dem Symbol. Es schließt sich, wenn es den Fokus verliert.
- **Anwesenheit:** Mac über `CGEventSourceSecondsSinceLastEventType`, Windows über `GetLastInputInfo`, KDE über D-Bus `org.freedesktop.ScreenSaver.GetSessionIdleTime`. Ist sie nicht ermittelbar, ist der automatische Wechsel deaktiviert und das Menü sagt es.
- **Vorwarnung:**
  - **Mac und Windows:** Systemmitteilung über `tauri-plugin-notification`. Vom Besitzer nach dem ersten Mac-Test so entschieden, statt eines eigenen Fensters. Ein Klick öffnet das Panel. Dort stehen während der Vorwarnung Countdown, „Move now“ und „Move later“. In Kauf genommen: macOS blendet Mitteilungen beim Teilen oder Spiegeln des Bildschirms standardmäßig aus. Abhilfe ist die Systemeinstellung „Mitteilungen bei Bildschirmspiegelung oder -freigabe erlauben“.
  - **KDE/Wayland:** Benachrichtigung über `org.freedesktop.Notifications` mit Dringlichkeit „kritisch“ und den Aktionen „Move now“/„Move later“. Der Countdown wird per `replaces_id` aktualisiert, höchstens alle 10 s.
- **Kopplung:** Mac koppelt automatisch beim ersten Zugriff. Unter Windows und Linux wird der Tisch einmal über die Bluetooth-Einstellungen des Systems gekoppelt (README erklärt es).
- **Releases:** Ein Tag `v2.*` baut per Matrix:
  - **Mac:** `.app` als ZIP, signiert und notarisiert mit den vorhandenen Secrets.
  - **Windows:** Installer `.msi`, unsigniert. Vom Besitzer so entschieden: SmartScreen warnt beim ersten Start, eine Signatur kann später nachgerüstet werden.
  - **Linux:** `.deb` für Kubuntu.
  
  Tests laufen bei jedem Push auf allen drei Systemen.
- **Repo:** Die Arbeit liegt im Branch `rust-rewrite`. Die Swift-App bleibt auf `main` und wird erst ersetzt, wenn die Rust-Version auf allen drei Rechnern die Prüfliste unten besteht. Danach werden die Swift-Dateien entfernt und eine Version 2.0 erscheint.
- **Kennung:** Bundle-ID und Programmname bleiben `io.github.fbnystn.deskshift` und `DeskShift`.

## Prüfliste am echten Tisch (je System)
1. Verbinden.
2. Höhe stimmt.
3. Hoch und Runter halten an, auch beim Loslassen außerhalb des Knopfs.
4. Sitzen/Stehen speichern und anfahren.
5. Stopp während der Fahrt.
6. Vorwarnung erscheint als Mitteilung, ein Klick öffnet das Panel mit Countdown und beiden Knöpfen.
7. „Move later“ wirkt einmal.
8. Abwesenheit verhindert die Fahrt.
9. Nach 5 min Leerlauf ist der Tisch für einen anderen Rechner frei.

## Entscheidungen von Claude (korrigierbar)
- 5 min Leerlauf bis zur Freigabe: länger als die 3 min Anwesenheitsgrenze, damit eine kurze Pause die Verbindung nicht kostet.
- Abwesenheit nicht ermittelbar → automatischer Wechsel aus, statt im Zweifel zu fahren.
- Paketformate `.msi` und `.deb`: die üblichen Formate für Windows und Kubuntu, beide erzeugt Tauri direkt.
- Oberfläche ohne Framework: Das Panel hat ein Dutzend Bedienelemente, ein Framework wäre mehr Code als die App.
- Test-Builds: Jeder Push auf `rust-rewrite` erzeugt Test-Pakete für alle drei Systeme als Download im Actions-Lauf, damit der Besitzer sie auf seinen Rechnern prüfen kann.

## Dem Umsetzer überlassen
Aufteilung in Module und Dateien, Wahl der Hilfs-Crates (z. B. `zbus`, `windows`, `objc2`, `tauri-plugin-positioner`), Aussehen des Panels und der Warnung, Format der Einstellungsdatei, Icons.
