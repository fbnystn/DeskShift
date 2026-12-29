//! The Bluetooth connection to the desk. One task owns it and takes commands over a channel;
//! the latest state is published on a watch channel.

use crate::logic::{current_speed, nudge_is_fresh, memory_slots, parse_base, parse_fault, parse_memory, parse_sample, save_memory_command, target_bytes, user_id_command, Fault, Move, DEFAULT_BASE};
use btleplug::api::{
    Central, CentralEvent, CentralState, Characteristic, Manager as _, Peripheral as _, RetrievePeripheralsOptions,
    ScanFilter, ValueNotification, WriteType,
};
use btleplug::platform::{Adapter, Manager, Peripheral};
use futures::{Stream, StreamExt};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, watch};
use uuid::Uuid;

const fn linak(id: u16) -> Uuid {
    Uuid::from_u128(0x99fa0000_338a_1024_8a49_009c0215f78a | ((id as u128) << 96))
}
const CONTROL: Uuid = linak(0x0001);
const COMMAND: Uuid = linak(0x0002);
const ERROR: Uuid = linak(0x0003);
const DPG: Uuid = linak(0x0011);
const POSITION: Uuid = linak(0x0021);
const REFERENCE: Uuid = linak(0x0031);

const UP: [u8; 2] = [0x47, 0x00];
const DOWN: [u8; 2] = [0x46, 0x00];
const STOP: [u8; 2] = [0xFF, 0x00];
const WAKE: [u8; 2] = [0xFE, 0x00];
const REFERENCE_STOP: [u8; 2] = [0x01, 0x80];
/// Full travel takes about 20 s.
const MOVE_LIMIT: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Starting,
    Searching,
    Connecting,
    Connected,
    Paused,
    BluetoothOff,
    Unauthorized,
    Unavailable,
    PairingNeeded,
    /// Found, but refuses every connection; the search goes on.
    NotAnswering,
    Disconnected,
}

