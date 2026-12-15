# DeskShift

[English](README.md) · **Deutsch**

Menüleisten-App für macOS, die einen **IKEA IDÅSEN** (und vermutlich andere Linak-Bluetooth-Tische) steuert und dich regelmäßig zwischen Sitzen und Stehen wechseln lässt. In Swift, ohne Fremdbibliotheken.

## Voraussetzungen
Mac mit Apple-Chip, macOS 14 oder neuer. Zum Selbstbauen zusätzlich die Entwicklerwerkzeuge: `xcode-select --install`.

## Installieren
1. Unter [Releases](https://github.com/fbnystn/DeskShift/releases/latest) die neueste `DeskShift-….zip` laden, entpacken und `DeskShift.app` in „Programme“ ziehen. Die App ist signiert und von Apple notarisiert.
2. Öffnen, Bluetooth erlauben, am Bedienteil die Bluetooth-Taste gedrückt halten und die Kopplung bestätigen.

## Selbst bauen
`sh build.sh` testet die Logik und baut `build/DeskShift.app`, ad hoc signiert für den eigenen Mac.

## Neue Version veröffentlichen
Einen Tag wie `v1.1` pushen. Der Workflow `.github/workflows/release.yml` baut, signiert mit der Developer ID, notarisiert und legt ein Release an. Er braucht diese Repository-Secrets: `DEVELOPER_ID_P12` (Zertifikat als Base64), `DEVELOPER_ID_P12_PASSWORD`, `NOTARY_KEY_P8` (App-Store-Connect-API-Schlüssel), `NOTARY_KEY_ID`, `NOTARY_ISSUER_ID`.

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
