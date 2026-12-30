//! Pure desk logic: protocol values, when a move is over, and the automatic switch.
//! Heights are raw desk values: 0.1 mm above the lowest position. The base height of that position comes from the desk.

pub const HEIGHT_MAX: u16 = 6500;
/// 20 cm; anything less is a correction and does not restart the timer.
const BIG_CHANGE: u16 = 2000;
const AWAY: f64 = 180.0;
/// Idle time after which this computer lets go of the desk so another one can connect.
const RELEASE_AFTER: f64 = 300.0;

/// Why the desk stopped by itself, from its error characteristic.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    Obstacle,
    /// Any other error, as hex: only the codes for an obstacle are known.
    Other(String),
}

/// `None` when the desk takes the error back: it sends an empty value once it has recovered.
pub fn parse_fault(data: &[u8]) -> Option<Fault> {
    match data {
        [] => None,
        // Seen on the IDÅSEN when it met something, going down or up; 3C on a second desk of the same model.
        [0x01, 0x00, 0x3B | 0x3C] => Some(Fault::Obstacle),
        _ => Some(Fault::Other(data.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" "))),
    }
}

/// Height of the lowest position above the floor in 0.1 mm, until the desk has told its own: 62 cm.
pub const DEFAULT_BASE: u16 = 6200;

/// The base height from the desk's reply; `None` if it has none. "Not set" is 32769, so anything above 2.5 m is no height.
pub fn parse_base(reply: &[u8]) -> Option<u16> {
    match reply {
        [0x01, _, 0x01, low, high, ..] => Some(u16::from_le_bytes([*low, *high])).filter(|b| (1..=25000).contains(b)),
        _ => None,
    }
}

/// Exact height above the floor in centimetres.
pub fn exact_cm(raw: u16, base: u16) -> f64 {
    (base as f64 + raw as f64) / 100.0
}

pub fn centimeters(raw: u16, base: u16) -> String {
    format!("{} cm", exact_cm(raw, base).round() as i32)
}

/// Height and speed from the desk's position characteristic.
pub fn parse_sample(data: &[u8]) -> Option<(u16, i16)> {
    let b: [u8; 4] = data.try_into().ok()?;
    Some((u16::from_le_bytes([b[0], b[1]]), i16::from_le_bytes([b[2], b[3]])))
}

pub fn target_bytes(raw: i32) -> [u8; 2] {
    (raw.clamp(0, HEIGHT_MAX as i32) as u16).to_le_bytes()
}

/// The command that makes a desk accept this computer, from its reply to "read the user id"; `None` if nothing needs
/// to change. Newer Linak controllers ignore commands unless the first byte is 1. The rest stays as it is: it belongs
/// to whoever set the desk up, and its saved positions may depend on it.
pub fn user_id_command(reply: &[u8]) -> Option<Vec<u8>> {
    match reply {
        [0x01, len, first, rest @ ..] if *first != 1 && *len as usize == rest.len() + 1 => {
            Some([&[0x7F, 0x86, 0x80, 0x01], rest].concat())
        }
        _ => None,
    }
}

/// How many positions the desk can save, from its reply to "read the capabilities".
pub fn memory_slots(reply: &[u8]) -> Option<u8> {
    match reply {
        [0x01, len, first, ..] if *len > 0 => Some((first & 7).min(4)),
        _ => None,
    }
}

/// One saved position of the desk: `Some(None)` for an empty slot, `None` if the reply is not a position.
pub fn parse_memory(reply: &[u8]) -> Option<Option<u16>> {
    match reply {
        [0x01, _, 0x01, low, high, ..] => Some(Some(u16::from_le_bytes([*low, *high]).min(HEIGHT_MAX))),
        [0x01, _, 0x00, ..] => Some(None),
        _ => None,
    }
}

/// The command that saves `height` in the desk's slot, counted from 0.
pub fn save_memory_command(slot: usize, height: u16) -> [u8; 10] {
    let [low, high] = height.min(HEIGHT_MAX).to_le_bytes();
    [0x7F, 0x89 + slot as u8, 0x80, 0x01, low, high, 0, 0, 0, 0]
}

/// The slots used for sitting and standing. The desk saves heights without names, so the lowest is sitting and the
/// highest standing, on every computer alike; a single one is sitting below 95 cm.
fn memory_roles(memory: &[Option<u16>]) -> (Option<usize>, Option<usize>) {
    let filled = || memory.iter().enumerate().filter_map(|(slot, h)| h.map(|h| (h, slot)));
    match (filled().min(), filled().max_by_key(|(h, _)| *h)) {
        (Some((low, sit)), Some((high, stand))) if low < high => (Some(sit), Some(stand)),
        (Some((height, slot)), _) if height < 3300 => (Some(slot), None),
        (Some((_, slot)), _) => (None, Some(slot)),
        _ => (None, None),
    }
}

/// The sitting and standing height saved in the desk.
pub fn memory_heights(memory: &[Option<u16>]) -> (Option<u16>, Option<u16>) {
    let (sit, stand) = memory_roles(memory);
    (sit.and_then(|s| memory[s]), stand.and_then(|s| memory[s]))
}

