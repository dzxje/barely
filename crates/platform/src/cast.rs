//! Wireless displays (Miracast) and how the picture is spread across screens.
use crate::Post;
use std::collections::HashMap;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Devices::Enumeration::*;
use windows::Foundation::TypedEventHandler;
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS};
use windows::UI::ViewManagement::ProjectionManager;

/// How the picture is spread over the displays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spread {
    Here,
    Same,
    Wider,
    There,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sink {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cast {
    /// Windows does not let us look for displays.
    pub blocked: bool,
    pub sinks: Vec<Sink>,
    pub on: Option<String>,
    /// The id it was chosen by, if that was here.
    pub with: Option<String>,
    pub joining: Option<String>,
    pub failed: Option<String>,
    pub spread: Option<Spread>,
    pub can: Vec<Spread>,
    /// This PC shows nothing itself any more. Unless somebody says it is fine, the picture comes back soon.
    pub sure: bool,
}

#[derive(Clone, Debug)]
pub enum Cmd {
    Look,
    Rest,
    /// The displays have changed.
    Glance,
    Join(String),
    Leave,
    Spread(Spread),
    /// It is fine the way it is now.
    Keep,
}

enum Msg {
    Cmd(Cmd),
    // With the number of the search they are from.
    Added(u32, DeviceInformation),
    Updated(u32, DeviceInformationUpdate),
    Removed(u32, String),
    Quit,
}

const ALL_SPREADS: [Spread; 4] = [Spread::Here, Spread::Same, Spread::Wider, Spread::There];
const POLL_INTERVAL: Duration = Duration::from_secs(1);
const JOIN_TIMEOUT: Duration = Duration::from_secs(30);
/// After Windows says it has failed. The call is meant for moving a window of an app, which we do not have, so it may complain
/// although the display is on its way.
const DOUBT: Duration = Duration::from_secs(20);
/// How long somebody has to say that the other display really shows the picture.
const SURE: Duration = Duration::from_secs(15);

/// Whether a display path goes to a Miracast receiver.
fn is_wireless(p: &DISPLAYCONFIG_PATH_INFO) -> bool {
    p.targetInfo.outputTechnology == DISPLAYCONFIG_OUTPUT_TECHNOLOGY_MIRACAST
}

/// Active paths with every Miracast path dropped; `None` if nothing was wireless or nothing would remain.
fn without_wireless(paths: &[DISPLAYCONFIG_PATH_INFO]) -> Option<Vec<DISPLAYCONFIG_PATH_INFO>> {
    let kept: Vec<_> = paths.iter().copied().filter(|p| !is_wireless(p)).collect();
    (!kept.is_empty() && kept.len() < paths.len()).then_some(kept)
}

/// Sort nearby wireless displays by name and drop blanks and duplicates.
fn clean_sinks(raw: impl IntoIterator<Item = Sink>) -> Vec<Sink> {
    let mut out: Vec<Sink> = raw
        .into_iter()
        .filter_map(|s| {
            let name = s.name.trim().to_string();
            (!s.id.is_empty() && !name.is_empty()).then_some(Sink { id: s.id, name })
        })
        .collect();
    // Prefer `WiFiDirect#` ids when the same receiver shows up twice under one name.
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| (!a.id.starts_with("WiFiDirect#")).cmp(&(!b.id.starts_with("WiFiDirect#")))).then_with(|| a.id.cmp(&b.id)));
    let mut deduped: Vec<Sink> = Vec::with_capacity(out.len());
    for s in out {
        let low = s.name.to_lowercase();
        let seen = deduped.iter().any(|o| o.id == s.id || o.name.to_lowercase() == low);
        if !seen {
            deduped.push(s);
        }
    }
    deduped
}

/// Turn Windows' topology id into our `Spread`.
fn topology_to_spread(id: DISPLAYCONFIG_TOPOLOGY_ID) -> Option<Spread> {
    match id {
        DISPLAYCONFIG_TOPOLOGY_INTERNAL => Some(Spread::Here),
        DISPLAYCONFIG_TOPOLOGY_CLONE => Some(Spread::Same),
        DISPLAYCONFIG_TOPOLOGY_EXTEND => Some(Spread::Wider),
        DISPLAYCONFIG_TOPOLOGY_EXTERNAL => Some(Spread::There),
        _ => None,
    }
}

