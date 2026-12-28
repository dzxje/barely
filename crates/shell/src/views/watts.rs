//! Power page of quick settings: battery, mode, plan, and sleep/lid habits.
use super::quick::{choice, head, mode_name, PAD};
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::idle::Habit;
use smooth_platform::power::Mode;

fn habit_count(st: &State) -> usize {
    let h = &st.habits;
    let lid = h.lid.filter(|_| st.battery.is_some());
    h.screen.is_some() as usize + h.sleep.is_some() as usize + lid.is_some() as usize
}

pub fn height(st: &State) -> f32 {
    let battery = if st.battery.is_some() { 76.0 } else { 0.0 };
    let mode = if st.mode.is_some() { 28.0 + 40.0 + 12.0 } else { 0.0 };
    let plans = if st.plans.len() > 1 { 28.0 + st.plans.len() as f32 * 42.0 + 12.0 } else { 0.0 };
    let n = habit_count(st);
    let habits = if n > 0 {
        let seg = if st.battery.is_some() { 40.0 + 8.0 } else { 0.0 };
        seg + n as f32 * 46.0 + 8.0
    } else {
        0.0
    };
    PAD * 2.0 + 48.0 + battery + mode + plans + habits + 36.0
}

pub fn draw(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    head(ui, &mut a, tr("Power"), None);
    if let Some(b) = &st.battery {
        let mut r = a.cut_top(64.0);
        a.cut_top(12.0);
        ui.card(r);
        r = r.inset(16.0, 0.0);
        let ring = r.cut_left(44.0);
        let col = if b.percent <= 15 && !b.plugged { c.bad } else { c.good };
        ui.p.ring(ring.cx(), ring.cy(), 18.0, 4.5, b.percent as f32 / 100.0, col, c.track);
        r.cut_left(12.0);
        ui.text(&smooth_core::i18n::percent(b.percent), rect(r.x, r.cy() - 21.0, r.w, 22.0), 17.0, 600, c.text);
        let sub = if b.charging {
            tr("Charging").to_string()
        } else if b.plugged {
            tr("Plugged in").to_string()
        } else {
            b.minutes.map_or(tr("On battery").to_string(), |m| tr("{} left").replace("{}", &smooth_core::i18n::span(m as i64 * 60)))
        };
        ui.text(&sub, rect(r.x, r.cy() + 2.0, r.w, 18.0), 12.5, 400, c.dim);
    }
    if let Some(m) = st.mode {
        ui.text(tr("Mode"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
        let items: Vec<_> = [Mode::Efficiency, Mode::Balanced, Mode::Performance].into_iter().map(|x| (mode_name(x).to_string(), x == m, Act::Mode(x))).collect();
        ui.segments(a.cut_top(40.0), &items);
        a.cut_top(12.0);
    }
    if st.plans.len() > 1 {
        ui.text(tr("Plan"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
        for p in &st.plans {
            let r = a.cut_top(42.0).inset(0.0, 2.0);
            choice(ui, r, &p.name, p.active, Act::Plan(p.id));
        }
        a.cut_top(12.0);
    }
    if habit_count(st) > 0 {
        if st.battery.is_some() {
            let items = [(tr("Plugged in").to_string(), st.habits.plugged, Act::HabitsFor(true)), (tr("On battery").to_string(), !st.habits.plugged, Act::HabitsFor(false))];
            ui.segments(a.cut_top(40.0), &items);
            a.cut_top(8.0);
        }
        if let Some(v) = st.habits.screen {
            let value = span_value(v);
            let at_start = v != 0 && v <= 60;
            let at_end = v == 0;
            habit_row(ui, a.cut_top(46.0), Habit::Screen, tr("Turn off the screen after"), &value, at_start, at_end);
        }
        if let Some(v) = st.habits.sleep {
            let value = span_value(v);
            let at_start = v != 0 && v <= 60;
            let at_end = v == 0;
            habit_row(ui, a.cut_top(46.0), Habit::Sleep, tr("Sleep after"), &value, at_start, at_end);
        }
        if st.battery.is_some() {
            if let Some(v) = st.habits.lid {
                let value = lid_value(v);
                habit_row(ui, a.cut_top(46.0), Habit::Lid, tr("When the lid closes"), value, v == 0, v >= 3);
            }
        }
        a.cut_top(8.0);
    }
    ui.button(a.cut_top(36.0), None, tr("Power settings"), Kind::Normal, Act::Url("ms-settings:powersleep".into()));
}

fn span_value(v: u32) -> String {
    if v == 0 {
        tr("Never").to_string()
    } else {
        smooth_core::i18n::span(v as i64)
    }
}

fn lid_value(v: u32) -> &'static str {
    match v {
        0 => tr("Do nothing"),
        1 => tr("Sleep"),
        2 => tr("Hibernate"),
        3 => tr("Shut down"),
        _ => "–",
    }
}

fn habit_row(ui: &mut Ui, row: Rect, habit: Habit, name: &str, value: &str, at_start: bool, at_end: bool) {
    let c = ui.c;
    let r = row.inset(0.0, 2.0);
    ui.p.fill(r, 13.0, c.card);
    let mut inner = r.inset(14.0, 0.0);
    let (prev_label, next_label) = match habit {
        Habit::Lid => (tr("previous choice"), tr("next choice")),
        _ => (tr("shorter"), tr("longer")),
    };
    let right_btn = inner.cut_right(32.0);
    let val_r = inner.cut_right(96.0);
    let left_btn = inner.cut_right(32.0);
    ui.text(name, inner, 13.0, 500, c.text);
    if at_start {
        ui.p.icon(g::LEFT, left_btn, 15.0, c.faint);
    } else {
        ui.icon_button(left_btn, g::LEFT, &format!("{name}: {prev_label}"), Act::Habit(habit, false));
    }
    ui.center(value, val_r, 12.5, 600, c.text);
    if at_end {
        ui.p.icon(g::RIGHT, right_btn, 15.0, c.faint);
    } else {
        ui.icon_button(right_btn, g::RIGHT, &format!("{name}: {next_label}"), Act::Habit(habit, true));
    }
}