/// Which slots to write so that the desk holds the given heights; a height that is `None` stays as it is.
/// `None` if they would not be read back as asked, e.g. a sitting height above another saved position.
// shortcut: a third position outside the new range blocks saving; add a way to clear slots if someone runs into it.
pub fn memory_writes(memory: &[Option<u16>], sit: Option<u16>, stand: Option<u16>) -> Option<Vec<(usize, u16)>> {
    let roles = memory_roles(memory);
    let mut new = memory.to_vec();
    let mut writes = vec![];
    for (height, slot, other) in [(sit, roles.0, roles.1), (stand, roles.1, roles.0)] {
        let Some(height) = height else { continue };
        let slot = slot
            .or_else(|| new.iter().position(|h| h.is_none()))
            .or_else(|| (0..new.len()).rev().find(|s| Some(*s) != other))?;
        new[slot] = Some(height);
        writes.push((slot, height));
    }
    let (new_sit, new_stand) = memory_heights(&new);
    ((sit.is_none() || new_sit == sit) && (stand.is_none() || new_stand == stand)).then_some(writes)
}

/// Decides after each sample whether a move to `target` is over.
pub struct Move {
    target: u16,
    closest: u16,
    idle: u32,
}

impl Move {
    pub fn new(target: u16) -> Move {
        Move { target, closest: u16::MAX, idle: 0 }
    }

    pub fn is_finished(&mut self, height: u16, speed: i16) -> bool {
        let distance = height.abs_diff(self.target);
        self.closest = self.closest.min(distance);
        // The desk backs off when it hits something; never push against that again.
        if distance > self.closest.saturating_add(50) {
            return true;
        }
        self.idle = if speed == 0 { self.idle + 1 } else { 0 };
        self.idle >= if distance < 50 { 3 } else { 20 }
    }
}

/// Moves the desk to the other position when its height has not changed much for a while.
/// Times are seconds on any monotonic clock.
pub struct AutoSwitch {
    pub sitting: Option<u16>,
    pub standing: Option<u16>,
    pub sit_secs: f64,
    pub stand_secs: f64,
    /// How long the warning runs before the move.
    pub warning_secs: f64,
    /// How long “Move later” postpones a move.
    pub postpone_secs: f64,
    /// Whether a move can be postponed again and again instead of once.
    pub postpone_unlimited: bool,
    warning_ends: Option<f64>,
    postponed: bool,
    anchor: Option<u16>,
    since: f64,
    last_tick: f64,
    postponed_until: Option<f64>,
    /// Whether the last update counted towards a switch (someone here, both heights saved, no restart).
    counting: bool,
}

impl Default for AutoSwitch {
    fn default() -> Self {
        AutoSwitch {
            sitting: None,
            standing: None,
            sit_secs: 45.0 * 60.0,
            stand_secs: 20.0 * 60.0,
            warning_secs: 60.0,
            postpone_secs: 600.0,
            postpone_unlimited: false,
            warning_ends: None,
            postponed: false,
            anchor: None,
            since: f64::NEG_INFINITY,
            last_tick: f64::NEG_INFINITY,
            postponed_until: None,
            counting: false,
        }
    }
}

impl AutoSwitch {
    /// Call about once a second. Returns the height to move to once the warning has run out.
    /// `idle` is the time since the last keyboard or mouse input; `None` if unknown, which never moves.
    /// While nobody is here the timer keeps running but nothing moves: someone in a call may not touch the mouse.
    pub fn update(&mut self, now: f64, height: u16, idle: Option<f64>) -> Option<u16> {
        let last_tick = std::mem::replace(&mut self.last_tick, now);
        let steady = self.anchor.is_some_and(|a| height.abs_diff(a) < BIG_CHANGE);
        // A gap means the computer slept.
        let target = self.target_for(height).filter(|_| idle.is_some() && steady && now - last_tick < 10.0);
        let present = idle.is_some_and(|i| i < AWAY);
        self.counting = target.is_some() && present;
        let Some(target) = target else {
            self.restart(now, height);
            return None;
        };
        if !present {
            self.warning_ends = None;
            return None;
        }
        if now < self.warn_at(target) {
            return None;
        }
        let ends = *self.warning_ends.get_or_insert(now + self.warning_secs);
        if now < ends {
            return None;
        }
        self.restart(now, height);
        // The timer for the new position starts once the desk got there.
        self.counting = false;
        Some(target)
    }

    /// When and to which height the desk will move next if nothing changes; `None` while a warning runs or when
    /// the last update did not count (nobody here, idle time unknown, heights missing, just restarted).
    pub fn next_switch(&self, height: u16) -> Option<(f64, u16)> {
        let steady = self.anchor.is_some_and(|a| height.abs_diff(a) < BIG_CHANGE);
        if !self.counting || !steady || self.warning_ends.is_some() {
            return None;
        }
        let target = self.target_for(height)?;
        Some((self.warn_at(target) + self.warning_secs, target))
    }

    fn warn_at(&self, target: u16) -> f64 {
        let wait = if Some(target) == self.standing { self.sit_secs } else { self.stand_secs };
        self.postponed_until.unwrap_or(self.since + wait - self.warning_secs)
    }

