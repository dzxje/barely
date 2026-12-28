//! Quick settings: what the status island grows into.
use super::bar::{battery_glyph, net_glyph, percent, volume_glyph};
use super::{aids, pairing, watts};
use crate::state::*;
use crate::ui::*;
use smooth_core::date::minutes;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::cast::{Sink, Spread};
use smooth_platform::power::Mode;
use std::rc::Rc;

const W: f32 = 384.0;
pub(super) const PAD: f32 = 16.0;
const TRAY_COLS: usize = 8;

fn tray(st: &State) -> Vec<usize> {
    st.tray.iter().enumerate().filter(|(_, i)| st.in_tray(i)).map(|(i, _)| i).collect()
}

fn tray_label(st: &State, i: usize) -> String {
    let tip = &st.tray[i].tip;
    if tip.is_empty() {
        tr("App in the background").to_string()
    } else {
        tip.replace(['\r', '\n'], " ")
    }
}

pub(super) fn toggle_pin(key: String) -> Act {
    Act::Set(Rc::new(move |cfg| cfg.bar.toggle_tray_pin(&key)))
}

pub(super) fn tray_icon(ui: &mut Ui, i: usize, q: Rect) {
    let tip = tray_label(ui.st, i);
    let s = ui.spot(q, &tip, 11.0, Act::Tray(i));
    s.alt = Act::TrayMenu(i);
    s.tip = Some(tip);
    ui.picture(&IconRef::File(format!("tray:{i}")), q.center(16.0, 16.0));
}
/// Screens to show brightness sliders for, with the panel's own screen first.
fn brightness(st: &State, ctx: Ctx) -> Vec<&smooth_platform::power::Screen> {
    st.screens.iter().filter(|s| s.monitor == ctx.monitor).chain(st.screens.iter().filter(|s| s.monitor != ctx.monitor)).collect()
}

#[test]
fn brightness_never_controls_a_different_screen() {
    let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
    let mut st = State::new(Default::default(), look);
    let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
    st.screens.push(smooth_platform::power::Screen { monitor: 2, level: 0.5 });
    let list = brightness(&st, ctx);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].monitor, 2);
    st.screens.push(smooth_platform::power::Screen { monitor: 1, level: 0.3 });
    let list = brightness(&st, ctx);
    assert_eq!(list.iter().map(|s| s.monitor).collect::<Vec<_>>(), vec![1, 2]);
    assert_eq!(list[0].level, 0.3);
    assert_eq!(list[1].level, 0.5);
}

