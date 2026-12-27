//! Finding nearby Bluetooth devices and pairing with them.
use crate::Post;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Devices::Bluetooth::*;
use windows::Devices::Enumeration::*;
use windows::Foundation::{Deferral, IReference, TypedEventHandler};

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub id: String,
    pub name: String,
    pub kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Sound,
    Phone,
    Computer,
    Input,
    Other,
}

/// Question asked while pairing.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// Does the device show this number too?
    Same(String),
    /// Type this number on the device.
    Type(String),
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Pairing {
    pub found: Vec<Found>,
    /// Id of the device being paired.
    pub joining: Option<String>,
    pub ask: Option<Ask>,
    /// Id of the device that failed to pair.
    pub failed: Option<String>,
    /// Name of the device just paired.
    pub done: Option<String>,
    /// Windows does not let us look for Bluetooth devices.
    pub blocked: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Look,
    Rest,
    Pair(String),
    Answer(bool),
    Cancel,
}

enum Msg {
    Cmd(Cmd),
    /// With the search round and whether it came from the classic Bluetooth watcher.
    Added(u32, bool, DeviceInformation),
    Updated(u32, DeviceInformationUpdate),
    Removed(u32, String),
    Kind(u32, String, Kind),
    Ask(u32, Ask, Option<Sender<bool>>),
    Finished(u32, String, String, bool),
    Quit,
}

const PRESENT: &HSTRING = h!("System.Devices.Aep.IsPresent");
const ANSWER_TIMEOUT: Duration = Duration::from_secs(30);
const KIND_TIMEOUT: Duration = Duration::from_millis(800);

/// Turn a Bluetooth major device class number into our `Kind`.
fn kind_from_major(major: i32) -> Kind {
    match major {
        1 => Kind::Computer,
        2 => Kind::Phone,
        4 => Kind::Sound,
        5 => Kind::Input,
        _ => Kind::Other,
    }
}

struct RawDevice {
    id: String,
    name: String,
    kind: Kind,
    classic: bool,
}

/// Sort nearby devices by name, drop blanks, and keep one entry per name (classic before LE).
fn clean_found(raw: impl IntoIterator<Item = RawDevice>) -> Vec<Found> {
    let mut out: Vec<RawDevice> = raw
        .into_iter()
        .filter_map(|d| {
            let name = d.name.trim().to_string();
            (!d.id.is_empty() && !name.is_empty()).then_some(RawDevice { id: d.id, name, kind: d.kind, classic: d.classic })
        })
        .collect();
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| (!a.classic).cmp(&(!b.classic))).then_with(|| a.id.cmp(&b.id)));
    let mut deduped: Vec<Found> = Vec::with_capacity(out.len());
    for d in out {
        let low = d.name.to_lowercase();
        let seen = deduped.iter().any(|o| o.id == d.id || o.name.to_lowercase() == low);
        if !seen {
            deduped.push(Found { id: d.id, name: d.name, kind: d.kind });
        }
    }
    deduped
}

fn is_present(d: &DeviceInformation) -> bool {
    d.Properties().ok().and_then(|p| p.Lookup(PRESENT).ok()).and_then(|v| v.cast::<IReference<bool>>().ok()?.Value().ok()).unwrap_or(true)
}

/// Ask Windows for the class of a classic Bluetooth device without waiting long.
fn classic_kind(id: &str) -> Kind {
    let Ok(op) = BluetoothDevice::FromIdAsync(&HSTRING::from(id)) else { return Kind::Other };
    let deadline = Instant::now() + KIND_TIMEOUT;
    loop {
        match op.Status().map(|s| s.0) {
            Ok(0) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(25)),
            Ok(1) => break,
            _ => {
                let _ = op.Cancel();
                return Kind::Other;
            }
        }
    }
    let Ok(dev) = op.GetResults() else { return Kind::Other };
    let Ok(cod) = dev.ClassOfDevice() else { return Kind::Other };
    let Ok(major) = cod.MajorClass() else { return Kind::Other };
    kind_from_major(major.0)
}