    /// Call instead of `update` while the desk's height is unknown (released while nobody is here, reconnecting):
    /// keeps the timer, moves nothing.
    pub fn hold(&mut self, now: f64) {
        self.last_tick = now;
        self.counting = false;
        self.warning_ends = None;
    }

    pub fn postpone(&mut self, now: f64) {
        if self.can_postpone() && self.warning_ends.is_some() {
            self.postponed = true;
            self.warning_ends = None;
            self.postponed_until = Some(now + self.postpone_secs);
        }
    }

    pub fn move_now(&mut self, now: f64) {
        if self.warning_ends.is_some() {
            self.warning_ends = Some(now);
        }
    }

    pub fn warning_ends(&self) -> Option<f64> {
        self.warning_ends
    }

    pub fn can_postpone(&self) -> bool {
        self.postpone_unlimited || !self.postponed
    }

    /// The other saved position: standing when the desk is nearer the sitting height.
    pub fn target_for(&self, height: u16) -> Option<u16> {
        let (sit, stand) = (self.sitting?, self.standing?);
        Some(if height.abs_diff(sit) <= height.abs_diff(stand) { stand } else { sit })
    }

    fn restart(&mut self, now: f64, height: u16) {
        self.anchor = Some(height);
        self.since = now;
        self.warning_ends = None;
        self.postponed = false;
        self.postponed_until = None;
    }
}

/// Whether to stay connected: let go when nobody has used this computer for a while, unless the desk is moving.
pub fn keep_connection(idle: Option<f64>, moving: bool) -> bool {
    moving || idle.map_or(true, |i| i < RELEASE_AFTER)
}

/// Whether the notification's countdown needs new text: every 10 s, then each of the last 5 s.
/// Not every second, because KDE redraws a replaced notification visibly.
pub fn countdown_text_due(before: u32, now: u32) -> bool {
    let step = |s: u32| if s <= 5 { s } else { s.div_ceil(10) * 10 };
    step(before) != step(now)
}

/// Menu bar and tooltip text: the countdown while a warning runs, else the height.
pub fn tray_text(height: Option<&str>, countdown: Option<u32>) -> String {
    match (countdown, height) {
        (Some(s), _) => format!("↕ {}:{:02}", s / 60, s % 60),
        (None, Some(h)) => format!("↕ {h}"),
        (None, None) => "↕ –".into(),
    }
}

/// A target a little above or below the current height, kept within the desk's range.
pub fn shifted(height: u16, delta: i32) -> u16 {
    (height as i32 + delta).clamp(0, HEIGHT_MAX as i32) as u16
}

/// Whole seconds left until `ends`, rounded up.
pub fn seconds_left(ends: f64, now: f64) -> u32 {
    (ends - now).max(0.0).ceil() as u32
}

/// Some systems (KDE on Wayland) may report an idle time of 0 forever, which would always look like someone is here.
/// Idle times are trusted only after one has risen above a few seconds.
#[derive(Default)]
pub struct IdleCheck {
    rose: bool,
    /// Checks in a row without a trusted idle time.
    unknown: u32,
}

impl IdleCheck {
    pub fn check(&mut self, raw: Option<f64>) -> Option<f64> {
        self.rose |= raw.is_some_and(|i| i >= 5.0);
        let idle = raw.filter(|_| self.rose);
        self.unknown = if idle.is_none() { self.unknown + 1 } else { 0 };
        idle
    }

    /// Whether idle detection does not seem to work here. Right after the start it is only not proven yet.
    pub fn is_unavailable(&self) -> bool {
        self.unknown > 60
    }
}

/// A nudge that waited in the queue longer than this is from a button that was released long ago.
pub fn nudge_is_fresh(age: std::time::Duration) -> bool {
    age < std::time::Duration::from_millis(400)
}

/// The desk reports its position only when it changes, so a while without a report means it stands still.
pub fn current_speed(last_speed: i16, since_report: std::time::Duration) -> i16 {
    if since_report < std::time::Duration::from_millis(300) { last_speed } else { 0 }
}

/// A height typed in by the user in centimetres, as a raw desk value; `None` outside the desk's range.
pub fn raw_from_cm(cm: f64, base: u16) -> Option<u16> {
    let raw = (cm * 100.0 - base as f64).round();
    (0.0..=HEIGHT_MAX as f64).contains(&raw).then_some(raw as u16)
}

/// Whether a desk id reported by the Bluetooth task is new and should be saved. Only a change counts, so a desk
/// the user just told the app to forget is not saved again by a report that was still on its way.
pub fn remember_desk(previous: Option<&str>, current: Option<&str>) -> bool {
    current.is_some() && current != previous
}

/// Where to put the panel for a tray click at `click` (Linux, Windows): centred on the click, above it when the tray is in
/// the lower half of the screen and below it otherwise, and always fully on the monitor. All values in pixels;
/// `monitor` is (x, y, width, height).
pub fn panel_position(click: (f64, f64), panel: (f64, f64), monitor: (f64, f64, f64, f64)) -> (f64, f64) {
    const MARGIN: f64 = 8.0;
    let (mx, my, mw, mh) = monitor;
    let x = (click.0 - panel.0 / 2.0).clamp(mx + MARGIN, (mx + mw - panel.0 - MARGIN).max(mx + MARGIN));
    let y = if click.1 > my + mh / 2.0 { click.1 - panel.1 - MARGIN } else { click.1 + MARGIN };
    (x, y.clamp(my + MARGIN, (my + mh - panel.1 - MARGIN).max(my + MARGIN)))
}

