# Automatischer Positionswechsel – Umsetzungsplan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans. Steps use checkbox (`- [ ]`) syntax.

**Goal:** Der Tisch wechselt nach einer festen Zeit ohne große Höhenänderung selbst zwischen Sitzen und Stehen, nach einer stillen Vorwarnung von 60 s.
**Architecture:** Die reine Zeitlogik `AutoSwitch` liegt in `DeskLogic.swift` und wird getestet. `AutoController` in `AutoSwitch.swift` ruft sie jede Sekunde auf, besitzt den `Desk` und zeigt das Warn-Panel.
**Tech Stack:** Swift, SwiftUI, AppKit (`NSPanel`), CoreGraphics (Leerlaufzeit). Keine Fremdbibliotheken.
**Spec:** `docs/superpowers/specs/2026-12-15-automatischer-wechsel-design.md`

## Global Constraints
- Timer-Neustart erst ab 2000 Einheiten, also 20 cm. Warnung 60 s, ohne Ton. Einmal 10 min verschieben, danach nicht mehr.
- Standard: 45 min Sitzen, 20 min Stehen. Abwesend ab 180 s ohne Eingabe.
- Einstellungen in UserDefaults: `auto` (Bool, Standard an), `sitMinuten` (45), `stehMinuten` (20), dazu die vorhandenen Schlüssel `sitzen` und `stehen`.

## Review Focus
1. Mac schläft oder Verbindung weg und Rückkehr nach Stunden: kein sofortiger Wechsel. Eine Lücke über 10 s zwischen zwei Aufrufen startet den Timer neu (Test „Lücke“).
2. Selbst gefahren während der Warnung: Ab 20 cm verschwindet die Warnung (Test „große Änderung“).
3. Positionen nicht gespeichert: Der Tisch fährt nie (Test „ohne Positionen“).
4. Abwesend: Der Timer startet neu (Test „abwesend“).
5. Ein Klick im Panel ohne Fokus muss beim ersten Mal wirken: `acceptsFirstMouse` gibt `true` zurück.

---

### Task 1: Zeitlogik `AutoSwitch`
**Files:** Modify `DeskLogic.swift`, `Tests.swift`
**Produces:** `struct AutoSwitch { var sitting, standing: Int; var sitTime, standTime: TimeInterval; private(set) var warningEnds: Date?; private(set) var canPostpone: Bool; func target(for: Int) -> Int; mutating func update(now: Date, height: Int, idle: TimeInterval) -> Int?; mutating func postpone(now: Date); mutating func moveNow(now: Date) }`
- [ ] Tests mit Sitzen 1200 und Stehen 5000, Aufruf jede Sekunde ab t=0: Warnung ab 2640 mit Ende 2700, Fahrt bei 2700 auf 5000. Im Stehen Fahrt bei 1200 auf 1200. 17 cm ändern nichts. Bei 21 cm Änderung zum Zeitpunkt 1001 Fahrt erst bei 2201. Idle 200 bei 1000: Fahrt bei 3700. Lücke von 100 auf 5000: Fahrt bei 7700. Verschieben bei 2650: Warnung ab 3250, Fahrt bei 3310, zweites Verschieben ohne Wirkung. Bei moveNow sofortige Fahrt. Ohne Positionen nie.
- [ ] `sh build.sh` schlägt fehl, dann wird umgesetzt und `sh build.sh` meldet „Tests OK“.

### Task 2: Controller, Panel, Menü
**Files:** Create `AutoSwitch.swift`; Modify `App.swift`, `build.sh` (neue Datei mitkompilieren), `README.md`
**Consumes:** `AutoSwitch`, `Desk.move(to:)`, `Desk.height`, `Desk.isReady`
- [ ] `final class AutoController: ObservableObject` mit `let desk = Desk()`, Timer 1 s im Modus `.common` und `@Published countdown: Int?`. Leerlauf über `CGEventSource.secondsSinceLastEventType(.combinedSessionState, eventType: anyInput)`.
- [ ] `NSPanel` (`nonactivatingPanel`, Ebene `statusBar`, `canJoinAllSpaces` und `fullScreenAuxiliary`, `hidesOnDeactivate = false`), oben rechts. Inhalt: „In N s fährt der Tisch auf Stehen (112 cm)“ mit „Jetzt fahren“ und „Später verstellen“, Letzteres nur, solange erlaubt. Beim Erscheinen eine VoiceOver-Ansage.
- [ ] Menüleiste zeigt `↕ 0:59` während der Warnung. Im Menü: Schalter, zwei Stepper (Sitzen 5–180 min, Stehen 5–120 min, Schritt 5) und ein Hinweis, falls Positionen fehlen.
- [ ] Bauen, App neu starten, Log prüfen, committen, pushen.