/// Live `DeviceWatcher` for unpaired Bluetooth endpoints; stops and unregisters its handlers on drop.
struct Watch {
    watcher: DeviceWatcher,
    tokens: [Option<i64>; 3],
}
impl Watch {
    fn start(selector: &HSTRING, classic: bool, tx: &Sender<Msg>, round: u32) -> Result<Self> {
        let props: windows_collections::IIterable<HSTRING> = vec![PRESENT.clone()].into();
        let watcher = DeviceInformation::CreateWatcherWithKindAqsFilterAndAdditionalProperties(selector, &props, DeviceInformationKind::AssociationEndpoint)?;
        let mut w = Self { watcher, tokens: [None; 3] };
        let a = tx.clone();
        w.tokens[0] = Some(w.watcher.Added(&TypedEventHandler::<DeviceWatcher, DeviceInformation>::new(move |_, d| {
            if let Some(d) = d.as_ref() {
                let _ = a.send(Msg::Added(round, classic, d.clone()));
            }
            Ok(())
        }))?);
        let b = tx.clone();
        w.tokens[1] = Some(w.watcher.Updated(&TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(move |_, u| {
            if let Some(u) = u.as_ref() {
                let _ = b.send(Msg::Updated(round, u.clone()));
            }
            Ok(())
        }))?);
        let c = tx.clone();
        w.tokens[2] = Some(w.watcher.Removed(&TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(move |_, u| {
            if let Some(u) = u.as_ref() {
                if let Ok(id) = u.Id() {
                    let _ = c.send(Msg::Removed(round, id.to_string()));
                }
            }
            Ok(())
        }))?);
        w.watcher.Start()?;
        Ok(w)
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        if matches!(self.watcher.Status(), Ok(DeviceWatcherStatus::Started | DeviceWatcherStatus::EnumerationCompleted)) {
            let _ = self.watcher.Stop();
        }
        if let Some(t) = self.tokens[0] {
            let _ = self.watcher.RemoveAdded(t);
        }
        if let Some(t) = self.tokens[1] {
            let _ = self.watcher.RemoveUpdated(t);
        }
        if let Some(t) = self.tokens[2] {
            let _ = self.watcher.RemoveRemoved(t);
        }
    }
}

/// Always finishes a pairing deferral even if the handler exits early.
struct CompleteOnDrop(Deferral);
impl Drop for CompleteOnDrop {
    fn drop(&mut self) {
        let _ = self.0.Complete();
    }
}

struct Seen {
    info: DeviceInformation,
    classic: bool,
    kind: Kind,
}

/// How to call off an attempt, once it has begun.
type Stop = Arc<Mutex<Option<Box<dyn FnOnce() + Send>>>>;

struct Attempt {
    seq: u32,
    answer: Option<Sender<bool>>,
    cancelled: Arc<AtomicBool>,
    cancel: Stop,
}
impl Attempt {
    fn stop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
        if let Some(ans) = self.answer.take() {
            let _ = ans.send(false);
        }
        if let Ok(mut slot) = self.cancel.lock() {
            if let Some(f) = slot.take() {
                f();
            }
        }
    }
}