/// The panel's height for `content`, so that it fits in `free` pixels of the monitor; the page scrolls if it does not.
pub fn panel_height(content: f64, free: f64, scale: f64) -> f64 {
    // The margins of `panel_position` and the invisible border on Windows.
    const AROUND: f64 = 26.0;
    content.min(free / scale - AROUND).clamp(120.0, 900.0)
}

/// A point at the right end of the taskbar, for placing the panel before the tray icon was clicked: below the free
/// area if the taskbar is at the bottom, else above it. Monitor and free area as (x, y, width, height).
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn tray_guess(monitor: (f64, f64, f64, f64), free: (f64, f64, f64, f64)) -> (f64, f64) {
    let above = free.1 - monitor.1;
    let below = (monitor.1 + monitor.3) - (free.1 + free.3);
    let x = free.0 + free.2 - 1.0;
    if below >= above { (x, monitor.1 + monitor.3 - 1.0) } else { (x, monitor.1) }
}

/// Whether a tray click came right after the panel hid on losing focus, so that click is what hid it.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn closed_by_this_click(since_hidden: std::time::Duration) -> bool {
    since_hidden < std::time::Duration::from_millis(500)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_guess_bottom_and_top_taskbar() {
        let screen = (0.0, 0.0, 2560.0, 1440.0);
        assert_eq!(tray_guess(screen, (0.0, 0.0, 2560.0, 1396.0)), (2559.0, 1439.0));
        assert_eq!(tray_guess(screen, (0.0, 44.0, 2560.0, 1396.0)), (2559.0, 0.0));
        let below = tray_guess(screen, (0.0, 0.0, 2560.0, 1396.0));
        assert_eq!(panel_position(below, (260.0, 400.0), (0.0, 0.0, 2560.0, 1396.0)), (2292.0, 988.0));
    }

    #[test]
    fn tray_click_that_hid_the_panel_does_not_reopen_it() {
        assert!(closed_by_this_click(std::time::Duration::from_millis(80)));
        assert!(!closed_by_this_click(std::time::Duration::from_secs(3)));
    }

    const SCREEN: (f64, f64, f64, f64) = (0.0, 0.0, 1920.0, 1080.0);
    const PANEL: (f64, f64) = (260.0, 400.0);

    #[test]
    fn panel_no_higher_than_the_screen() {
        assert_eq!(panel_height(763.0, 1392.0, 1.0), 763.0);
        assert_eq!(panel_height(763.0, 1008.0, 1.5), 646.0);
        assert_eq!(panel_height(2000.0, 2100.0, 1.0), 900.0);
        assert_eq!(panel_height(0.0, 1392.0, 1.0), 120.0);
    }

    #[test]
    fn panel_above_a_bottom_tray() {
        assert_eq!(panel_position((1000.0, 1060.0), PANEL, SCREEN), (870.0, 652.0));
    }

    #[test]
    fn panel_below_a_top_tray() {
        assert_eq!(panel_position((1000.0, 15.0), PANEL, SCREEN), (870.0, 23.0));
    }

    #[test]
    fn panel_stays_on_screen_at_the_right_edge() {
        assert_eq!(panel_position((1910.0, 1060.0), PANEL, SCREEN).0, 1920.0 - 260.0 - 8.0);
    }

    #[test]
    fn panel_on_a_second_monitor() {
        assert_eq!(panel_position((1930.0, 1060.0), PANEL, (1920.0, 0.0, 1920.0, 1080.0)).0, 1928.0);
    }

    #[test]
    fn remember_only_a_changed_desk() {
        assert!(remember_desk(None, Some("a")));
        assert!(remember_desk(Some("a"), Some("b")));
        assert!(!remember_desk(Some("a"), Some("a")), "same desk again, e.g. right after forgetting it");
        assert!(!remember_desk(Some("a"), None));
    }

    #[test]
    fn typed_heights() {
        assert_eq!(raw_from_cm(62.0, DEFAULT_BASE), Some(0));
        assert_eq!(raw_from_cm(74.0, DEFAULT_BASE), Some(1200));
        assert_eq!(raw_from_cm(112.5, DEFAULT_BASE), Some(5050));
        assert_eq!(raw_from_cm(127.0, DEFAULT_BASE), Some(6500));
        assert_eq!(raw_from_cm(61.9, DEFAULT_BASE), None);
        assert_eq!(raw_from_cm(127.1, DEFAULT_BASE), None);
        assert_eq!(raw_from_cm(f64::NAN, DEFAULT_BASE), None);
        assert_eq!(raw_from_cm(62.5, 6250), Some(0));
        assert_eq!(raw_from_cm(127.5, 6250), Some(6500));
        assert_eq!(raw_from_cm(62.0, 6250), None);
        assert_eq!(raw_from_cm(127.6, 6250), None);
    }

    #[test]
    fn faults() {
        assert_eq!(parse_fault(&[0x01, 0x00, 0x3B]), Some(Fault::Obstacle));
        assert_eq!(parse_fault(&[0x01, 0x00, 0x3C]), Some(Fault::Obstacle));
        assert_eq!(parse_fault(&[]), None, "recovered");
        assert_eq!(parse_fault(&[0x01, 0x00, 0x0A]), Some(Fault::Other("01 00 0A".into())));
    }

    #[test]
    fn base_height_from_the_desk() {
        assert_eq!(parse_base(&[0x01, 0x03, 0x01, 0x6A, 0x18]), Some(6250), "IDÅSEN");
        assert_eq!(parse_base(&[0x01, 0x03, 0x01, 0x01, 0x80]), None, "not set");
        assert_eq!(parse_base(&[0x01, 0x03, 0x01, 0x00, 0x00]), None);
        assert_eq!(parse_base(&[0x0B, 0x00]), None, "not supported");
        assert_eq!(parse_base(&[]), None);
    }

    #[test]
    fn silence_means_standing_still() {
        use std::time::Duration;
        assert_eq!(current_speed(300, Duration::from_millis(100)), 300);
        assert_eq!(current_speed(300, Duration::from_millis(400)), 0);
    }

    #[test]
    fn idle_untrusted_until_it_rises() {
        let mut c = IdleCheck::default();
        assert_eq!(c.check(Some(0.0)), None);
        assert_eq!(c.check(Some(2.0)), None);
        assert_eq!(c.check(Some(6.0)), Some(6.0));
        assert_eq!(c.check(Some(0.0)), Some(0.0), "trusted from then on");
        assert_eq!(c.check(None), None);
    }

    #[test]
    fn idle_counts_as_unavailable_only_after_a_minute() {
        let mut c = IdleCheck::default();
        (0..60).for_each(|_| { c.check(Some(0.0)); });
        assert!(!c.is_unavailable(), "someone typing since the start");
        c.check(Some(0.0));
        assert!(c.is_unavailable());
        c.check(Some(6.0));
        assert!(!c.is_unavailable(), "works after all");
    }

    #[test]
    fn stale_nudges_are_dropped() {
        use std::time::Duration;
        assert!(nudge_is_fresh(Duration::from_millis(100)));
        assert!(!nudge_is_fresh(Duration::from_millis(500)));
    }

    #[test]
    fn seconds_left_rounds_up() {
        assert_eq!(seconds_left(2700.0, 2640.0), 60);
        assert_eq!(seconds_left(2700.0, 2699.2), 1);
        assert_eq!(seconds_left(2700.0, 2705.0), 0);
    }

    #[test]
    fn tray_text_shows_height() {
        assert_eq!(tray_text(Some("74 cm"), None), "↕ 74 cm");
        assert_eq!(tray_text(None, None), "↕ –");
    }

    #[test]
    fn countdown_text_every_10s_then_every_second() {
        let due: Vec<u32> = (0..30).rev().filter(|&s| countdown_text_due(s + 1, s)).collect();
        assert_eq!(due, [20, 10, 5, 4, 3, 2, 1, 0]);
        assert!(countdown_text_due(21, 19), "a skipped second does not skip the update");
    }

    #[test]
    fn tray_text_shows_countdown() {
        assert_eq!(tray_text(Some("74 cm"), Some(59)), "↕ 0:59");
        assert_eq!(tray_text(None, Some(60)), "↕ 1:00");
    }

    #[test]
    fn shifted_within_range() {
        assert_eq!(shifted(1200, 100), 1300);
        assert_eq!(shifted(50, -100), 0);
        assert_eq!(shifted(6450, 100), 6500);
    }

    #[test]
    fn centimeters_range() {
        assert_eq!(centimeters(0, DEFAULT_BASE), "62 cm");
        assert_eq!(centimeters(6500, DEFAULT_BASE), "127 cm");
        assert_eq!(centimeters(5505, 6250), "118 cm");
        assert_eq!(exact_cm(1496, 6250), 77.46);
    }

    #[test]
    fn parse_sample_valid() {
        assert_eq!(parse_sample(&[0xB0, 0x04, 0x9C, 0xFF]), Some((1200, -100)));
    }

    #[test]
    fn parse_sample_short() {
        assert_eq!(parse_sample(&[1, 2]), None);
    }

    #[test]
    fn target_bytes_value() {
        assert_eq!(target_bytes(1200), [0xB0, 0x04]);
    }

    #[test]
    fn target_bytes_clamped() {
        assert_eq!(target_bytes(9999), target_bytes(6500));
        assert_eq!(target_bytes(-5), target_bytes(0));
    }

    #[test]
    fn user_id_changes_only_the_first_byte() {
        assert_eq!(user_id_command(&[0x01, 0x03, 0x00, 0xAA, 0xBB]), Some(vec![0x7F, 0x86, 0x80, 0x01, 0xAA, 0xBB]));
        assert_eq!(user_id_command(&[0x01, 0x03, 0x01, 0xAA, 0xBB]), None, "already accepted");
        assert_eq!(user_id_command(&[0x01, 0x03, 0x00, 0xAA]), None, "cut short");
        assert_eq!(user_id_command(&[0x0B, 0x00]), None, "error reply");
        assert_eq!(user_id_command(&[]), None);
    }

    #[test]
    fn memory_replies() {
        assert_eq!(memory_slots(&[0x01, 0x02, 0x23, 0x01]), Some(3), "IDÅSEN");
        assert_eq!(memory_slots(&[0x0B, 0x00]), None);
        assert_eq!(parse_memory(&[0x01, 0x05, 0x00, 0xFF, 0xFF, 0xFF, 0xFF]), Some(None));
        assert_eq!(parse_memory(&[0x01, 0x07, 0x01, 0xD8, 0x05, 0xA7, 0xAF, 0xAD, 0xFC]), Some(Some(1496)));
        assert_eq!(parse_memory(&[0x01, 0x07, 0x01, 0xFF, 0xFF, 0, 0, 0, 0]), Some(Some(HEIGHT_MAX)));
        assert_eq!(parse_memory(&[0x0B, 0x00]), None, "no such slot");
        assert_eq!(save_memory_command(1, 1496), [0x7F, 0x8A, 0x80, 0x01, 0xD8, 0x05, 0, 0, 0, 0]);
    }

    #[test]
    fn lowest_is_sitting_and_highest_standing() {
        assert_eq!(memory_heights(&[]), (None, None));
        assert_eq!(memory_heights(&[None, None, None]), (None, None));
        assert_eq!(memory_heights(&[Some(5200), Some(3000), Some(1496)]), (Some(1496), Some(5200)));
        assert_eq!(memory_heights(&[None, Some(1496), None]), (Some(1496), None));
        assert_eq!(memory_heights(&[None, Some(5200), None]), (None, Some(5200)));
    }

    #[test]
    fn saving_reuses_the_slot_or_takes_an_empty_one() {
        let empty = [None, None, None];
        assert_eq!(memory_writes(&empty, Some(1496), Some(5200)), Some(vec![(0, 1496), (1, 5200)]));
        assert_eq!(memory_writes(&[Some(1496), None, None], None, Some(5200)), Some(vec![(1, 5200)]));
        let full = [Some(5200), Some(3000), Some(1496)];
        assert_eq!(memory_writes(&full, Some(1200), None), Some(vec![(2, 1200)]), "the third one stays");
        assert_eq!(memory_writes(&full, None, Some(5000)), Some(vec![(0, 5000)]));
        let both_lower = memory_writes(&[Some(3000), Some(5200)], Some(1000), Some(2000));
        assert_eq!(both_lower, Some(vec![(0, 1000), (1, 2000)]), "new standing below the old sitting height");
        assert_eq!(memory_writes(&[Some(1496); 3], None, Some(5200)), Some(vec![(2, 5200)]), "all alike");
    }

    #[test]
    fn saving_what_would_read_back_wrong_is_refused() {
        let full = [Some(5200), Some(3000), Some(1496)];
        assert_eq!(memory_writes(&full, Some(3500), None), None, "the third position would become sitting");
        assert_eq!(memory_writes(&[Some(1496), None], None, Some(1000)), None, "standing below sitting");
        assert_eq!(memory_writes(&[Some(1496), None], None, Some(1496)), None, "same height");
        assert_eq!(memory_writes(&[], Some(1496), None), None, "no slots");
    }

    #[test]
    fn move_arrives() {
        let mut m = Move::new(1000);
        assert!(!m.is_finished(0, 0), "starting");
        assert!(!m.is_finished(500, 300), "moving");
        assert!(!m.is_finished(998, 0), "briefly still");
        assert!(!m.is_finished(998, 0), "briefly still");
        assert!(m.is_finished(998, 0), "arrived");
    }

    #[test]
    fn move_obstacle() {
        let mut m = Move::new(0);
        assert!(!m.is_finished(3000, -300));
        assert!(m.is_finished(3100, 300), "desk backs off from an obstacle");
    }

    #[test]
    fn move_stuck_after_20() {
        let mut m = Move::new(5000);
        let ticks = (1..=30).find(|_| m.is_finished(100, 0));
        assert_eq!(ticks, Some(20));
    }

    fn auto() -> AutoSwitch {
        AutoSwitch { sitting: Some(1200), standing: Some(5000), ..AutoSwitch::default() }
    }

    /// Ticks once a second; returns when and where the desk would move.
    fn run(a: &mut AutoSwitch, times: std::ops::RangeInclusive<i32>, height: u16, idle: Option<f64>) -> Option<(i32, u16)> {
        times.into_iter().find_map(|s| a.update(s as f64, height, idle).map(|t| (s, t)))
    }

    const HERE: Option<f64> = Some(0.0);

    #[test]
    fn warning_60s_before() {
        let mut a = auto();
        assert_eq!(run(&mut a, 0..=2639, 1200, HERE), None);
        assert_eq!(a.warning_ends(), None);
        assert_eq!(run(&mut a, 2640..=2640, 1200, HERE), None);
        assert_eq!(a.warning_ends(), Some(2700.0));
    }

    #[test]
    fn warning_time_moves_only_the_start_of_the_warning() {
        for (secs, starts) in [(15, 2685), (120, 2580)] {
            let mut a = AutoSwitch { warning_secs: secs as f64, ..auto() };
            run(&mut a, 0..=starts - 1, 1200, HERE);
            assert_eq!(a.warning_ends(), None, "{secs} s: not yet");
            assert_eq!(a.next_switch(1200), Some((2700.0, 5000)), "{secs} s: still 45 min in all");
            run(&mut a, starts..=starts, 1200, HERE);
            assert_eq!(a.warning_ends(), Some(2700.0), "{secs} s: warning starts");
            assert_eq!(run(&mut a, starts + 1..=4000, 1200, HERE), Some((2700, 5000)));
        }
    }

    #[test]
    fn warning_time_after_move_later() {
        let mut a = AutoSwitch { warning_secs: 120.0, ..auto() };
        run(&mut a, 0..=2600, 1200, HERE);
        a.postpone(2600.0);
        assert_eq!(a.next_switch(1200), Some((3320.0, 5000)));
        run(&mut a, 2601..=3199, 1200, HERE);
        assert_eq!(a.warning_ends(), None, "10 min of quiet");
        assert_eq!(run(&mut a, 3200..=4000, 1200, HERE), Some((3320, 5000)), "then the full warning");
    }

    #[test]
    fn warning_time_changed_during_a_warning_keeps_its_end() {
        let mut a = auto();
        run(&mut a, 0..=2650, 1200, HERE);
        a.warning_secs = 15.0;
        assert_eq!(run(&mut a, 2651..=4000, 1200, HERE), Some((2700, 5000)));
    }

    #[test]
    fn sitting_switches_after_45min() {
        let mut a = auto();
        assert_eq!(run(&mut a, 0..=4000, 1200, HERE), Some((2700, 5000)));
        assert_eq!(a.warning_ends(), None, "warning gone after the move");
    }

    #[test]
    fn standing_switches_after_20min() {
        let mut a = auto();
        assert_eq!(run(&mut a, 0..=3000, 5000, HERE), Some((1200, 1200)));
    }

    #[test]
    fn small_change_ignored() {
        let mut a = auto();
        run(&mut a, 0..=1000, 1200, HERE);
        assert_eq!(run(&mut a, 1001..=2700, 2900, HERE).map(|r| r.0), Some(2700), "17 cm is only a correction");
    }

    #[test]
    fn big_change_restarts() {
        let mut a = auto();
        run(&mut a, 0..=1000, 1200, HERE);
        assert_eq!(run(&mut a, 1001..=4000, 3300, HERE), Some((2201, 1200)));
    }

    const AWAY_IDLE: Option<f64> = Some(200.0);

    #[test]
    fn away_keeps_the_timer() {
        let mut a = auto();
        run(&mut a, 0..=999, 1200, HERE);
        assert_eq!(run(&mut a, 1000..=1500, 1200, AWAY_IDLE), None);
        assert_eq!(run(&mut a, 1501..=5000, 1200, HERE).map(|r| r.0), Some(2700), "a call without typing does not restart");
    }

    #[test]
    fn away_holds_the_move_until_back() {
        let mut a = auto();
        run(&mut a, 0..=999, 1200, HERE);
        assert_eq!(run(&mut a, 1000..=4000, 1200, AWAY_IDLE), None, "never moves while away");
        assert_eq!(a.warning_ends(), None, "no warning while away");
        assert_eq!(run(&mut a, 4001..=5000, 1200, HERE), Some((4061, 5000)), "full warning once back");
    }

    #[test]
    fn away_during_a_warning_stops_it() {
        let mut a = auto();
        run(&mut a, 0..=2650, 1200, HERE);
        assert!(a.warning_ends().is_some());
        assert_eq!(run(&mut a, 2651..=2800, 1200, AWAY_IDLE), None);
        assert_eq!(a.warning_ends(), None);
        assert_eq!(run(&mut a, 2801..=3000, 1200, HERE), Some((2861, 5000)));
    }

    #[test]
    fn released_desk_keeps_the_timer() {
        let mut a = auto();
        run(&mut a, 0..=1000, 1200, HERE);
        (1001..=2000).for_each(|s| a.hold(s as f64));
        assert_eq!(a.warning_ends(), None);
        assert_eq!(run(&mut a, 2001..=5000, 1200, HERE).map(|r| r.0), Some(2700));
    }

    #[test]
    fn gap_restarts() {
        let mut a = auto();
        run(&mut a, 0..=100, 1200, HERE);
        assert_eq!(run(&mut a, 5000..=5000, 1200, HERE), None, "no move right after a gap");
        assert_eq!(run(&mut a, 5001..=9000, 1200, HERE).map(|r| r.0), Some(7700));
    }

    #[test]
    fn postpone_once() {
        let mut a = auto();
        run(&mut a, 0..=2650, 1200, HERE);
        assert!(a.can_postpone());
        a.postpone(2650.0);
        assert!(!a.can_postpone());
        assert_eq!(a.warning_ends(), None);
        assert_eq!(run(&mut a, 2651..=3249, 1200, HERE), None);
        assert_eq!(a.warning_ends(), None, "10 min of quiet");
        assert_eq!(run(&mut a, 3250..=3250, 1200, HERE), None);
        assert_eq!(a.warning_ends(), Some(3310.0), "second warning");
        a.postpone(3260.0);
        assert_eq!(a.warning_ends(), Some(3310.0), "no second postponement");
        assert_eq!(run(&mut a, 3251..=4000, 1200, HERE).map(|r| r.0), Some(3310));
        assert!(a.can_postpone(), "next round may postpone again");
    }

    #[test]
    fn postpone_again_and_again() {
        let mut a = AutoSwitch { postpone_secs: 1800.0, postpone_unlimited: true, ..auto() };
        run(&mut a, 0..=2640, 1200, HERE);
        let mut now = 2640;
        for _ in 0..5 {
            assert!(a.can_postpone());
            a.postpone(now as f64);
            assert_eq!(run(&mut a, now + 1..=now + 1799, 1200, HERE), None);
            assert_eq!(a.warning_ends(), None, "30 min of quiet");
            now += 1800;
            run(&mut a, now..=now, 1200, HERE);
            assert_eq!(a.warning_ends(), Some(now as f64 + 60.0), "then a new warning");
        }
        a.postpone_unlimited = false;
        assert!(!a.can_postpone(), "switched off: this move was already postponed");
        assert_eq!(run(&mut a, now + 1..=now + 100, 1200, HERE), Some((now + 60, 5000)));
    }

    #[test]
    fn move_now() {
        let mut a = auto();
        run(&mut a, 0..=2650, 1200, HERE);
        a.move_now(2650.0);
        assert_eq!(run(&mut a, 2651..=2651, 1200, HERE).map(|r| r.1), Some(5000));
    }

    #[test]
    fn without_presets_never() {
        let mut a = auto();
        a.standing = None;
        assert_eq!(run(&mut a, 0..=9000, 1200, HERE), None);
    }

    #[test]
    fn without_idle_never() {
        let mut a = auto();
        assert_eq!(run(&mut a, 0..=9000, 1200, None), None);
    }

    #[test]
    fn target_is_the_other_position() {
        let a = auto();
        assert_eq!(a.target_for(1300), Some(5000));
        assert_eq!(a.target_for(4800), Some(1200));
    }

    #[test]
    fn next_switch_unknown_before_the_first_update() {
        assert_eq!(auto().next_switch(1200), None);
    }

    #[test]
    fn next_switch_after_a_restart() {
        let mut a = auto();
        run(&mut a, 0..=100, 1200, HERE);
        assert_eq!(a.next_switch(1200), Some((2700.0, 5000)), "sitting: 45 min");
        run(&mut a, 101..=200, 5000, HERE);
        assert_eq!(a.next_switch(5000), Some((101.0 + 1200.0, 1200)), "standing: 20 min from the big change");
        assert_eq!(run(&mut a, 201..=2000, 5000, HERE), Some((1301, 1200)), "update agrees");
    }

    #[test]
    fn next_switch_after_move_later() {
        let mut a = auto();
        run(&mut a, 0..=2650, 1200, HERE);
        a.postpone(2650.0);
        assert_eq!(a.next_switch(1200), Some((3310.0, 5000)));
    }

    #[test]
    fn next_switch_hidden_while_a_warning_runs() {
        let mut a = auto();
        run(&mut a, 0..=2640, 1200, HERE);
        assert_eq!(a.next_switch(1200), None);
    }

    #[test]
    fn next_switch_without_presets() {
        let mut a = auto();
        a.standing = None;
        run(&mut a, 0..=100, 1200, HERE);
        assert_eq!(a.next_switch(1200), None);
    }

    #[test]
    fn next_switch_unknown_while_away_or_idle_unknown() {
        let mut a = auto();
        run(&mut a, 0..=100, 1200, AWAY_IDLE);
        assert_eq!(a.next_switch(1200), None, "away");
        run(&mut a, 101..=200, 1200, None);
        assert_eq!(a.next_switch(1200), None, "idle unknown");
        run(&mut a, 201..=202, 1200, HERE);
        assert_eq!(a.next_switch(1200), Some((200.0 + 2700.0, 5000)), "back");
    }

    #[test]
    fn next_switch_unknown_after_a_big_change_until_the_next_update() {
        let mut a = auto();
        run(&mut a, 0..=100, 1200, HERE);
        assert_eq!(a.next_switch(3300), None);
    }

    #[test]
    fn next_switch_unknown_right_after_the_move() {
        let mut a = auto();
        run(&mut a, 0..=2700, 1200, HERE);
        assert_eq!(a.next_switch(1200), None);
    }

    #[test] fn keep_connection_active() { assert!(keep_connection(Some(10.0), false)); }
    #[test] fn keep_connection_away() { assert!(!keep_connection(Some(300.0), false)); }
    #[test] fn keep_connection_while_moving() { assert!(keep_connection(Some(9999.0), true)); }
    #[test] fn keep_connection_unknown_idle() { assert!(keep_connection(None, false)); }
}
