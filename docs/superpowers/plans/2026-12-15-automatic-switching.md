# Automatic position switching – implementation plan

> Historical: implemented in the Swift app (1.x), which was replaced by the Rust app in 2.0.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans. Steps use checkbox (`- [ ]`) syntax.

**Goal:** After a fixed time without a large height change, the desk switches between sitting and standing on its own, after a silent 60 s warning.
**Architecture:** The pure timing logic `AutoSwitch` lives in `DeskLogic.swift` and is tested. `AutoController` in `AutoSwitch.swift` calls it every second, owns the `Desk` and shows the warning panel.
**Tech Stack:** Swift, SwiftUI, AppKit (`NSPanel`), CoreGraphics (idle time). No third-party libraries.
**Spec:** `docs/superpowers/specs/2026-12-15-automatic-switching-design.md`

## Global Constraints
- The timer restarts only from 2000 units, i.e. 20 cm. Warning 60 s, silent. Postpone once by 10 min, then no more.
- Defaults: 45 min sitting, 20 min standing. Away after 180 s without input.
- Settings in UserDefaults: `auto` (Bool, default on), `sitMinuten` (45), `stehMinuten` (20), plus the existing keys `sitzen` and `stehen`.

## Review Focus
1. Mac asleep or connection lost and back after hours: no immediate switch. A gap of more than 10 s between two calls restarts the timer (test “gap”).
2. Moved by hand during the warning: from 20 cm on, the warning disappears (test “big change”).
3. Positions not saved: the desk never moves (test “without positions”).
4. Away: the timer restarts (test “away”).
5. A click in the unfocused panel must work the first time: `acceptsFirstMouse` returns `true`.

---

### Task 1: Timing logic `AutoSwitch`
**Files:** Modify `DeskLogic.swift`, `Tests.swift`
**Produces:** `struct AutoSwitch { var sitting, standing: Int; var sitTime, standTime: TimeInterval; private(set) var warningEnds: Date?; private(set) var canPostpone: Bool; func target(for: Int) -> Int; mutating func update(now: Date, height: Int, idle: TimeInterval) -> Int?; mutating func postpone(now: Date); mutating func moveNow(now: Date) }`
- [ ] Tests with sitting 1200 and standing 5000, called every second from t=0: warning from 2640 ending at 2700, move at 2700 to 5000. When standing, move at 1200 to 1200. 17 cm change nothing. With a 21 cm change at 1001, the move only comes at 2201. Idle 200 at 1000: move at 3700. Gap from 100 to 5000: move at 7700. Postpone at 2650: warning from 3250, move at 3310, a second postpone has no effect. `moveNow` moves at once. Without positions, never.
- [ ] `sh build.sh` fails, then implement, and `sh build.sh` reports “Tests OK”.

### Task 2: Controller, panel, menu
**Files:** Create `AutoSwitch.swift`; Modify `App.swift`, `build.sh` (compile the new file), `README.md`
**Consumes:** `AutoSwitch`, `Desk.move(to:)`, `Desk.height`, `Desk.isReady`
- [ ] `final class AutoController: ObservableObject` with `let desk = Desk()`, a 1 s timer in `.common` mode and `@Published countdown: Int?`. Idle time via `CGEventSource.secondsSinceLastEventType(.combinedSessionState, eventType: anyInput)`.
- [ ] `NSPanel` (`nonactivatingPanel`, level `statusBar`, `canJoinAllSpaces` and `fullScreenAuxiliary`, `hidesOnDeactivate = false`) at the top right. Content: “Desk moves to Stand (112 cm) in N s” with “Move now” and “Move later”, the latter only while allowed. A VoiceOver announcement when it appears.
- [ ] The menu bar shows `↕ 0:59` during the warning. In the menu: the toggle, two steppers (sitting 5–180 min, standing 5–120 min, step 5) and a hint if positions are missing.
- [ ] Build, restart the app, check the log, commit, push.