pub fn size(st: &State, ctx: Ctx, q: Quick) -> (f32, f32) {
    let h = match q {
        Quick::Main => {
            let sliders = 1.0 + st.screens.len() as f32;
            let n = tray(st).len().div_ceil(TRAY_COLS) as f32;
            PAD * 2.0 + 2.0 * 62.0 + 8.0 + 12.0 + sliders * 48.0 + 2.0 * 66.0 + 8.0 + 12.0 + if n > 0.0 { 28.0 + n * 42.0 + 8.0 } else { 0.0 } + 36.0
        }
        Quick::Wifi | Quick::Bluetooth => 440.0,
        Quick::Pair => pairing::height(st),
        Quick::Tray => (PAD * 2.0 + 48.0 + tray(st).len().max(1) as f32 * 46.0).min(500.0),
        Quick::Sound => (PAD * 2.0 + 48.0 + 28.0 + st.sound.devices.len() as f32 * 44.0 + 44.0 + session_height(st)).min(620.0),
        Quick::Cast => (PAD * 2.0 + 48.0 + spreads(st) + 28.0 + sinks(st).max(150.0) + 46.0).min(620.0),
        Quick::Night => PAD * 2.0 + 48.0 + 28.0 + 38.0 + 26.0 + 14.0 + 36.0,
        Quick::Awake => PAD * 2.0 + 48.0 + STAYS.len() as f32 * 44.0 + 40.0,
        Quick::Power => watts::height(st),
        Quick::Access => aids::height(st).min(560.0),
    };
    (W, h.min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui, q: Quick) {
    let a = ui.p.area().inset(PAD, PAD);
    match q {
        Quick::Main => main(ui, a),
        Quick::Tray => {
            let mut a = a;
            head(ui, &mut a, tr("Show on the bar"), None);
            let n = tray(ui.st).len();
            if n == 0 {
                ui.center(tr("No tray icons"), a, 13.0, 400, ui.c.dim);
            } else {
                ui.out.body = Some((a, n as f32 * 46.0));
            }
        }
        Quick::Wifi => wifi(ui, a),
        Quick::Bluetooth => bluetooth(ui, a),
        Quick::Pair => pairing::draw(ui, a),
        Quick::Sound => {
            let mut a = a;
            head(ui, &mut a, tr("Sound"), None);
            let st = ui.st;
            ui.out.body = Some((a, 28.0 + st.sound.devices.len() as f32 * 44.0 + 44.0 + session_height(st)));
        }
        Quick::Power => watts::draw(ui, a),
        Quick::Access => aids::draw(ui, a),
        Quick::Cast => cast(ui, a),
        Quick::Night => night(ui, a),
        Quick::Awake => awake(ui, a),
    }
}

pub(super) fn head(ui: &mut Ui, a: &mut Rect, title: &str, switch: Option<(bool, Act)>) {
    head_to(ui, a, title, Quick::Main, switch);
}

pub(super) fn head_to(ui: &mut Ui, a: &mut Rect, title: &str, back: Quick, switch: Option<(bool, Act)>) {
    let mut h = a.cut_top(36.0);
    a.cut_top(12.0);
    ui.icon_button(h.cut_left(34.0).center(32.0, 32.0), g::BACK, tr("Back"), Act::Open(What::Quick(back)));
    h.cut_left(8.0);
    if let Some((on, act)) = switch {
        ui.toggle(h.cut_right(46.0), 0.0, 12.0, on, title, act);
    }
    ui.text(title, h, 15.0, 600, ui.c.text);
}

/// A wide tile: the left part switches, the arrow leads further.
#[allow(clippy::too_many_arguments)]
fn wide(ui: &mut Ui, r: Rect, glyph: char, title: &str, sub: &str, on: bool, act: Act, more: Option<Act>) {
    let c = ui.c;
    ui.p.fill(r, 17.0, if on { c.accent.alpha(0.24) } else { c.card });
    let s = ui.spot(r, &format!("{title}: {sub}"), 17.0, act);
    s.role = Role::Toggle(on);
    let mut a = r.inset(11.0, 0.0);
    let i = a.cut_left(36.0).center(36.0, 36.0);
    ui.p.circle(i.cx(), i.cy(), 18.0, if on { c.accent } else { c.track });
    ui.p.icon(glyph, i, 16.0, if on { c.on_accent } else { c.text });
    a.cut_left(10.0);
    if let Some(m) = more {
        let b = a.cut_right(22.0);
        ui.p.icon(g::RIGHT, b, 11.0, c.dim);
        ui.spot(rect(b.x - 6.0, r.y, r.right() - b.x + 6.0, r.h), &format!("{title}: {}", tr("more")), 17.0, m);
    }
    ui.text(title, rect(a.x, a.cy() - 18.0, a.w, 18.0), 13.0, 600, c.text);
    ui.text(sub, rect(a.x, a.cy() + 1.0, a.w, 16.0), 11.5, 400, c.dim);
}

fn small(ui: &mut Ui, r: Rect, glyph: char, label: &str, on: Option<bool>, act: Act) {
    let c = ui.c;
    let lit = on == Some(true);
    ui.p.fill(r, 15.0, if lit { c.accent } else { c.card });
    ui.p.icon(glyph, rect(r.x, r.y + 9.0, r.w, 24.0), 17.0, if lit { c.on_accent } else { c.text });
    // A long word gets a little smaller before it is cut.
    let room = r.w - 4.0;
    let size = (10.8 * room / ui.p.measure(label, 10.8, 400).max(1.0)).clamp(9.6, 10.8);
    ui.center(label, rect(r.x + 2.0, r.bottom() - 25.0, room, 16.0), size, 400, if lit { c.on_accent } else { c.dim });
    let opens = matches!(act, Act::Open(_));
    let s = ui.spot(r, label, 15.0, act);
    if let Some(v) = on.filter(|_| !opens) {
        s.role = Role::Toggle(v);
    }
}

pub fn mode_name(m: Mode) -> &'static str {
    match m {
        Mode::Efficiency => tr("Efficiency"),
        Mode::Balanced => tr("Balanced"),
        Mode::Performance => tr("Performance"),
    }
}