fn spread_flag(s: Spread) -> SET_DISPLAY_CONFIG_FLAGS {
    match s {
        Spread::Here => SDC_TOPOLOGY_INTERNAL,
        Spread::Same => SDC_TOPOLOGY_CLONE,
        Spread::Wider => SDC_TOPOLOGY_EXTEND,
        Spread::There => SDC_TOPOLOGY_EXTERNAL,
    }
}

/// Distinct connected or active targets seen in a full path list.
fn display_count(paths: &[DISPLAYCONFIG_PATH_INFO]) -> usize {
    let mut seen: Vec<(u32, i32, u32)> = vec![];
    for p in paths {
        if !p.targetInfo.targetAvailable.as_bool() && (p.flags & 1 == 0) {
            continue;
        }
        let key = (p.targetInfo.adapterId.LowPart, p.targetInfo.adapterId.HighPart, p.targetInfo.id);
        if !seen.contains(&key) {
            seen.push(key);
        }
    }
    seen.len()
}

/// Keep spread choices only when more than one display is present.
fn available_spreads(displays: usize, validated: Vec<Spread>) -> Vec<Spread> {
    if displays <= 1 || validated.len() <= 1 {
        vec![]
    } else {
        validated
    }
}

fn query_config(flags: QUERY_DISPLAY_CONFIG_FLAGS, mut topology: Option<&mut DISPLAYCONFIG_TOPOLOGY_ID>) -> Option<(Vec<DISPLAYCONFIG_PATH_INFO>, Vec<DISPLAYCONFIG_MODE_INFO>)> {
    unsafe {
        for _ in 0..3 {
            let (mut np, mut nm) = (0, 0);
            if GetDisplayConfigBufferSizes(flags, &mut np, &mut nm) != ERROR_SUCCESS {
                return None;
            }
            let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize];
            let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize];
            let topo_ptr = topology.as_deref_mut().map(|t| t as *mut DISPLAYCONFIG_TOPOLOGY_ID);
            let r = QueryDisplayConfig(flags, &mut np, paths.as_mut_ptr(), &mut nm, modes.as_mut_ptr(), topo_ptr);
            if r == ERROR_SUCCESS {
                paths.truncate(np as usize);
                modes.truncate(nm as usize);
                return Some((paths, modes));
            }
            if r != ERROR_INSUFFICIENT_BUFFER {
                return None;
            }
        }
        None
    }
}

fn target_name(t: &DISPLAYCONFIG_PATH_TARGET_INFO) -> Option<String> {
    let mut info = DISPLAYCONFIG_TARGET_DEVICE_NAME {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, size: size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32, adapterId: t.adapterId, id: t.id },
        ..Default::default()
    };
    let ok = unsafe { DisplayConfigGetDeviceInfo(&mut info.header) == 0 };
    if !ok {
        return None;
    }
    let name = crate::util::text(&info.monitorFriendlyDeviceName);
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_string())
}

fn current_spread() -> Option<Spread> {
    let mut topo = DISPLAYCONFIG_TOPOLOGY_ID::default();
    query_config(QDC_DATABASE_CURRENT, Some(&mut topo))?;
    topology_to_spread(topo)
}

fn can_spread(s: Spread) -> bool {
    unsafe { SetDisplayConfig(None, None, SDC_VALIDATE | spread_flag(s)) == 0 }
}

fn set_spread(s: Spread) -> bool {
    can_spread(s) && unsafe { SetDisplayConfig(None, None, SDC_APPLY | spread_flag(s)) == 0 }
}

