# Automatic position switching

> Historical: written for the Swift app (1.x). The behavior carried over to the Rust app; see `2026-12-16-cross-platform-design.md` for the current design.

## Why
People working at a sit-stand desk easily forget to change position. The app should enforce the switch, not just remind them.

## Goals
- If the desk height stays unchanged for too long, the desk moves to the other saved position on its own: from sitting to standing, from standing to sitting.
- Before that, a silent warning appears with exactly one way to postpone the switch.

## Non-goals
Statistics, reminders without moving, sounds, calendar integration.

## Anti-goals (would be a failure)
- The desk moves while nobody is at the computer.
- The warning can be dismissed any number of times, so the switch is forgotten again.
- The warning is not visible while presenting, or it interrupts typing.

## Behavior (decided)
- **Timer:** Only a height change of at least 20 cm, from the app or the control panel, restarts the timer. Smaller changes are corrections.
- **Warning:** 60 s before, silent, as a small window of its own.
- **Postponing:** “Move later” postpones the switch once by 10 min. After that there is no further postponement.

## Assumptions (Claude's proposals, open to correction)
- **Durations:** 45 min sitting, 20 min standing, both adjustable in the menu.
- **Presence:** The app only moves the desk if the last mouse or keyboard input was less than 3 min ago (`CGEventSource.secondsSinceLastEventType`, no permission needed). A locked screen counts as away. When away, the timer resets and starts again once the user is back.
- **Direction:** If the current height is closer to “sit”, the desk moves to “stand”, otherwise to “sit”.
- **Precondition:** Both positions must be saved, otherwise the feature is inactive.
- **Switch:** An “Automatic switching” toggle in the menu turns the feature on or off.
- **After postponing:** After 10 min the warning appears again, then only with “Move now”.
- **Cancelling:** If the user moves the desk by at least 20 cm during the warning, it disappears and the timer restarts.
- **Menu bar:** During the warning it shows the countdown `↕ 0:59` instead of the height.

## Approaches
- **Own window (chosen):** A floating panel at the top right, visible above full-screen apps and without stealing focus. Others can probably see it when the screen is shared.
- **macOS notification:** Rejected because macOS hides notifications by default while the screen is shared or mirrored.
- **Countdown in the menu bar only:** Too easy to miss. It is added on top.

## Left to the implementation
Look of the panel and how the code is split. The timing logic is built as a pure, testable function in `DeskLogic.swift`.