fn main(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let n = &st.net;
    let row = a.cut_top(62.0).columns(2, 8.0);
    let name = if n.name.is_empty() { tr("Not connected") } else { &n.name };
    match n.wifi {
        Some(on) if n.wireless || n.name.is_empty() => {
            wide(ui, row[0], if on { net_glyph(st) } else { g::WIFI[0] }, "Wi-Fi", if on { name } else { tr("Off") }, on, Act::Wifi(!on), Some(Act::Open(What::Quick(Quick::Wifi))))
        }
        w => wide(
            ui,
            row[0],
            net_glyph(st),
            tr("Network"),
            name,
            n.online,
            if w.is_some() { Act::Open(What::Quick(Quick::Wifi)) } else { Act::Url("ms-settings:network".into()) },
            w.map(|_| Act::Open(What::Quick(Quick::Wifi))),
        ),
    }
    let bt = n.bluetooth.unwrap_or(false);
    let sub = match n.devices.iter().find(|d| d.connected) {
        _ if n.bluetooth.is_none() => tr("Not available"),
        _ if !bt => tr("Off"),
        Some(d) => &d.name,
        None => tr("On"),
    };
    wide(ui, row[1], g::BLUETOOTH, "Bluetooth", sub, bt, Act::Bluetooth(!bt), n.bluetooth.map(|_| Act::Open(What::Quick(Quick::Bluetooth))));
    a.cut_top(8.0);
    let row = a.cut_top(62.0).columns(2, 8.0);
    let out = st.sound.devices.iter().find(|d| d.id == st.sound.device);
    wide(
        ui,
        row[0],
        if out.is_some_and(|d| d.headphones) { g::HEADPHONES } else { g::SPEAKER },
        tr("Sound"),
        out.map_or(tr("No output"), |d| &d.name),
        !st.sound.muted && out.is_some(),
        Act::Mute,
        Some(Act::Open(What::Quick(Quick::Sound))),
    );
    let plan = st.mode.map(mode_name).or(st.plans.iter().find(|p| p.active).map(|p| p.name.as_str())).unwrap_or("");
    let saver = st.battery.is_some_and(|b| b.saver) || st.mode == Some(Mode::Efficiency);
    wide(ui, row[1], if saver { g::LEAF } else { g::SPEED }, tr("Power"), plan, saver, Act::Open(What::Quick(Quick::Power)), Some(Act::Open(What::Quick(Quick::Power))));
    a.cut_top(12.0);
    for s in brightness(st, ui.ctx) {
        let here = s.monitor == ui.ctx.monitor;
        let glyph = if here { g::SUN } else { g::SCREEN };
        let label = if here { tr("Brightness") } else { tr("Brightness of the other screen") };
        ui.slider(a.cut_top(38.0), s.level, Some(glyph), label, Slide::Brightness(s.monitor));
        a.cut_top(10.0);
    }
    let mut volume = a.cut_top(38.0);
    let button = volume.cut_right(38.0);
    volume.cut_right(6.0);
    ui.slider(volume, if st.sound.muted { 0.0 } else { st.sound.volume }, Some(volume_glyph(st)), tr("Volume"), Slide::Volume);
    a.cut_top(10.0);

    let label = tr("Volume mixer");
    let toggle = ui.icon_button(button, if st.mixer { g::UP } else { g::DOWN }, label, Act::Mixer);
    toggle.role = Role::Toggle(st.mixer);
    toggle.tip = Some(label.into());

    // Use the tile area so the volume control and the tray stay under the pointer.
    let mut tiles = a.cut_top(152.0);
    if st.mixer {
        ui.text(label, tiles.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
        tiles.cut_bottom(12.0);
        ui.out.body = Some((tiles, session_height(st)));
    } else {
        shortcuts(ui, tiles);
    }
    let icons = tray(st);
    if !icons.is_empty() {
        let mut heading = a.cut_top(28.0).inset(4.0, 0.0);
        let label = tr("Pin icons");
        let width = ui.p.measure(label, 13.0, 600) + 40.0;
        ui.button(heading.cut_right(width), Some(g::PIN), label, Kind::Normal, Act::Open(What::Quick(Quick::Tray)));
        ui.text(tr("In the background"), heading, 12.5, 600, c.dim);
        for row in icons.chunks(TRAY_COLS) {
            for (i, r) in row.iter().zip(a.cut_top(42.0).columns(TRAY_COLS, 0.0)) {
                tray_icon(ui, *i, r.center(38.0, 38.0));
            }
        }
        a.cut_top(8.0);
    }
    let mut foot = a.cut_top(36.0);
    ui.icon_button(foot.cut_right(36.0), g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power)));
    ui.icon_button(foot.cut_right(36.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General)));
    ui.icon_button(foot.cut_right(36.0), g::LOCK, tr("Lock"), Act::Session(Session::Lock));
    if let Some(m) = st.listening().first() {
        // The same as on the bar: a click turns the microphone off and on.
        let off = st.sound.mic == Some(true);
        let says = if off { tr("Microphone is off").to_string() } else { tr("{} is listening").replace("{}", &st.app_name(m)) };
        if st.sound.mic.is_some() {
            let wide = (ui.p.measure(&says, 12.5, 400) + 46.0).min(foot.w);
            let s = ui.spot(rect(foot.x - 8.0, foot.y, wide, foot.h), &says, 11.0, Act::MicMute(!off));
            s.tip = Some(if off { tr("Click to turn it on") } else { tr("Click to mute") }.into());
        }
        ui.p.icon(if off { g::MIC_OFF } else { g::MIC }, foot.cut_left(20.0), 14.0, if off { c.bad } else { c.warn });
        foot.cut_left(6.0);
        ui.text(&says, foot, 12.5, 400, c.dim);
    } else if let Some(b) = &st.battery {
        ui.p.icon(battery_glyph(b), foot.cut_left(24.0), 18.0, c.text);
        foot.cut_left(6.0);
        let left = b.minutes.map(|m| format!(" · {}", smooth_core::i18n::span(m as i64 * 60))).unwrap_or_default();
        ui.text(&(smooth_core::i18n::percent(b.percent) + &left), foot, 12.5, 400, c.dim);
    }
}