/// Remove the active Miracast path while leaving the wired displays alone.
fn leave_wireless() {
    let Some((paths, modes)) = query_config(QDC_ONLY_ACTIVE_PATHS, None) else { return };
    let Some(mut kept) = without_wireless(&paths) else {
        // It is the only one that shows anything: the screen of this PC has to come back first.
        if paths.iter().any(is_wireless) {
            let _ = set_spread(Spread::Here) || set_spread(Spread::Wider);
        }
        return;
    };
    let base = SDC_USE_SUPPLIED_DISPLAY_CONFIG | SDC_ALLOW_CHANGES;
    unsafe {
        if SetDisplayConfig(Some(&kept), Some(&modes), base | SDC_VALIDATE) == 0 {
            let _ = SetDisplayConfig(Some(&kept), Some(&modes), base | SDC_APPLY);
            return;
        }
    }
    // If keeping the old mode indices fails (for instance after a clone), let Windows pick modes.
    for p in &mut kept {
        p.sourceInfo.Anonymous.modeInfoIdx = u32::MAX;
        p.targetInfo.Anonymous.modeInfoIdx = u32::MAX;
    }
    unsafe {
        if SetDisplayConfig(Some(&kept), None, base | SDC_VALIDATE) == 0 {
            let _ = SetDisplayConfig(Some(&kept), None, base | SDC_APPLY);
        }
    }
}

/// The wireless display in use and how many displays show something. Quick enough to be asked every second.
fn glance(called: Option<&str>) -> (Option<String>, usize) {
    let Some((paths, _)) = query_config(QDC_ONLY_ACTIVE_PATHS, None) else { return (None, 0) };
    let on = paths.iter().find(|p| is_wireless(p)).map(|p| match called {
        // The name it was chosen by. The one it gives itself as a monitor may be another.
        Some(n) if !n.is_empty() => n.to_string(),
        _ => target_name(&p.targetInfo).unwrap_or_default(),
    });
    (on, paths.len())
}
/// Everything about the displays. Windows has to think about this, so only when something may have changed.
fn look_closely(cast: &mut Cast, called: Option<&str>) {
    cast.on = glance(called).0;
    if cast.on.is_some() {
        cast.failed = None;
    }
    cast.spread = current_spread();
    let displays = query_config(QDC_ALL_PATHS, None).map_or(1, |(p, _)| display_count(&p));
    cast.can = if displays > 1 { available_spreads(displays, ALL_SPREADS.into_iter().filter(|&s| can_spread(s)).collect()) } else { vec![] };
}

