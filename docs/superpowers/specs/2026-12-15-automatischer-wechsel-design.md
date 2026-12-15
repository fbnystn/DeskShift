# Automatischer Positionswechsel

## Warum
Wer an einem Steh-Sitz-Tisch arbeitet, vergisst leicht, die Position zu wechseln. Die App soll den Wechsel erzwingen, nicht nur daran erinnern.

## Ziele
- Bleibt die Tischhöhe zu lange unverändert, fährt der Tisch selbst auf die andere gespeicherte Position: von Sitzen auf Stehen, von Stehen auf Sitzen.
- Vorher kommt eine Vorwarnung, ohne Ton, mit genau einer Möglichkeit, den Wechsel zu verschieben.

## Nicht-Ziele
Statistik, Erinnerungen ohne Fahrt, Töne, Kalender-Anbindung.

## Anti-Ziele (wäre ein Fehlschlag)
- Der Tisch fährt, während niemand am Platz ist.
- Die Warnung lässt sich beliebig oft wegklicken. Dann wird der Wechsel wieder vergessen.
- Die Warnung ist beim Präsentieren nicht sichtbar oder unterbricht das Tippen.

## Verhalten (festgelegt)
- **Timer:** Erst eine Höhenänderung von mindestens 20 cm, über die App oder das Bedienteil, startet den Timer neu. Kleinere Änderungen sind Korrekturen.
- **Vorwarnung:** 60 s vorher, ohne Ton, als eigenes kleines Fenster.
- **Verschieben:** „Später verstellen“ verschiebt den Wechsel einmal um 10 min. Danach gibt es keine weitere Verschiebung.

## Annahmen (Claudes Vorschläge, korrigierbar)
- **Dauer:** 45 min Sitzen, 20 min Stehen, beides im Menü einstellbar.
- **Anwesenheit:** Die App fährt nur, wenn die letzte Maus- oder Tastatureingabe weniger als 3 min zurückliegt (`CGEventSource.secondsSinceLastEventType`, ohne Berechtigung). Ein gesperrter Bildschirm zählt als abwesend. Bei Abwesenheit wird der Timer zurückgesetzt und läuft ab der Rückkehr neu.
- **Richtung:** Liegt die aktuelle Höhe näher an „Sitzen“, fährt der Tisch auf „Stehen“, sonst auf „Sitzen“.
- **Voraussetzung:** Beide Positionen müssen gespeichert sein, sonst ist die Funktion inaktiv.
- **Schalter:** Ein Schalter „Automatischer Wechsel“ im Menü schaltet die Funktion an oder aus.
- **Nach dem Verschieben:** Nach 10 min erscheint die Vorwarnung erneut, dann nur noch mit „Jetzt fahren“.
- **Abbruch:** Fährst du während der Warnung selbst um mindestens 20 cm, verschwindet sie und der Timer startet neu.
- **Menüleiste:** Während der Warnung zeigt sie den Countdown `↕ 0:59` statt der Höhe.

## Varianten
- **Eigenes Fenster (gewählt):** Ein schwebendes Panel oben rechts, über Vollbild-Apps sichtbar und ohne den Fokus zu stehlen. Bei Bildschirmfreigabe ist es für andere wahrscheinlich sichtbar.
- **macOS-Mitteilung:** Verworfen, weil macOS Mitteilungen beim Teilen oder Spiegeln des Bildschirms standardmäßig ausblendet.
- **Nur Countdown in der Menüleiste:** Wird zu leicht übersehen. Er kommt nur zusätzlich.

## Offen für die Umsetzung
Aussehen des Panels und Aufteilung des Codes. Die Zeitlogik wird als reine, testbare Funktion in `DeskLogic.swift` gebaut.