/// Runs custom pairing on its own thread so the worker still hears commands.
fn run_pair(seq: u32, id: String, name: String, info: Option<DeviceInformation>, tx: Sender<Msg>, cancelled: Arc<AtomicBool>, cancel: Stop) {
    let info = match info {
        Some(d) => d,
        None => match DeviceInformation::CreateFromIdAsync(&HSTRING::from(&id)).and_then(|op| op.join()) {
            Ok(d) => d,
            Err(_) => {
                let _ = tx.send(Msg::Finished(seq, id, name, false));
                return;
            }
        },
    };
    let name = if name.is_empty() { info.Name().map(|s| s.to_string().trim().to_string()).unwrap_or_default() } else { name };
    let Ok(custom) = info.Pairing().and_then(|p| p.Custom()) else {
        let _ = tx.send(Msg::Finished(seq, id, name, false));
        return;
    };
    let handler_tx = tx.clone();
    let Ok(token) = custom.PairingRequested(&TypedEventHandler::<DeviceInformationCustomPairing, DevicePairingRequestedEventArgs>::new(move |_, args| {
        let Some(args) = args.as_ref() else { return Ok(()) };
        let Ok(kind) = args.PairingKind() else { return Ok(()) };
        match kind {
            DevicePairingKinds::ConfirmOnly => {
                let _ = args.Accept();
            }
            DevicePairingKinds::DisplayPin => {
                let pin = args.Pin().map(|s| s.to_string()).unwrap_or_default();
                let _ = handler_tx.send(Msg::Ask(seq, Ask::Type(pin), None));
                let _ = args.Accept();
            }
            DevicePairingKinds::ConfirmPinMatch => {
                let pin = args.Pin().map(|s| s.to_string()).unwrap_or_default();
                let Ok(deferral) = args.GetDeferral() else { return Ok(()) };
                let guard = CompleteOnDrop(deferral);
                let (ans_tx, ans_rx) = channel::<bool>();
                if handler_tx.send(Msg::Ask(seq, Ask::Same(pin), Some(ans_tx))).is_err() {
                    return Ok(());
                }
                let args = args.clone();
                crate::util::thread("pair-ask", move || {
                    let _guard = guard;
                    // Never accept a number the user has not confirmed.
                    if matches!(ans_rx.recv_timeout(ANSWER_TIMEOUT), Ok(true)) {
                        let _ = args.Accept();
                    }
                });
            }
            _ => {}
        }
        Ok(())
    })) else {
        let _ = tx.send(Msg::Finished(seq, id, name, false));
        return;
    };

    let ok = if cancelled.load(Ordering::Acquire) {
        false
    } else {
        let kinds = DevicePairingKinds::ConfirmOnly | DevicePairingKinds::ConfirmPinMatch | DevicePairingKinds::DisplayPin;
        match custom.PairAsync(kinds) {
            Ok(op) => {
                let cancel_op = op.clone();
                if let Ok(mut slot) = cancel.lock() {
                    *slot = Some(Box::new(move || {
                        let _ = cancel_op.Cancel();
                    }));
                }
                if cancelled.load(Ordering::Acquire) {
                    let _ = op.Cancel();
                    false
                } else {
                    op.join().and_then(|r| r.Status()).is_ok_and(|s| s == DevicePairingResultStatus::Paired || s == DevicePairingResultStatus::AlreadyPaired)
                }
            }
            Err(_) => false,
        }
    };
    let _ = custom.RemovePairingRequested(token);
    let _ = tx.send(Msg::Finished(seq, id, name, ok));
}

