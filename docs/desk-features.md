# More from the desk – findings and plan

**Goal:** Use what the IDÅSEN already offers over Bluetooth where it helps the user, in small steps that each stand alone.

**Status:** Steps 1 and 2 are implemented, the rest is a proposal. Every step is its own pull request.

## What the desk offers
Read from one IDÅSEN on 2026-12-23, with read requests only. Requests are `7F <id> 00` on `0011`. Replies start with `01 <length>`; `0B 00` means not supported.

| Function | Reply | Used today |
|---|---|---|
| Errors, `0003` (read, notify) | empty at rest, `01 00 3B` or `01 00 3C` on an obstacle | yes, since step 2 |
| Product info `08` | `20 19 03 14 8C 01`, meaning unknown | no |
| Clock `16` | 4 bytes that count up, probably seconds, then `53 00 00` | no |
| Capabilities `80` | `23 01`: 3 slots, Bluetooth allowed; no one-touch drive, display or light | slots only |
| Base height `81` | `01 6A 18` = 62.50 cm | yes, since step 1 |
| User id `86` | 17 bytes | yes |
| Reminder time `87` | 2 bytes, look like the low half of the clock plus a few seconds | no |
| Reminder `88` | `01 37 05 32 0A 2D 0F` + 4 zero bytes: profile 1 active; 55/5, 50/10, 45/15 min | no |
| Positions `89`–`8B` | height + 4 bytes that look like the clock when saved | yes, lowest and highest |
| Log `90` | `2F 5E AC FC 86 FD`: clock value + 2 unknown bytes | no |
| OEM and company id/name `82`–`85` | empty | no |

Not supported: setup `0A`, name `26`, key lock `3F`, newer presets `99`, speed `D8`.

The meaning of the replies comes from unofficial sources: [linak-desk-client](https://github.com/jechtom/linak-desk-client/blob/HEAD/protocol.md), [linak-desk-spec](https://github.com/anson-vandoren/linak-desk-spec/blob/HEAD/dpg_commands.md), [linak_bt_desk](https://github.com/anetczuk/linak_bt_desk).

## Order

| Step | Benefit | Size | Open question before building |
|---|---|---|---|
| 1. Real base height | Correct height, also on other desks | done | The owner measured: the height shown with 62.5 cm matches |
| 2. Say why a move stopped | No guessing after an obstacle | done | Observed: `01 00 3B` on an obstacle, down and up; `01 00 3C` on another desk of the same model |
| 3. Third position | One more height, and slots can be cleared | medium | Is a third height wanted? |
| 4. Shared times | Same rhythm on every computer | medium | Can `88` be written, and what does the handset do with it? |

Steps 1 and 2 are recommended. Steps 3 and 4 only if the owner wants them.

## Step 1: real base height
**Result:** The panel, menu bar and warning show the height the desk itself reports.

- [x] Measure with a tape and compare with the height shown. It matches on the owner's IDÅSEN.
- [x] `logic.rs`: parse the reply `01 03 01 <low> <high>`; anything else gives `None`. `centimeters`, `raw_from_cm` and the exact height take the base height; `tray_text` gets the finished text. Tests: 62.5, no reply, error reply, typed heights at both ends of the range.
- [x] `desk.rs`: read `81` next to the positions; keep it in `DeskState`, clear it on "Forget desk".
- [x] `main.rs`, `controller.rs`: pass it on; send the lowest and highest height to the panel.
- [x] `ui/`: `min`/`max` of the height fields and the gauge use these instead of 62 and 127.
- [x] READMEs: the range is that of the desk, 62–127 cm only as an example.

**Decisions:** Without a reply, 62.0 cm stays. Saved heights are raw values, so the desk drives to the same place as before; only the number shown changes by 0.5 cm. The base height is never written.

## Step 2: say why a move stopped
**Result:** After an obstacle the panel says so, instead of the desk just standing somewhere else.

- [x] Observe first: subscribe to `0003` and only log. The owner blocks a slow downward move with something soft (a foam block, never a hand), stays at "Stop", and notes code and behaviour. Result: `01 00 3B` down and up, 1 to 4 cm of backing off, then an empty value within 2 s.
- [x] `logic.rs`: turn the observed codes into "obstacle" or "unknown error"; no guessed meanings. Test with the recorded bytes.
- [x] `desk.rs`: an error ends the move. It sends no stop, unlike first planned: that could cut the desk's own backing off short. The back-off check stays as the second safeguard.
- [x] Panel: a message until the next move, also spoken by the live region. For an automatic move also a system notification, since the panel is closed then.
- [x] Texts in English and German, both READMEs ("Safety").

**Decisions:** Never repeat a move by itself after an error. An error only ever stops the desk.

## Step 3: third position
**Result:** One more height with one click, for example for a high stool, on the computer or in the desk.

- [ ] Test on an empty slot: write a position, clear it with `7F 8B 80 00 FF FF FF FF`, read back. This command is documented but untested here.
- [ ] `logic.rs`: with three positions, the middle one is the third. Saving that would swap roles stays refused.
- [ ] `settings.rs`: a third height for "Computer"; old settings files keep working.
- [ ] Panel: a third row that appears only once it is used, so the panel stays small; a way to remove it. This also removes today's limit that a third position can block saving.
- [ ] Automatic switching keeps using sitting and standing only.

**Decision needed:** Is a third height worth the extra row? If not, only add clearing of slots.

## Step 4: shared times
**Result:** "Save positions: Desk" also shares the sitting and standing minutes.

- [ ] Test: read `88`, write the same bytes back, read again. Then change one minute value and restore it. Keep the original bytes at hand.
- [ ] Watch the handset for a full interval: if it reminds by itself, two reminders would compete. Then stop here.
- [ ] Only the active profile is changed; its other bits and the other two profiles stay as read.
- [ ] Each value is one byte, so all of DeskShift's times fit (5 to 180 min).

**Limit:** Only the minutes fit into the desk. The warning time and postponing stay on each computer.

## Left out
- **Factory reset `18`:** no benefit, and it would erase the desk's data. Never send it.
- **Statistics from the log:** left out on purpose, see `CONTRIBUTING.md`; the content is not understood either, and reading might remove entries.
- **Clock, product info, company data:** nothing a user would gain.
- **Light, display, one-touch drive, key lock, speed, name:** this desk does not support them this way.

## Rules for every step
- Only documented ids are sent; unknown ones are never tried out.
- Read before writing, keep the old bytes, read back afterwards.
- Every new reply has a test with real bytes, and "no reply" leaves DeskShift working as before.
- The desk moves only while someone stands next to it with "Stop" at hand.
- Tested so far on a single IDÅSEN; other Linak desks may answer differently.