fn shortcuts(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let focus = st.timer.as_ref().is_some_and(|t| t.focus);
    let mic = st.sound.mic;
    let tiles: [(char, &str, Option<bool>, Act); 10] = [
        (g::BELL, tr("Quiet"), Some(st.cfg.alerts.do_not_disturb), Act::Set(Rc::new(|c| c.alerts.do_not_disturb ^= true))),
        (g::FOCUS, tr("Focus"), Some(focus), if focus { Act::TimerStop } else { Act::Focus }),
        (g::BRUSH, if c.dark { tr("Dark") } else { tr("Light") }, Some(c.dark), {
            let dark = c.dark;
            Act::Set(Rc::new(move |c| c.look.theme = if dark { smooth_core::config::Theme::Light } else { smooth_core::config::Theme::Dark }))
        }),
        (g::PICTURE, tr("Capture"), None, Act::Url("ms-screenclip:".into())),
        (g::PICKER, tr("Colour picker"), None, Act::ColorPicker),
        match st.night {
            Some(n) => (g::NIGHT, tr("Night light"), Some(n.on), Act::NightLight(!n.on)),
            None => (g::NIGHT, tr("Night light"), None, Act::Url("ms-settings:nightlight".into())),
        },
        match mic {
            Some(off) => (if off { g::MIC_OFF } else { g::MIC }, if off { tr("Mic off") } else { tr("Mute mic") }, Some(off), Act::MicMute(!off)),
            None => (g::MIC, tr("No mic"), None, Act::Url("ms-settings:sound".into())),
        },
        (g::CUP, tr("Keep awake"), Some(st.awake.is_some()), if st.awake.is_some() { Act::Awake(Stay::No) } else { Act::Open(What::Quick(Quick::Awake)) }),
        (g::CAST, tr("Cast"), Some(st.cast.on.is_some()), Act::Open(What::Quick(Quick::Cast))),
        (g::ACCESS, tr("Accessibility"), Some(aids::lit(st)), Act::Open(What::Quick(Quick::Access))),
    ];
    let mut it = tiles.into_iter();
    for _ in 0..2 {
        for r in a.cut_top(66.0).columns(5, 6.0) {
            if let Some((gl, l, on, act)) = it.next() {
                let night = matches!(act, Act::NightLight(_));
                let awake = matches!(act, Act::Awake(_));
                small(ui, r, gl, l, on, act);
                if let Some(s) = ui.out.spots.last_mut().filter(|_| night) {
                    s.alt = Act::Open(What::Quick(Quick::Night));
                    s.tip = Some(tr("Right-click to choose how warm").into());
                }
                if let Some(s) = ui.out.spots.last_mut().filter(|_| awake) {
                    s.alt = Act::Open(What::Quick(Quick::Awake));
                    s.tip = Some(tr("Right-click to choose how long").into());
                }
            }
        }
        a.cut_top(8.0);
    }
}

