# DeskShift

Menüleisten-App für macOS, die einen **IKEA IDÅSEN** (und vermutlich andere Linak-Bluetooth-Tische) steuert und dich regelmäßig zwischen Sitzen und Stehen wechseln lässt. In Swift, ohne Fremdbibliotheken.

## Voraussetzungen
- Mac mit Apple-Chip, macOS 14 oder neuer
- Entwicklerwerkzeuge: `xcode-select --install`

## Installieren
1. `sh build.sh` testet die Logik und baut `build/DeskShift.app`.
2. Die App in „Programme“ ziehen und öffnen.
3. Bluetooth erlauben, am Bedienteil die Bluetooth-Taste gedrückt halten und die Kopplung bestätigen.

## Bedienen
- **Positionen:** „Sitzen“ oder „Stehen“ anklicken, um dorthin zu fahren. Das Symbol daneben speichert die aktuelle Höhe. „Hoch“ und „Runter“ gedrückt halten.
- **Automatischer Wechsel:** Ändert sich die Höhe 45 min (Sitzen) bzw. 20 min (Stehen) um weniger als 20 cm, fährt der Tisch auf die andere Position. 60 s vorher erscheint oben rechts eine stille Warnung, einmal „Später verstellen“ (10 min) ist möglich. Er fährt nur, wenn Maus oder Tastatur in den letzten 3 min benutzt wurden. Zeiten und Schalter im Menü.
- **Nur eine Verbindung:** Der Tisch nimmt nur eine Bluetooth-Verbindung gleichzeitig an.

## Sicherheit
Ziele nur 62–127 cm. Weicht der Tisch vor einem Hindernis zurück, bricht die Fahrt ab. Ohne laufende Befehle hält er von selbst. Trotzdem gilt: Fahrweg freihalten, Nutzung auf eigene Gefahr.

## Fehlersuche
`/usr/bin/log show --last 10m --predicate 'subsystem == "io.github.fbnystn.deskshift"'`

## Danke
Das Bluetooth-Protokoll stammt aus [newAM/idasen](https://github.com/newAM/idasen) (MIT).

## Rechtliches
MIT-Lizenz, siehe [LICENSE](LICENSE). Kein offizielles Produkt: Dieses Projekt steht in keiner Verbindung zu IKEA oder Linak. IKEA und IDÅSEN sind Marken der Inter IKEA Systems B.V., Linak ist eine Marke der LINAK A/S.
