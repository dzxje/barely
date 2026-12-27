//! Add a Bluetooth device page of quick settings.
use super::quick::head_to;
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::pair::{self, Ask};

pub fn height(_st: &State) -> f32 {
    440.0
}

pub fn draw(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    head_to(ui, &mut a, tr("Add a device"), Quick::Bluetooth, None);
    let foot = a.cut_bottom(36.0);
    ui.button(foot, None, tr("Bluetooth settings"), Kind::Normal, Act::Url("ms-settings:bluetooth".into()));
    a.cut_bottom(10.0);
    if let Some(ask) = &st.pair.ask {
        let card = a.cut_top(96.0);
        a.cut_top(10.0);
        ui.p.fill(card, 14.0, ui.c.card);
        let mut r = card.inset(12.0, 10.0);
        match ask {
            Ask::Same(n) => {
                ui.text(tr("Does the device show the same number?"), r.cut_top(18.0), 12.0, 400, ui.c.dim);
                ui.text(n, r.cut_top(28.0), 22.0, 600, ui.c.text);
                let two = r.cut_bottom(30.0).columns(2, 8.0);
                ui.button(two[0], None, tr("Yes, the same"), Kind::Primary, Act::PairAnswer(true));
                ui.button(two[1], None, tr("No"), Kind::Normal, Act::PairAnswer(false));
            }
            Ask::Type(n) => {
                ui.text(tr("Type this number on the device"), r.cut_top(22.0), 12.5, 400, ui.c.dim);
                ui.text(n, r, 22.0, 600, ui.c.text);
            }
        }
    }
    if st.net.bluetooth == Some(false) {
        ui.empty(a, g::BLUETOOTH, tr("Bluetooth is off"), "");
    } else if st.pair.blocked {
        ui.empty(a, g::BLUETOOTH, tr("Windows does not let us look for devices"), "");
    } else if st.pair.found.is_empty() {
        ui.empty(a, g::BLUETOOTH, tr("Looking for devices…"), tr("Put the device in pairing mode"));
    } else {
        ui.out.body = Some((a, st.pair.found.len() as f32 * 48.0));
    }
}

pub fn body(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    for d in &st.pair.found {
        let r = a.cut_top(48.0).inset(0.0, 2.0);
        let (joining, failed) = (st.pair.joining.as_ref() == Some(&d.id), st.pair.failed.as_ref() == Some(&d.id));
        let busy = st.pair.joining.is_some() && !joining;
        if !busy {
            ui.spot(r, &d.name, 12.0, if joining { Act::PairStop } else { Act::PairWith(d.id.clone()) });
        }
        let mut r = r.inset(12.0, 0.0);
        let glyph = match d.kind {
            pair::Kind::Sound => g::HEADPHONES,
            pair::Kind::Input => g::KEYBOARD,
            pair::Kind::Computer => g::SCREEN,
            pair::Kind::Phone | pair::Kind::Other => g::BLUETOOTH,
        };
        ui.p.icon(glyph, r.cut_left(20.0), 16.0, if joining { c.accent } else { c.text });
        r.cut_left(12.0);
        let (sub, col) = match () {
            _ if joining => (tr("Connecting… Click to stop"), c.dim),
            _ if busy => ("", c.dim),
            _ if failed => (tr("Could not add it. Is it in pairing mode?"), c.warn),
            _ => (tr("Click to add"), c.dim),
        };
        ui.text(&d.name, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 600, c.text);
        ui.text(sub, rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, col);
    }
}