fn wifi(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let on = st.net.wifi.unwrap_or(false);
    head(ui, &mut a, "Wi-Fi", st.net.wifi.map(|on| (on, Act::Wifi(!on))));
    let mut foot = a.cut_bottom(36.0);
    if on {
        let refresh = foot.cut_left(132.0);
        foot.cut_left(8.0);
        if st.net.scanning {
            ui.button(refresh, None, tr("Refreshing…"), Kind::Quiet, Act::None).glow = None;
        } else {
            ui.button(refresh, Some(g::REFRESH), tr("Refresh"), Kind::Normal, Act::RefreshWifi);
        }
    }
    ui.button(foot, None, tr("Network settings"), Kind::Normal, Act::Url("ms-settings:network-wifi".into()));
    a.cut_bottom(10.0);
    if !on {
        ui.empty(a, g::WIFI[0], tr("Wi-Fi is off"), "");
    } else if st.net.blocked {
        ui.empty(rect(a.x, a.y, a.w, a.h - 40.0), g::PLACE, tr("Windows hides the network list"), tr("Allow location access for desktop apps"));
        ui.button(rect(a.cx() - 90.0, a.bottom() - 110.0, 180.0, 34.0), None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-location".into()));
    } else if st.net.networks.is_empty() {
        ui.empty(a, g::WIFI[4], tr("Looking for networks…"), "");
    } else {
        let ask = st.wifi_ask.is_some() as u8 as f32 * 46.0;
        ui.out.body = Some((a, st.net.networks.len() as f32 * 48.0 + ask));
    }
}

fn bluetooth(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let on = st.net.bluetooth.unwrap_or(false);
    head(ui, &mut a, "Bluetooth", st.net.bluetooth.map(|on| (on, Act::Bluetooth(!on))));
    let foot = a.cut_bottom(36.0);
    ui.button(foot, Some(g::ADD), tr("Add a device"), Kind::Normal, Act::Open(What::Quick(Quick::Pair)));
    a.cut_bottom(10.0);
    if !on {
        ui.empty(a, g::BLUETOOTH, tr("Bluetooth is off"), "");
    } else if st.net.devices.is_empty() {
        ui.empty(a, g::BLUETOOTH, tr("No paired devices"), "");
    } else {
        ui.out.body = Some((a, st.net.devices.len() as f32 * 48.0));
    }
}

const STAYS: [Stay; 4] = [Stay::Minutes(30), Stay::Minutes(60), Stay::Minutes(120), Stay::On];

fn awake(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    head(ui, &mut a, tr("Keep awake"), st.awake.map(|_| (true, Act::Awake(Stay::No))));
    // Without a charger it has to end by itself.
    let free = st.battery.is_none_or(|b| b.plugged);
    for s in STAYS {
        let r = a.cut_top(44.0).inset(0.0, 2.0);
        let name = match s {
            Stay::Minutes(30) => tr("30 minutes"),
            Stay::Minutes(60) => tr("1 hour"),
            Stay::Minutes(_) => tr("2 hours"),
            _ => tr("Until I turn it off"),
        };
        let on = st.awake.is_some_and(|a| a.how == s);
        let can = free || s != Stay::On;
        ui.p.fill(r, 13.0, if on { c.accent.alpha(0.24) } else { c.card });
        let mut q = r.inset(14.0, 0.0);
        if on {
            ui.p.icon(g::CHECK, q.cut_right(18.0), 13.0, c.accent);
            if let Some((_, end)) = st.awake.and_then(|a| a.until) {
                ui.right(&tr("until {}").replace("{}", &st.clock(minutes(end))), q.cut_right(110.0), 12.0, 400, c.dim);
                q.cut_right(8.0);
            }
        }
        ui.text(name, q, 13.0, 600, if can { c.text } else { c.faint });
        if can {
            ui.spot(r, name, 13.0, Act::Awake(s)).role = Role::Radio(on);
        }
    }
    a.cut_top(8.0);
    ui.text(if free { tr("Ends when the charger is unplugged") } else { tr("On battery only for a while") }, a.cut_top(20.0).inset(4.0, 0.0), 11.5, 400, c.faint);
}

fn night(ui: &mut Ui, mut a: Rect) {
    use smooth_core::night::{COOLEST, WARMEST};
    let n = ui.st.night;
    head(ui, &mut a, tr("Night light"), n.map(|n| (n.on, Act::NightLight(!n.on))));
    let foot = a.cut_bottom(36.0);
    ui.button(foot, None, tr("Schedule"), Kind::Normal, Act::Url("ms-settings:nightlight".into()));
    let Some(n) = n else { return };
    ui.text(tr("How warm"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, ui.c.dim);
    let v = (COOLEST - n.warmth.clamp(WARMEST, COOLEST)) as f32 / (COOLEST - WARMEST) as f32;
    ui.slider(a.cut_top(38.0), v, Some(g::NIGHT), tr("How warm"), Slide::Warmth);
    let r = a.cut_top(26.0).inset(4.0, 0.0);
    ui.text(tr("Barely"), r, 11.5, 400, ui.c.faint);
    ui.right(tr("Like candlelight"), r, 11.5, 400, ui.c.faint);
}

/// How tall the ways to use a second display are, if there is one.
fn spreads(st: &State) -> f32 {
    match st.cast.can.len() {
        0 | 1 => 0.0,
        n => 28.0 + n as f32 * 42.0 + 12.0,
    }
}
/// How tall the wireless displays are.
fn sinks(st: &State) -> f32 {
    let c = &st.cast;
    c.on.is_some() as u8 as f32 * 54.0 + others(st).count() as f32 * 48.0
}
/// Those that could be used instead of the one in use.
fn others(st: &State) -> impl Iterator<Item = &Sink> {
    let c = &st.cast;
    let same = |s: &Sink| c.with.as_ref() == Some(&s.id) || c.on.as_ref().is_some_and(|n| n.trim().to_lowercase() == s.name.to_lowercase());
    c.sinks.iter().filter(move |s| !same(s))
}
fn cast(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    head(ui, &mut a, tr("Cast"), None);
    let foot = a.cut_bottom(36.0);
    a.cut_bottom(10.0);
    if st.cast.failed.is_some() {
        // Only when ours has not worked, and only if somebody wants to.
        let two = foot.columns(2, 8.0);
        ui.button(two[0], None, tr("Try with Windows"), Kind::Normal, Act::Url("ms-settings-connectabledevices:devicediscovery".into()));
        ui.button(two[1], None, tr("Display settings"), Kind::Normal, Act::Url("ms-settings:display".into()));
    } else {
        ui.button(foot, None, tr("Display settings"), Kind::Normal, Act::Url("ms-settings:display".into()));
    }
    if st.cast.can.len() > 1 {
        ui.text(tr("Second display"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, ui.c.dim);
        for s in &st.cast.can {
            let name = match s {
                Spread::Here => tr("Only this screen"),
                Spread::Same => tr("The same on both"),
                Spread::Wider => tr("One wide desktop"),
                Spread::There => tr("Only the other screen"),
            };
            let mut r = a.cut_top(42.0).inset(0.0, 2.0);
            if *s == Spread::There && !st.cast.sure && st.cast.spread == Some(*s) {
                let label = tr("Keep it");
                let w = ui.p.measure(label, 13.0, 600) + 26.0;
                ui.button(r.cut_right(w), None, label, Kind::Primary, Act::SpreadKeep);
                r.cut_right(8.0);
                ui.text(tr("Goes back in 15 seconds"), r.inset(14.0, 0.0), 13.0, 600, ui.c.text);
                continue;
            }
            choice(ui, r, name, st.cast.spread == Some(*s), Act::Spread(*s));
        }
        a.cut_top(12.0);
    }
    ui.text(tr("Wireless displays"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, ui.c.dim);
    if sinks(st) > 0.0 {
        ui.out.body = Some((a, sinks(st)));
    } else if st.net.wifi == Some(false) {
        ui.empty(a, g::WIFI[0], tr("Wi-Fi is off"), tr("Wireless displays need Wi-Fi"));
    } else if !st.cast.blocked {
        ui.empty(a, g::CAST, tr("Looking for displays…"), tr("Open screen mirroring on the TV"));
    } else {
        ui.empty(a, g::CAST, tr("Windows does not let us look for displays"), "");
    }
}

pub(super) fn choice(ui: &mut Ui, r: Rect, label: &str, on: bool, act: Act) {
    let c = ui.c;
    ui.p.fill(r, 12.0, if on { c.accent.alpha(0.22) } else { c.card });
    let mut a = r.inset(14.0, 0.0);
    if on {
        ui.p.icon(g::CHECK, a.cut_right(20.0), 13.0, c.accent);
    }
    ui.text(label, a, 13.0, if on { 600 } else { 400 }, c.text);
    ui.spot(r, label, 12.0, act).role = Role::Radio(on);
}

pub fn body(ui: &mut Ui, q: Quick) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    match q {
        Quick::Tray => {
            for i in tray(st) {
                let r = a.cut_top(46.0).inset(0.0, 2.0);
                let key = st.tray[i].pin_key.clone();
                let label = tray_label(st, i);
                let on = st.cfg.bar.tray_pins.contains(&key);
                ui.p.fill(r, 13.0, c.card);
                ui.toggle(r, 12.0, 13.0, on, &label, toggle_pin(key));
                let mut row = r.inset(12.0, 0.0);
                ui.picture(&IconRef::File(format!("tray:{i}")), row.cut_left(22.0).center(16.0, 16.0));
                row.cut_left(10.0);
                row.cut_right(54.0);
                ui.text(&label, row, 13.0, 500, c.text);
            }
        }
        Quick::Wifi => {
            for w in &st.net.networks {
                let r = a.cut_top(48.0).inset(0.0, 2.0);
                let ask = w.secure && !w.known;
                ui.spot(r, &w.ssid, 12.0, if w.connected { Act::Disconnect } else { Act::Connect(w.ssid.clone(), ask) }).role = Role::Radio(w.connected);
                let mut r = r.inset(12.0, 0.0);
                ui.p.icon(g::WIFI[(w.signal as usize / 25).clamp(1, 4)], r.cut_left(20.0), 16.0, if w.connected { c.accent } else { c.text });
                r.cut_left(12.0);
                if w.secure {
                    ui.p.icon(g::LOCK, r.cut_right(18.0), 11.0, c.faint);
                }
                if w.connected {
                    ui.text(&w.ssid, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 600, c.text);
                    ui.text(tr("Connected"), rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.dim);
                } else if st.net.failed.as_deref() == Some(&w.ssid) {
                    ui.text(&w.ssid, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 400, c.text);
                    ui.text(tr("Could not connect"), rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.warn);
                } else {
                    ui.text(&w.ssid, r, 13.0, 400, c.text);
                }
                if st.wifi_ask.as_deref() == Some(&w.ssid) {
                    let mut f = a.cut_top(46.0).inset(0.0, 4.0);
                    ui.button(f.cut_right(90.0), None, tr("Connect"), Kind::Primary, Act::Submit(Field::WifiPassword));
                    f.cut_right(8.0);
                    ui.field(f, Field::WifiPassword, tr("Password"), Some(g::KEY), 13.0);
                }
            }
        }
        Quick::Bluetooth => {
            for d in &st.net.devices {
                let r = a.cut_top(48.0).inset(0.0, 2.0);
                if d.audio && st.net.joining.is_none() {
                    ui.spot(r, &d.name, 12.0, Act::Device(d.name.clone(), !d.connected)).role = Role::Toggle(d.connected);
                }
                let mut r = r.inset(12.0, 0.0);
                ui.p.icon(g::BLUETOOTH, r.cut_left(20.0), 15.0, if d.connected { c.accent } else { c.dim });
                r.cut_left(12.0);
                if let Some(b) = d.battery {
                    ui.right(&smooth_core::i18n::percent(b), r.cut_right(44.0), 12.5, 600, c.dim);
                }
                let (sub, col) = match () {
                    _ if st.net.joining.as_deref() == Some(&d.name) => (if d.connected { tr("Disconnecting…") } else { tr("Connecting…") }, c.dim),
                    _ if st.net.refused.as_deref() == Some(&d.name) => (if d.connected { tr("Could not disconnect") } else { tr("Could not connect. Is it on and nearby?") }, c.warn),
                    _ if d.audio && d.connected => (tr("Connected. Click to disconnect"), c.dim),
                    _ if d.audio => (tr("Click to connect"), c.dim),
                    _ if d.connected => (tr("Connected"), c.dim),
                    _ => (tr("Paired"), c.dim),
                };
                ui.text(&d.name, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 600, c.text);
                ui.text(sub, rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, col);
            }
        }
        Quick::Cast => {
            if let Some(name) = &st.cast.on {
                let name = if name.is_empty() { tr("Wireless display") } else { name };
                let mut r = a.cut_top(54.0).inset(0.0, 2.0);
                ui.p.fill(r, 12.0, c.accent.alpha(0.22));
                r = r.inset(12.0, 0.0);
                let label = tr("Disconnect");
                let w = ui.p.measure(label, 13.0, 600) + 26.0;
                ui.button(r.cut_right(w).center(w, 32.0), None, label, Kind::Normal, Act::CastStop).detail = name.into();
                ui.p.icon(g::CAST, r.cut_left(20.0), 16.0, c.accent);
                r.cut_left(12.0);
                ui.text(name, rect(r.x, r.cy() - 19.0, r.w - 8.0, 20.0), 13.0, 600, c.text);
                ui.text(tr("Shows your screen"), rect(r.x, r.cy(), r.w - 8.0, 16.0), 11.5, 400, c.dim);
            }
            for s in others(st) {
                let r = a.cut_top(48.0).inset(0.0, 2.0);
                let (joining, failed) = (st.cast.joining.as_ref() == Some(&s.id), st.cast.failed.as_ref() == Some(&s.id));
                // A second click while it is being connected calls it off. Until then the others have to wait.
                let busy = st.cast.joining.is_some() && !joining;
                if !busy {
                    ui.spot(r, &s.name, 12.0, if joining { Act::CastStop } else { Act::CastTo(s.id.clone()) });
                }
                let mut r = r.inset(12.0, 0.0);
                ui.p.icon(g::CAST, r.cut_left(20.0), 16.0, if joining { c.accent } else { c.text });
                r.cut_left(12.0);
                let (sub, col) = match () {
                    _ if joining => (tr("Connecting… Click to stop"), c.dim),
                    _ if busy => ("", c.dim),
                    _ if failed => (tr("Could not connect. Is it on and ready?"), c.warn),
                    _ => (tr("Click to show your screen there"), c.dim),
                };
                ui.text(&s.name, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 600, c.text);
                ui.text(sub, rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, col);
            }
        }
        Quick::Sound => {
            ui.text(tr("Play through"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
            for d in &st.sound.devices {
                let r = a.cut_top(44.0).inset(0.0, 2.0);
                choice(ui, r, &d.name, d.id == st.sound.device, Act::Output(d.id.clone()));
            }
            a.cut_top(12.0);
            ui.text(tr("Apps"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
            a.cut_top(4.0);
            sessions(ui, a);
        }
        Quick::Access => aids::body(ui, a),
        Quick::Pair => pairing::body(ui, a),
        Quick::Main if st.mixer => sessions(ui, a),
        _ => {}
    }
}

fn session_height(st: &State) -> f32 {
    st.sound.sessions.len().max(1) as f32 * 56.0
}

fn sessions(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    if st.sound.sessions.is_empty() {
        ui.text(tr("Nothing is playing"), a.cut_top(40.0).inset(4.0, 0.0), 13.0, 400, c.faint);
    }
    for s in &st.sound.sessions {
        let mut r = a.cut_top(56.0).inset(4.0, 2.0);
        let name = if s.exe.is_empty() { tr("System sounds").to_string() } else { st.app_name(&s.exe) };
        let i = r.cut_left(32.0).center(30.0, 30.0);
        if s.exe.is_empty() {
            ui.p.icon(g::SPEAKER, i, 18.0, c.dim);
        } else {
            ui.picture(&IconRef::App(s.exe.clone()), i);
        }
        ui.spot(i, &format!("{} {name}", if s.muted { tr("Unmute") } else { tr("Mute") }), 9.0, Act::MuteApp(s.exe.clone(), !s.muted)).role = Role::Toggle(s.muted);
        r.cut_left(12.0);
        let mut top = r.cut_top(24.0);
        ui.right(&if s.muted { tr("Muted").to_string() } else { percent(s.volume) }, top.cut_right(64.0), 11.5, 400, c.dim);
        ui.text(&name, top, 12.5, 600, c.text);
        let line = r.cut_top(18.0);
        let v = if s.muted { 0.0 } else { s.volume };
        let b = rect(line.x, line.cy() - 3.0, line.w, 6.0);
        ui.p.fill(b, 3.0, c.track);
        ui.p.fill(rect(b.x, b.y, (b.w * v).max(6.0), 6.0), 3.0, c.accent);
        ui.p.circle(b.x + 6.0 + (b.w - 12.0) * v, b.cy(), 7.0, c.accent.mix(c.text, 0.35));
        let s = ui.spot(line, &name, 0.0, Act::Slide(Slide::App(s.exe.clone())));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixer_keeps_volume_and_tray_in_place() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let closed = size(&st, ctx, Quick::Main);
        st.mixer = true;
        assert_eq!(size(&st, ctx, Quick::Main), closed);
        assert_eq!(session_height(&st), 56.0);
        st.sound.sessions = vec![smooth_platform::audio::Session { exe: String::new(), volume: 0.5, muted: false, playing: true }; 10];
        assert_eq!(size(&st, ctx, Quick::Main), closed);
        assert_eq!(session_height(&st), 560.0);
    }
}