/// Live `DeviceWatcher` for Miracast endpoints; stops and unregisters its handlers on drop.
struct Watch {
    watcher: DeviceWatcher,
    tokens: [Option<i64>; 3],
}
impl Watch {
    fn start(tx: &Sender<Msg>, round: u32) -> Result<Self> {
        let selector = ProjectionManager::GetDeviceSelector()?;
        let props: windows_collections::IIterable<HSTRING> = Vec::new().into();
        let watcher = DeviceInformation::CreateWatcherWithKindAqsFilterAndAdditionalProperties(&selector, &props, DeviceInformationKind::AssociationEndpoint)?;
        let mut w = Self { watcher, tokens: [None; 3] };
        let a = tx.clone();
        w.tokens[0] = Some(w.watcher.Added(&TypedEventHandler::<DeviceWatcher, DeviceInformation>::new(move |_, d| {
            if let Some(d) = d.as_ref() {
                let _ = a.send(Msg::Added(round, d.clone()));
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

struct Joining {
    id: String,
    name: Option<String>,
    cancel: Option<Box<dyn FnOnce()>>,
    /// Windows has given up on the call.
    broken: Box<dyn Fn() -> bool>,
    deadline: Instant,
    next_check: Instant,
}
impl Joining {
    fn cancel(&mut self) {
        if let Some(f) = self.cancel.take() {
            f();
        }
    }
}

/// Runs until the returned sender is dropped.
pub fn start(post: Post<Cast>) -> Sender<Cmd> {
    let (cmd_tx, cmd_rx) = channel::<Cmd>();
    let (tx, rx) = channel::<Msg>();
    let fwd = tx.clone();
    if let Err(e) = std::thread::Builder::new().name("cast-cmd".into()).stack_size(64 * 1024).spawn(move || {
        while let Ok(c) = cmd_rx.recv() {
            if fwd.send(Msg::Cmd(c)).is_err() {
                break;
            }
        }
        let _ = fwd.send(Msg::Quit);
    }) {
        eprintln!("cannot start cast forwarder: {e}");
    }
    let own = tx.clone();
    crate::util::thread("cast", move || {
        let mut watch: Option<Watch> = None;
        let mut devices: HashMap<String, DeviceInformation> = HashMap::new();
        let mut joining: Option<Joining> = None;
        let mut cast = Cast { sure: true, ..Default::default() };
        let mut last: Option<Cast> = None;
        let mut next_poll: Option<Instant> = None;

        // What the wireless display was called when it was chosen, and how many displays there were at the last look.
        let mut called: Option<String> = None;
        let mut shown = 0;
        // Which search this is, and how often it has been checked on.
        let (mut round, mut checks) = (0u32, 0u32);
        // What was called off may still connect until then.
        let mut unwanted: Option<Instant> = None;
        // Where to go back to, and when.
        let mut undo: Option<(Instant, Spread)> = None;
        let sync_sinks = |cast: &mut Cast, devices: &HashMap<String, DeviceInformation>| {
            cast.sinks = clean_sinks(devices.values().filter_map(|d| Some(Sink { id: d.Id().ok()?.to_string(), name: d.Name().ok()?.to_string() })));
        };
        let maybe_post = |cast: &Cast, last: &mut Option<Cast>| {
            if last.as_ref() != Some(cast) {
                *last = Some(cast.clone());
                post(cast.clone());
            }
        };

        cast.on = glance(None).0;
        maybe_post(&cast, &mut last);

        loop {
            let second = unwanted.map(|_| Instant::now() + POLL_INTERVAL);
            let wait_until = [joining.as_ref().map(|j| j.next_check), next_poll.filter(|_| joining.is_none()), second, undo.map(|u| u.0)].into_iter().flatten().min();
            let msg = match wait_until {
                Some(until) => match rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                    Ok(m) => Some(m),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => break,
                },
                None => match rx.recv() {
                    Ok(m) => Some(m),
                    Err(_) => break,
                },
            };

            match msg {
                Some(Msg::Quit) => {
                    if let Some(mut j) = joining.take() {
                        j.cancel();
                    }
                    break;
                }
                Some(Msg::Added(n, d)) => {
                    if watch.is_some() && n == round && d.Kind().is_ok_and(|k| k == DeviceInformationKind::AssociationEndpoint) {
                        if let Ok(id) = d.Id() {
                            devices.insert(id.to_string(), d);
                            sync_sinks(&mut cast, &devices);
                        }
                    }
                }
                Some(Msg::Updated(n, u)) => {
                    if watch.is_some() && n == round {
                        if let Ok(id) = u.Id() {
                            if let Some(d) = devices.get(&id.to_string()) {
                                let _ = d.Update(&u);
                                sync_sinks(&mut cast, &devices);
                            }
                        }
                    }
                }
                Some(Msg::Removed(n, id)) => {
                    // The one being connected stays, so that it can be called off.
                    if watch.is_some() && n == round && cast.joining.as_ref() != Some(&id) && devices.remove(&id).is_some() {
                        sync_sinks(&mut cast, &devices);
                    }
                }
                Some(Msg::Cmd(Cmd::Look)) => {
                    if watch.is_none() {
                        devices.retain(|id, _| cast.joining.as_ref() == Some(id));
                        sync_sinks(&mut cast, &devices);
                        cast.failed = None;
                        round = round.wrapping_add(1);
                        match Watch::start(&own, round) {
                            Ok(w) => {
                                watch = Some(w);
                                cast.blocked = false;
                                next_poll = Some(Instant::now() + POLL_INTERVAL);
                            }
                            Err(e) => {
                                eprintln!("cannot look for displays: {e}");
                                cast.blocked = true;
                            }
                        }
                    }
                    look_closely(&mut cast, called.as_deref());
                }
                Some(Msg::Cmd(Cmd::Rest)) => {
                    watch = None;
                    next_poll = None;
                    devices.retain(|id, _| cast.joining.as_ref() == Some(id));
                }
                Some(Msg::Cmd(Cmd::Glance)) => {
                    if watch.is_some() {
                        look_closely(&mut cast, called.as_deref());
                    } else {
                        cast.on = glance(called.as_deref()).0;
                    }
                }
                // One at a time, or nobody could tell which of them has come.
                Some(Msg::Cmd(Cmd::Join(_))) if joining.is_some() => {}
                Some(Msg::Cmd(Cmd::Join(id))) => {
                    (cast.failed, unwanted) = (None, None);
                    if glance(None).0.is_some() {
                        leave_wireless();
                        look_closely(&mut cast, None);
                    }
                    (called, cast.with) = (None, None);
                    cast.joining = Some(id.clone());
                    maybe_post(&cast, &mut last);

                    let started = devices.get(&id).and_then(|d| {
                        let name = d.Name().ok().map(|s| s.to_string()).filter(|s| !s.is_empty());
                        let action = ProjectionManager::StartProjectingWithDeviceInfoAsync(0, 0, d).ok()?;
                        let same = action.clone();
                        let cancel: Box<dyn FnOnce()> = Box::new(move || {
                            let _ = action.Cancel();
                        });
                        // 2 is cancelled, 3 an error.
                        let broken: Box<dyn Fn() -> bool> = Box::new(move || same.Status().is_ok_and(|s| s.0 >= 2));
                        Some((name, cancel, broken))
                    });
                    match started {
                        Some((name, cancel, broken)) => {
                            let now = Instant::now();
                            joining = Some(Joining { id, name, cancel: Some(cancel), broken, deadline: now + JOIN_TIMEOUT, next_check: now + POLL_INTERVAL });
                        }
                        None => {
                            cast.joining = None;
                            cast.failed = Some(id);
                        }
                    }
                }
                Some(Msg::Cmd(Cmd::Leave)) => {
                    if let Some(mut j) = joining.take() {
                        j.cancel();
                        unwanted = Some(Instant::now() + DOUBT);
                    }
                    cast.joining = None;
                    called = None;
                    leave_wireless();
                    look_closely(&mut cast, None);
                }
                // It is that way already, and "back" would not be where it came from.
                Some(Msg::Cmd(Cmd::Spread(Spread::There))) if cast.spread == Some(Spread::There) => {}
                Some(Msg::Cmd(Cmd::Spread(s))) => {
                    let was = cast.spread.or_else(current_spread).filter(|w| *w != Spread::There);
                    undo = None;
                    if set_spread(s) && s == Spread::There {
                        undo = Some((Instant::now() + SURE, was.unwrap_or(Spread::Wider)));
                    }
                    look_closely(&mut cast, called.as_deref());
                }
                Some(Msg::Cmd(Cmd::Keep)) => undo = None,
                None => {}
            }

            let now = Instant::now();
            if let Some((_, back)) = undo.filter(|u| now >= u.0) {
                undo = None;
                let _ = set_spread(back) || set_spread(Spread::Wider) || set_spread(Spread::Here);
                look_closely(&mut cast, called.as_deref());
            }
            cast.sure = undo.is_none();
            if let Some(until) = unwanted {
                if glance(None).0.is_some() {
                    leave_wireless();
                    look_closely(&mut cast, None);
                    unwanted = None;
                } else if now >= until {
                    unwanted = None;
                }
            }
            // Seen by chance before it was time to check: then it is time.
            if let Some(j) = joining.as_mut().filter(|_| cast.on.is_some()) {
                j.next_check = now;
            }
            if joining.as_ref().is_some_and(|j| now >= j.next_check) {
                if let Some(mut j) = joining.take() {
                    if glance(None).0.is_some() {
                        called = j.name.take();
                        (cast.joining, cast.failed, cast.with) = (None, None, Some(j.id));
                        look_closely(&mut cast, called.as_deref());
                    } else if now >= j.deadline {
                        j.cancel();
                        (cast.joining, cast.failed) = (None, Some(j.id));
                    } else {
                        if (j.broken)() {
                            j.deadline = j.deadline.min(now + DOUBT);
                        }
                        j.next_check = now + POLL_INTERVAL;
                        joining = Some(j);
                    }
                }
            }
            // Somebody may plug in or take away a display while the list is open.
            if joining.is_none() && watch.is_some() && next_poll.is_some_and(|t| now >= t) {
                let (on, n) = glance(called.as_deref());
                checks = checks.wrapping_add(1);
                // One that shows nothing yet is not counted, so now and then a closer look.
                if on != cast.on || std::mem::replace(&mut shown, n) != n || checks % 5 == 0 {
                    look_closely(&mut cast, called.as_deref());
                }
                next_poll = Some(now + POLL_INTERVAL);
            }
            if joining.is_none() && cast.on.is_none() {
                (called, cast.with) = (None, None);
            }

            maybe_post(&cast, &mut last);
        }
    });
    cmd_tx
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(adapter: u32, target: u32, tech: DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY, available: bool, active: bool) -> DISPLAYCONFIG_PATH_INFO {
        let mut p = DISPLAYCONFIG_PATH_INFO::default();
        p.targetInfo.adapterId.LowPart = adapter;
        p.targetInfo.id = target;
        p.targetInfo.outputTechnology = tech;
        p.targetInfo.targetAvailable = available.into();
        p.flags = u32::from(active);
        p
    }

    #[test]
    fn wireless_paths_are_told_from_wired_ones() {
        let wired = path(1, 10, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_HDMI, true, true);
        let panel = path(1, 11, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL, true, true);
        let tv = path(2, 20, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_MIRACAST, true, true);
        assert!(!is_wireless(&wired));
        assert!(!is_wireless(&panel));
        assert!(is_wireless(&tv));

        assert!(without_wireless(&[wired, panel]).is_none(), "nothing wireless to drop");
        assert!(without_wireless(&[tv]).is_none(), "must never apply an empty list");
        let kept = without_wireless(&[wired, tv, panel]);
        assert_eq!(kept.as_ref().map(|v| v.len()), Some(2));
        assert!(kept.iter().flatten().all(|p| !is_wireless(p)));
    }

    #[test]
    fn sinks_are_sorted_and_deduplicated() {
        let raw = vec![
            Sink { id: "WiFiDirect#22".into(), name: "  Studio TV ".into() },
            Sink { id: "Other#11".into(), name: "living room".into() },
            Sink { id: "WiFiDirect#11".into(), name: "Living Room".into() },
            Sink { id: "WiFiDirect#22".into(), name: "Studio TV".into() },
            Sink { id: "WiFiDirect#33".into(), name: "   ".into() },
            Sink { id: "".into(), name: "Nameless Id".into() },
            Sink { id: "WiFiDirect#44".into(), name: "Bedroom".into() },
        ];
        assert_eq!(
            clean_sinks(raw),
            vec![
                Sink { id: "WiFiDirect#44".into(), name: "Bedroom".into() },
                Sink { id: "WiFiDirect#11".into(), name: "Living Room".into() },
                Sink { id: "WiFiDirect#22".into(), name: "Studio TV".into() },
            ]
        );
    }

    #[test]
    fn topology_ids_map_to_spreads() {
        assert_eq!(topology_to_spread(DISPLAYCONFIG_TOPOLOGY_INTERNAL), Some(Spread::Here));
        assert_eq!(topology_to_spread(DISPLAYCONFIG_TOPOLOGY_CLONE), Some(Spread::Same));
        assert_eq!(topology_to_spread(DISPLAYCONFIG_TOPOLOGY_EXTEND), Some(Spread::Wider));
        assert_eq!(topology_to_spread(DISPLAYCONFIG_TOPOLOGY_EXTERNAL), Some(Spread::There));
        assert_eq!(topology_to_spread(DISPLAYCONFIG_TOPOLOGY_ID(0)), None);
        assert_eq!(topology_to_spread(DISPLAYCONFIG_TOPOLOGY_ID(16)), None);

        assert_eq!(spread_flag(Spread::Here), SDC_TOPOLOGY_INTERNAL);
        assert_eq!(spread_flag(Spread::Same), SDC_TOPOLOGY_CLONE);
        assert_eq!(spread_flag(Spread::Wider), SDC_TOPOLOGY_EXTEND);
        assert_eq!(spread_flag(Spread::There), SDC_TOPOLOGY_EXTERNAL);
    }

    #[test]
    fn one_display_has_no_spread_choices() {
        let a1 = path(1, 1, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL, true, true);
        let a2 = path(1, 1, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL, true, false);
        let gone = path(1, 2, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_HDMI, false, false);
        let ext = path(1, 3, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EXTERNAL, true, false);
        assert_eq!(display_count(&[a1, a2, gone]), 1);
        assert_eq!(display_count(&[a1, a2, gone, ext]), 2);

        let all = ALL_SPREADS.to_vec();
        assert_eq!(available_spreads(1, all.clone()), vec![]);
        assert_eq!(available_spreads(2, vec![Spread::Here]), vec![]);
        assert_eq!(available_spreads(2, all.clone()), all);
    }
}