impl Status {
    /// English text, also the key for `i18n::t`.
    pub fn label(&self) -> &'static str {
        match self {
            Status::Starting => "Starting Bluetooth …",
            Status::Searching => "Looking for desk …",
            Status::Connecting => "Connecting to desk …",
            Status::Connected => "Connected",
            Status::Paused => "Paused while you are away",
            Status::BluetoothOff => "Bluetooth is turned off",
            Status::Unauthorized => "Allow Bluetooth in System Settings under Privacy & Security",
            Status::Unavailable => "Bluetooth is not available",
            Status::PairingNeeded => "Hold the Bluetooth button on the desk, then reconnect",
            Status::NotAnswering => "The desk does not answer. Remove it in the Bluetooth settings and pair it again.",
            Status::Disconnected => "Disconnected",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DeskState {
    /// The id of the desk this computer connected to, remembered so it is found again without pairing mode.
    pub id: Option<String>,
    pub height: Option<u16>,
    pub status: Status,
    pub moving: bool,
    /// The positions saved in the desk, one per slot; `None` until read or if the desk has none.
    pub memory: Option<Vec<Option<u16>>>,
    /// Height of the lowest position above the floor in 0.1 mm, as the desk reports it.
    pub base: u16,
    /// Why the last move ended early, and whether it was an automatic one; kept until the next move.
    pub fault: Option<(Fault, bool)>,
}

#[derive(Debug)]
pub enum Command {
    MoveTo { target: u16, automatic: bool },
    /// One short move; the desk halts by itself unless the next one follows. `at` is when the button sent it.
    Nudge { up: bool, at: Instant },
    Stop,
    /// Save heights in the desk's slots, counted from 0.
    SaveMemory(Vec<(usize, u16)>),
    Reconnect,
    /// Drop the remembered desk: disconnect and wait for a desk in pairing mode.
    Forget,
    Pause,
    Resume,
}

pub struct Desk {
    /// Unbounded, so a Stop is never dropped because the queue is full.
    pub commands: mpsc::UnboundedSender<Command>,
    pub state: watch::Receiver<DeskState>,
}

// shortcut: only the remembered desk is used from then on; to switch desks, remove "desk_id" from the settings file.
pub fn spawn(known: Option<String>) -> Desk {
    let (commands, rx) = mpsc::unbounded_channel();
    let (tx, state) = watch::channel(DeskState { id: known, height: None, status: Status::Starting, moving: false, memory: None, base: DEFAULT_BASE, fault: None });
    tauri::async_runtime::spawn(run(rx, tx));
    Desk { commands, state }
}

/// Why a connection ended.
enum End {
    Lost,
    Reconnect,
    Forget,
    Pause,
}

async fn run(mut commands: mpsc::UnboundedReceiver<Command>, state: watch::Sender<DeskState>) {
    let set = |status: Status| state.send_modify(|s| {
        s.status = status;
        if status != Status::Connected {
            s.height = None;
            s.moving = false;
        }
    });
    // Bluetooth may not be up yet at login, or a dongle is plugged in later: keep trying.
    let adapter = loop {
        match adapter().await {
            Ok(a) => break a,
            Err(status) => {
                set(status);
                if let Ok(None) = tokio::time::timeout(Duration::from_secs(3), commands.recv()).await {
                    return;
                }
            }
        }
    };
    let mut paused = false;
    let mut drops = 0;
    let mut refusals = 0;
    loop {
        if paused {
            set(Status::Paused);
            match commands.recv().await {
                Some(Command::Resume | Command::Reconnect) => paused = false,
                Some(Command::Forget) => forget(&state),
                Some(_) => continue,
                None => return,
            }
        }
        let end = tokio::select! {
            found = find(&adapter, &state, state.borrow().id.clone(), &mut refusals) => match found {
                Ok(p) => serve(&adapter, p, &mut commands, &state, &mut drops, &mut refusals).await,
                Err(status) => { set(status); End::Lost }
            },
            cmd = wait_for_pause(&mut commands) => cmd,
        };
        // Whatever ended the connection, the old height and "moving" no longer hold.
        state.send_modify(|s| {
            s.height = None;
            s.moving = false;
        });
        let end = if matches!(end, End::Lost) {
            if state.borrow().status == Status::Connected {
                set(Status::Disconnected);
            }
            wait_after_loss(&mut commands).await
        } else {
            end
        };
        if !matches!(end, End::Lost) {
            refusals = 0;
        }
        match end {
            End::Pause => paused = true,
            End::Forget => forget(&state),
            End::Reconnect | End::Lost => {}
        }
    }
}

fn forget(state: &watch::Sender<DeskState>) {
    state.send_modify(|s| {
        s.id = None;
        s.memory = None;
        s.base = DEFAULT_BASE;
        s.fault = None;
    });
}

/// Waits a moment before searching again. A command sent meanwhile, or during the failed connection attempt, still counts.
async fn wait_after_loss(commands: &mut mpsc::UnboundedReceiver<Command>) -> End {
    tokio::time::timeout(Duration::from_secs(2), wait_for_pause(commands)).await.unwrap_or(End::Lost)
}

/// Returns on Pause or Reconnect; other commands make no sense without a desk.
async fn wait_for_pause(commands: &mut mpsc::UnboundedReceiver<Command>) -> End {
    loop {
        match commands.recv().await {
            Some(Command::Pause) | None => return End::Pause,
            Some(Command::Reconnect) => return End::Reconnect,
            Some(Command::Forget) => return End::Forget,
            Some(_) => {}
        }
    }
}

async fn adapter() -> Result<Adapter, Status> {
    let manager = Manager::new().await.map_err(status_of)?;
    manager.adapters().await.map_err(status_of)?.into_iter().next().ok_or(Status::Unavailable)
}

fn status_of(e: btleplug::Error) -> Status {
    match e {
        btleplug::Error::PermissionDenied => Status::Unauthorized,
        _ => Status::Unavailable,
    }
}

/// Finds the desk: one this computer is already connected to, else the first that advertises the Linak service.
async fn find(adapter: &Adapter, state: &watch::Sender<DeskState>, known: Option<String>, refusals: &mut u32) -> Result<Peripheral, Status> {
    loop {
        if adapter.adapter_state().await.map_err(status_of)? == CentralState::PoweredOff {
            state.send_if_modified(|s| std::mem::replace(&mut s.status, Status::BluetoothOff) != Status::BluetoothOff);
            tokio::time::sleep(Duration::from_secs(2)).await;
            continue;
        }
        let status = status_after(*refusals, Status::Searching, cfg!(not(target_os = "macos")));
        state.send_if_modified(|s| std::mem::replace(&mut s.status, status) != status);
        let connected = RetrievePeripheralsOptions { services: Some(vec![CONTROL]), ..Default::default() };
        let connected = adapter.retrieve_peripherals(connected).await.unwrap_or_default();
        // Only the remembered desk: right after "forget", macOS may still hold its link, and taking it would undo the forget.
        if let Some(p) = connected.into_iter().find(|p| is_our_desk(&p.id().to_string(), &[], known.as_deref())) {
            return Ok(p);
        }
        // A scan left running by a pause would make BlueZ refuse the next one.
        let _ = adapter.stop_scan().await;
        // A paired desk leaves the service out of its advertisement, so scan for everything once it is known.
        let filter = if known.is_some() { ScanFilter::default() } else { ScanFilter { services: vec![CONTROL] } };
        adapter.start_scan(filter).await.map_err(status_of)?;
        for _ in 0..20 {
            tokio::time::sleep(Duration::from_millis(500)).await;
            // BlueZ merges scan filters of all programs, so check the service ourselves.
            for p in adapter.peripherals().await.map_err(status_of)? {
                if let Ok(Some(props)) = p.properties().await {
                    if is_our_desk(&p.id().to_string(), &props.services, known.as_deref()) {
                        let _ = adapter.stop_scan().await;
                        return Ok(p);
                    }
                }
            }
        }
        let _ = adapter.stop_scan().await;
        // Out of reach or connected to another computer, so pairing again would not help.
        *refusals = 0;
    }
}

/// A move to a target height that is in progress.
struct Moving {
    target: u16,
    automatic: bool,
    check: Move,
    deadline: Instant,
}

async fn serve(
    adapter: &Adapter,
    desk: Peripheral,
    commands: &mut mpsc::UnboundedReceiver<Command>,
    state: &watch::Sender<DeskState>,
    drops: &mut u32,
    refusals: &mut u32,
) -> End {
    state.send_modify(|s| s.status = status_after(*refusals, Status::Connecting, cfg!(not(target_os = "macos"))));
    let Ok(mut events) = adapter.events().await else { return End::Lost };
    let setup = async {
        desk.connect().await?;
        desk.discover_services().await?;
        Ok::<_, btleplug::Error>(())
    };
    // CoreBluetooth waits forever for a desk that another computer holds.
    let setup = tokio::time::timeout(Duration::from_secs(10), setup).await;
    if !matches!(setup, Ok(Ok(()))) {
        // On Windows this also drops the desk from the list of found ones, so it only counts again if it is still there.
        let _ = desk.disconnect().await;
        *refusals = refusals_after(*refusals, setup.is_err(), cfg!(target_os = "linux"));
        return End::Lost;
    }
    *refusals = 0;
    state.send_modify(|s| s.id = Some(desk.id().to_string()));
    let chars: HashMap<Uuid, Characteristic> = desk.characteristics().into_iter().map(|c| (c.uuid, c)).collect();
    let (Some(position), true, true) = (chars.get(&POSITION), chars.contains_key(&COMMAND), chars.contains_key(&REFERENCE)) else {
        let _ = desk.disconnect().await;
        return End::Lost;
    };
    let Ok(mut notifications) = desk.notifications().await else {
        let _ = desk.disconnect().await;
        return End::Lost;
    };
    if desk.subscribe(position).await.is_err() {
        return first_access_failed(&desk, commands, state, drops).await;
    }
    if let Some(error) = chars.get(&ERROR) {
        let _ = desk.subscribe(error).await;
    }
    if let Some(dpg) = chars.get(&DPG) {
        let _ = desk.subscribe(dpg).await;
        // Heights reported meanwhile do not matter: the position is read right after this.
        let mut ignore = |_: &[u8]| {};
        // Without a reply nothing is written: the user id cannot be restored once it is overwritten.
        match ask(&desk, &chars, &mut notifications, &mut ignore, &[0x7F, 0x86, 0x00]).await {
            Some(reply) => {
                if let Some(command) = user_id_command(&reply) {
                    ask(&desk, &chars, &mut notifications, &mut ignore, &command).await;
                }
                let base = ask(&desk, &chars, &mut notifications, &mut ignore, &[0x7F, 0x81, 0x00]).await;
                if let Some(base) = base.and_then(|reply| parse_base(&reply)) {
                    state.send_modify(|s| s.base = base);
                }
                if let Some(memory) = read_memory(&desk, &chars, &mut notifications, &mut ignore).await {
                    state.send_modify(|s| s.memory = Some(memory));
                }
            }
            None => eprintln!("DeskShift: the desk did not tell its user id"),
        }
    }
    // Speed of the last position report and when it came.
    let mut speed = (0i16, Instant::now());
    let sample = |data: &[u8], speed: &mut (i16, Instant)| {
        if let Some((height, v)) = parse_sample(data) {
            *speed = (v, Instant::now());
            state.send_modify(|s| {
                s.height = Some(height);
                s.status = Status::Connected;
            });
        }
    };
    match desk.read(position).await {
        Ok(data) => sample(&data, &mut speed),
        Err(_) => return first_access_failed(&desk, commands, state, drops).await,
    }
    *drops = 0;

    // Moves asked for while there was no connection are out of date; only a pause or reconnect still counts.
    while let Ok(command) = commands.try_recv() {
        match command {
            Command::Pause => return disconnect(&desk, &chars, End::Pause).await,
            Command::Reconnect => return disconnect(&desk, &chars, End::Reconnect).await,
            Command::Forget => return disconnect(&desk, &chars, End::Forget).await,
            _ => {}
        }
    }

    let mut moving: Option<Moving> = None;
    // After an error a held button does nothing until it is released, or it would push against the obstacle again.
    // Only a button held right now: the next press may be the one that frees the desk.
    let mut held_back = false;
    let mut last_nudge: Option<Instant> = None;
    let mut tick = tokio::time::interval(Duration::from_millis(100));
    // The tick only runs during a move; without this it would fire every missed tick at once when the next move
    // starts, and a burst of "no report yet" ends the move as stuck right away.
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let end = loop {
        tokio::select! {
            n = notifications.next() => match n {
                Some(n) if n.uuid == POSITION => sample(&n.value, &mut speed),
                Some(n) if n.uuid == ERROR => {
                    if let Some(fault) = parse_fault(&n.value) {
                        // No stop here: the desk is backing off by itself, and without further commands it halts.
                        let automatic = moving.take().is_some_and(|m| m.automatic);
                        held_back = last_nudge.is_some_and(|at| at.elapsed() < Duration::from_secs(1));
                        state.send_modify(|s| s.fault = Some((fault, automatic)));
                    }
                }
                Some(_) => {}
                None => break End::Lost,
            },
            e = events.next() => match e {
                Some(CentralEvent::DeviceDisconnected(id)) if id == desk.id() => break End::Lost,
                Some(CentralEvent::StateUpdate(CentralState::PoweredOff)) | None => break End::Lost,
                Some(_) => {}
            },
            cmd = commands.recv() => match cmd {
                Some(Command::MoveTo { target, automatic }) => {
                    held_back = false;
                    state.send_modify(|s| s.fault = None);
                    stop(&desk, &chars).await;
                    write(&desk, &chars, COMMAND, &WAKE).await;
                    // The desk only accepts a target height after a stop.
                    write(&desk, &chars, COMMAND, &STOP).await;
                    moving = Some(Moving { target, automatic, check: Move::new(target), deadline: Instant::now() + MOVE_LIMIT });
                    tick.reset();
                }
                Some(Command::Nudge { at, .. }) if held_back || !nudge_is_fresh(at.elapsed()) => {}
                Some(Command::Nudge { up, .. }) => {
                    last_nudge = Some(Instant::now());
                    state.send_if_modified(|s| s.fault.take().is_some());
                    if moving.take().is_some() {
                        stop(&desk, &chars).await;
                    }
                    write(&desk, &chars, COMMAND, if up { &UP } else { &DOWN }).await;
                }
                Some(Command::Stop) => {
                    moving = None;
                    held_back = false;
                    last_nudge = None;
                    stop(&desk, &chars).await;
                }
                Some(Command::SaveMemory(writes)) => {
                    // Waiting for replies would interrupt a move, so end it properly.
                    if moving.take().is_some() {
                        stop(&desk, &chars).await;
                    }
                    let mut on_position = |data: &[u8]| sample(data, &mut speed);
                    for (slot, height) in writes {
                        let command = save_memory_command(slot, height);
                        if ask(&desk, &chars, &mut notifications, &mut on_position, &command).await.is_none() {
                            break;
                        }
                    }
                    // Show what the desk really holds now, whatever became of the writes.
                    if let Some(memory) = read_memory(&desk, &chars, &mut notifications, &mut on_position).await {
                        state.send_modify(|s| s.memory = Some(memory));
                    }
                }
                Some(Command::Resume) => {}
                Some(Command::Reconnect) => break End::Reconnect,
                Some(Command::Forget) => break End::Forget,
                Some(Command::Pause) | None => break End::Pause,
            },
            _ = tick.tick(), if moving.is_some() => {
                let height = state.borrow().height;
                let m = moving.as_mut().unwrap();
                let speed = current_speed(speed.0, speed.1.elapsed());
                let done = Instant::now() > m.deadline || height.map_or(true, |h| m.check.is_finished(h, speed));
                if done {
                    moving = None;
                    stop(&desk, &chars).await;
                } else {
                    // No reads here: on macOS btleplug hands a pending read the next notification and the other way
                    // round, which mixes up the order of heights; the desk reports every change anyway.
                    write(&desk, &chars, REFERENCE, &target_bytes(m.target as i32)).await;
                }
            },
        }
        let is_moving = moving.is_some();
        state.send_if_modified(|s| std::mem::replace(&mut s.moving, is_moving) != is_moving);
    };
    disconnect(&desk, &chars, end).await
}

/// Reading the desk needs encryption, so this is where pairing fails, but also where a link that just dropped shows.
async fn first_access_failed(
    desk: &Peripheral,
    commands: &mut mpsc::UnboundedReceiver<Command>,
    state: &watch::Sender<DeskState>,
    drops: &mut u32,
) -> End {
    let connected = desk.is_connected().await.unwrap_or(false);
    let _ = desk.disconnect().await;
    if !needs_pairing(connected, *drops) {
        *drops += 1;
        return End::Lost;
    }
    *drops = 0;
    state.send_modify(|s| s.status = Status::PairingNeeded);
    wait_for_pause(commands).await
}

/// Whether a failed first access means pairing is missing. A dropped link is tried again, but not forever:
/// a desk may also hang up because it is not paired.
fn needs_pairing(connected: bool, earlier_drops: u32) -> bool {
    connected || earlier_drops >= 3
}

/// Counts a failed connection. BlueZ also "finds" a paired desk that is out of reach or connected to another computer;
/// connecting then times out, while a desk that refuses the pairing hangs up at once.
fn refusals_after(earlier: u32, timed_out: bool, linux: bool) -> u32 {
    if linux && timed_out { 0 } else { earlier + 1 }
}

/// What to show while trying again. Windows and Linux cannot connect to a desk whose pairing is no longer valid, for
/// example after pairing it on another system on the same computer, and give no reason.
fn status_after(refusals: u32, usual: Status, hint: bool) -> Status {
    if hint && refusals >= 3 { Status::NotAnswering } else { usual }
}

async fn disconnect(desk: &Peripheral, chars: &HashMap<Uuid, Characteristic>, end: End) -> End {
    stop(desk, chars).await;
    let _ = desk.disconnect().await;
    end
}

async fn stop(desk: &Peripheral, chars: &HashMap<Uuid, Characteristic>) {
    write(desk, chars, COMMAND, &STOP).await;
    write(desk, chars, REFERENCE, &REFERENCE_STOP).await;
}

async fn write(desk: &Peripheral, chars: &HashMap<Uuid, Characteristic>, uuid: Uuid, data: &[u8]) {
    let Some(c) = chars.get(&uuid) else { return };
    // Waiting for each write's response holds back the desk's position reports on macOS,
    // so the shown height lagged behind; write without response wherever the desk allows it.
    let kind = if c.properties.contains(btleplug::api::CharPropFlags::WRITE_WITHOUT_RESPONSE) {
        WriteType::WithoutResponse
    } else {
        WriteType::WithResponse
    };
    if let Err(e) = desk.write(c, data, kind).await {
        eprintln!("DeskShift: write {uuid} failed: {e}");
    }
}

/// Sends a request to the desk's control unit and waits for the reply. Positions reported meanwhile go to `on_position`.
async fn ask(
    desk: &Peripheral,
    chars: &HashMap<Uuid, Characteristic>,
    notifications: &mut (impl Stream<Item = ValueNotification> + Unpin),
    on_position: &mut impl FnMut(&[u8]),
    request: &[u8],
) -> Option<Vec<u8>> {
    write(desk, chars, DPG, request).await;
    let reply = async {
        loop {
            let n = notifications.next().await?;
            match n.uuid {
                DPG => return Some(n.value),
                POSITION => on_position(&n.value),
                _ => {}
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(2), reply).await.ok().flatten()
}

/// The positions saved in the desk; `None` if it has no slots or one could not be read.
async fn read_memory(
    desk: &Peripheral,
    chars: &HashMap<Uuid, Characteristic>,
    notifications: &mut (impl Stream<Item = ValueNotification> + Unpin),
    on_position: &mut impl FnMut(&[u8]),
) -> Option<Vec<Option<u16>>> {
    let slots = memory_slots(&ask(desk, chars, notifications, on_position, &[0x7F, 0x80, 0x00]).await?)?;
    let mut memory = vec![];
    for slot in 0..slots {
        memory.push(parse_memory(&ask(desk, chars, notifications, on_position, &[0x7F, 0x89 + slot, 0x00]).await?)?);
    }
    (!memory.is_empty()).then_some(memory)
}

/// A paired desk advertises without the Linak service, so once known it is recognised by its id;
/// an unknown desk only shows the service while in pairing mode.
fn is_our_desk(id: &str, services: &[Uuid], known: Option<&str>) -> bool {
    match known {
        Some(known) => id == known,
        None => services.contains(&CONTROL),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_desk_without_service() {
        assert!(is_our_desk("desk-a", &[], Some("desk-a")));
    }

    #[test]
    fn new_desk_needs_pairing_mode() {
        assert!(is_our_desk("desk-a", &[CONTROL], None));
        assert!(!is_our_desk("desk-a", &[], None));
    }

    #[test]
    fn other_desk_ignored_once_ours_is_known() {
        assert!(!is_our_desk("desk-b", &[CONTROL], Some("desk-a")));
        assert!(!is_our_desk("desk-b", &[], Some("desk-a")));
    }

    #[test]
    fn forget_during_a_failed_connection_is_kept() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        tx.send(Command::Stop).unwrap();
        tx.send(Command::Forget).unwrap();
        let end = tauri::async_runtime::block_on(wait_after_loss(&mut rx));
        assert!(matches!(end, End::Forget));
    }

    #[test]
    fn dropped_link_is_tried_again_before_asking_to_pair() {
        assert!(needs_pairing(true, 0), "still connected, so the desk refused");
        assert!(!needs_pairing(false, 0));
        assert!(!needs_pairing(false, 2));
        assert!(needs_pairing(false, 3), "a desk that hangs up every time");
    }

    #[test]
    fn hint_to_pair_again_after_three_refusals() {
        assert_eq!(status_after(0, Status::Searching, true), Status::Searching);
        assert_eq!(status_after(2, Status::Connecting, true), Status::Connecting);
        assert_eq!(status_after(3, Status::Searching, true), Status::NotAnswering);
        assert_eq!(status_after(4, Status::Connecting, true), Status::NotAnswering);
        assert_eq!(status_after(9, Status::Searching, false), Status::Searching);
    }

    #[test]
    fn a_desk_out_of_reach_is_no_refusal_on_linux() {
        assert_eq!(refusals_after(2, false, true), 3);
        assert_eq!(refusals_after(2, true, true), 0);
        assert_eq!(refusals_after(2, true, false), 3);
    }

    #[test]
    fn linak_uuids() {
        assert_eq!(CONTROL.to_string(), "99fa0001-338a-1024-8a49-009c0215f78a");
        assert_eq!(REFERENCE.to_string(), "99fa0031-338a-1024-8a49-009c0215f78a");
    }

    #[test]
    fn every_status_is_translated() {
        use Status::*;
        for s in [Starting, Searching, Connecting, Connected, Paused, BluetoothOff, Unauthorized, Unavailable, PairingNeeded, NotAnswering, Disconnected] {
            assert_ne!(crate::i18n::all().get(s.label()), None, "{:?}", s);
        }
    }
}