/// Runs until the returned sender is dropped.
pub fn start(post: Post<Pairing>) -> Sender<Cmd> {
    let (cmd_tx, cmd_rx) = channel::<Cmd>();
    let (tx, rx) = channel::<Msg>();
    let fwd = tx.clone();
    if let Err(e) = std::thread::Builder::new().name("pair-cmd".into()).stack_size(64 * 1024).spawn(move || {
        while let Ok(c) = cmd_rx.recv() {
            if fwd.send(Msg::Cmd(c)).is_err() {
                break;
            }
        }
        let _ = fwd.send(Msg::Quit);
    }) {
        eprintln!("cannot start pair forwarder: {e}");
    }

    let own = tx.clone();
    let kind_round = Arc::new(AtomicU32::new(0));
    let (kind_tx, kind_rx) = channel::<(u32, String)>();
    {
        let kind_round = Arc::clone(&kind_round);
        let kind_out = tx.clone();
        crate::util::thread("pair-kind", move || {
            while let Ok((round, id)) = kind_rx.recv() {
                if kind_round.load(Ordering::Relaxed) != round {
                    continue;
                }
                let kind = classic_kind(&id);
                if kind != Kind::Other && kind_round.load(Ordering::Relaxed) == round {
                    let _ = kind_out.send(Msg::Kind(round, id, kind));
                }
            }
        });
    }

    crate::util::thread("pair", move || {
        let mut watchers: Vec<Watch> = Vec::new();
        let mut devices: HashMap<String, Seen> = HashMap::new();
        let mut active: Option<Attempt> = None;
        let mut state = Pairing::default();
        let mut last: Option<Pairing> = None;
        let (mut round, mut attempt_seq) = (0u32, 0u32);

        let sync_found = |state: &mut Pairing, devices: &HashMap<String, Seen>| {
            state.found = clean_found(
                devices
                    .values()
                    .filter(|s| is_present(&s.info))
                    .filter_map(|s| Some(RawDevice { id: s.info.Id().ok()?.to_string(), name: s.info.Name().ok()?.to_string(), kind: s.kind, classic: s.classic })),
            );
        };
        let maybe_post = |state: &Pairing, last: &mut Option<Pairing>| {
            if last.as_ref() != Some(state) {
                *last = Some(state.clone());
                post(state.clone());
            }
        };

        maybe_post(&state, &mut last);

        while let Ok(msg) = rx.recv() {
            match msg {
                Msg::Quit => {
                    if let Some(mut a) = active.take() {
                        a.stop();
                    }
                    break;
                }
                Msg::Added(n, classic, d) => {
                    if !watchers.is_empty() && n == round {
                        if let Ok(id) = d.Id() {
                            let id = id.to_string();
                            let kind = devices.get(&id).map_or(Kind::Other, |s| s.kind);
                            let ask_kind = classic && kind == Kind::Other;
                            devices.insert(id.clone(), Seen { info: d, classic, kind });
                            if ask_kind {
                                let _ = kind_tx.send((round, id));
                            }
                            sync_found(&mut state, &devices);
                        }
                    }
                }
                Msg::Updated(n, u) => {
                    if !watchers.is_empty() && n == round {
                        if let Ok(id) = u.Id() {
                            if let Some(seen) = devices.get(&id.to_string()) {
                                let _ = seen.info.Update(&u);
                                sync_found(&mut state, &devices);
                            }
                        }
                    }
                }
                Msg::Removed(n, id) => {
                    if !watchers.is_empty() && n == round && state.joining.as_ref() != Some(&id) && devices.remove(&id).is_some() {
                        sync_found(&mut state, &devices);
                    }
                }
                Msg::Kind(n, id, kind) => {
                    if !watchers.is_empty() && n == round {
                        if let Some(seen) = devices.get_mut(&id) {
                            if seen.kind != kind {
                                seen.kind = kind;
                                sync_found(&mut state, &devices);
                            }
                        }
                    }
                }
                Msg::Ask(seq, ask, answer) => {
                    if let Some(a) = active.as_mut().filter(|a| a.seq == seq) {
                        if let Some(prev) = std::mem::replace(&mut a.answer, answer) {
                            let _ = prev.send(false);
                        }
                        state.ask = Some(ask);
                    }
                }
                Msg::Finished(seq, id, name, ok) => {
                    if active.as_ref().is_some_and(|a| a.seq == seq) {
                        active = None;
                        state.joining = None;
                        state.ask = None;
                        if ok {
                            let done_name = if name.is_empty() { id.clone() } else { name };
                            let low = done_name.to_lowercase();
                            devices.remove(&id);
                            devices.retain(|_, s| s.info.Name().ok().is_none_or(|n| n.to_string().trim().to_lowercase() != low));
                            sync_found(&mut state, &devices);
                            state.done = Some(done_name);
                            state.failed = None;
                        } else {
                            state.failed = Some(id);
                            state.done = None;
                        }
                    }
                }
                Msg::Cmd(Cmd::Look) => {
                    state.failed = None;
                    state.done = None;
                    if watchers.is_empty() {
                        devices.retain(|id, _| state.joining.as_ref() == Some(id));
                        sync_found(&mut state, &devices);
                        round = round.wrapping_add(1);
                        kind_round.store(round, Ordering::Relaxed);
                        let mut started = Vec::new();
                        let mut last_err = None;
                        for (sel, classic) in [(BluetoothDevice::GetDeviceSelectorFromPairingState(false), true), (BluetoothLEDevice::GetDeviceSelectorFromPairingState(false), false)] {
                            match sel.and_then(|s| Watch::start(&s, classic, &own, round)) {
                                Ok(w) => started.push(w),
                                Err(e) => last_err = Some(e),
                            }
                        }
                        if started.is_empty() {
                            if let Some(e) = last_err {
                                eprintln!("cannot look for bluetooth devices: {e}");
                            }
                            state.blocked = true;
                        } else {
                            watchers = started;
                            state.blocked = false;
                        }
                    }
                }
                Msg::Cmd(Cmd::Rest) => {
                    watchers.clear();
                    round = round.wrapping_add(1);
                    kind_round.store(round, Ordering::Relaxed);
                    if let Some(mut a) = active.take() {
                        a.stop();
                    }
                    devices.clear();
                    state = Pairing::default();
                }
                // Only one pairing attempt at a time.
                Msg::Cmd(Cmd::Pair(_)) if active.is_some() => {}
                Msg::Cmd(Cmd::Pair(id)) => {
                    state.failed = None;
                    state.done = None;
                    state.ask = None;
                    state.joining = Some(id.clone());
                    maybe_post(&state, &mut last);

                    attempt_seq = attempt_seq.wrapping_add(1);
                    let seq = attempt_seq;
                    let info = devices.get(&id).map(|s| s.info.clone());
                    let name = info.as_ref().and_then(|d| d.Name().ok()).map(|s| s.to_string().trim().to_string()).unwrap_or_default();
                    let cancelled = Arc::new(AtomicBool::new(false));
                    let cancel = Arc::new(Mutex::new(None));
                    active = Some(Attempt { seq, answer: None, cancelled: Arc::clone(&cancelled), cancel: Arc::clone(&cancel) });
                    let out = own.clone();
                    crate::util::thread("pair-join", move || {
                        run_pair(seq, id, name, info, out, cancelled, cancel);
                    });
                }
                Msg::Cmd(Cmd::Answer(yes)) => {
                    if let Some(a) = active.as_mut() {
                        if let Some(ans) = a.answer.take() {
                            let _ = ans.send(yes);
                            state.ask = None;
                        }
                    }
                }
                Msg::Cmd(Cmd::Cancel) => {
                    if let Some(mut a) = active.take() {
                        a.stop();
                        state.joining = None;
                        state.ask = None;
                    }
                }
            }

            maybe_post(&state, &mut last);
        }
    });
    cmd_tx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn found_devices_are_sorted_and_deduplicated() {
        let raw = vec![
            RawDevice { id: "le#2".into(), name: "  WH-1000XM4 ".into(), kind: Kind::Other, classic: false },
            RawDevice { id: "cl#2".into(), name: "wh-1000xm4".into(), kind: Kind::Sound, classic: true },
            RawDevice { id: "cl#1".into(), name: "Keychron".into(), kind: Kind::Input, classic: true },
            RawDevice { id: "le#1".into(), name: "Keychron".into(), kind: Kind::Other, classic: false },
            RawDevice { id: "le#3".into(), name: "   ".into(), kind: Kind::Other, classic: false },
            RawDevice { id: "".into(), name: "Nameless Id".into(), kind: Kind::Other, classic: true },
            RawDevice { id: "cl#1".into(), name: "Keychron".into(), kind: Kind::Input, classic: true },
            RawDevice { id: "le#4".into(), name: "AirPods".into(), kind: Kind::Other, classic: false },
        ];
        assert_eq!(
            clean_found(raw),
            vec![
                Found { id: "le#4".into(), name: "AirPods".into(), kind: Kind::Other },
                Found { id: "cl#1".into(), name: "Keychron".into(), kind: Kind::Input },
                Found { id: "cl#2".into(), name: "wh-1000xm4".into(), kind: Kind::Sound },
            ]
        );
    }

    #[test]
    fn major_class_numbers_map_to_kinds() {
        assert_eq!(kind_from_major(1), Kind::Computer);
        assert_eq!(kind_from_major(2), Kind::Phone);
        assert_eq!(kind_from_major(4), Kind::Sound);
        assert_eq!(kind_from_major(5), Kind::Input);
        for other in [-1, 0, 3, 6, 7, 8, 9, 31, 99] {
            assert_eq!(kind_from_major(other), Kind::Other);
        }
    }
}
