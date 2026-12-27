//! Accessibility page of quick settings.
use super::quick::{head, PAD};
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::Rect;
use smooth_platform::access::Aid;

pub fn height(st: &State) -> f32 {
    PAD * 2.0 + 48.0 + st.aids.len().max(1) as f32 * 46.0 + 10.0 + 36.0
}

pub fn draw(ui: &mut Ui, mut a: Rect) {
    head(ui, &mut a, tr("Accessibility"), None);
    let foot = a.cut_bottom(36.0);
    ui.button(foot, None, tr("Accessibility settings"), Kind::Normal, Act::Url("ms-settings:easeofaccess".into()));
    a.cut_bottom(10.0);
    let rows = ui.st.aids.len().max(1);
    ui.out.body = Some((a, rows as f32 * 46.0));
}

pub fn body(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    for &(aid, on) in &st.aids {
        let (glyph, name) = look(aid);
        let r = a.cut_top(46.0).inset(0.0, 2.0);
        ui.p.fill(r, 13.0, c.card);
        ui.toggle(r, 12.0, 13.0, on, name, Act::Aid(aid, !on));
        let mut row = r.inset(12.0, 0.0);
        ui.p.icon(glyph, row.cut_left(20.0), 16.0, if on { c.accent } else { c.text });
        row.cut_left(12.0);
        row.cut_right(54.0);
        ui.text(name, row, 13.0, 500, c.text);
    }
}

pub fn lit(st: &State) -> bool {
    st.aids.iter().any(|&(a, on)| on && a != Aid::Animations)
}

fn look(a: Aid) -> (char, &'static str) {
    match a {
        Aid::Magnifier => (g::SEARCH, tr("Magnifier")),
        Aid::Narrator => (g::SPEAKER, tr("Narrator")),
        Aid::Keyboard => (g::KEYBOARD, tr("On-screen keyboard")),
        Aid::Captions => (g::TEXT, tr("Live captions")),
        Aid::Filter => (g::BRUSH, tr("Colour filters")),
        Aid::Contrast => (g::SUN, tr("High contrast")),
        Aid::Sticky => (g::PIN, tr("Sticky keys")),
        Aid::Mono => (g::HEADPHONES, tr("Mono audio")),
        Aid::Animations => (g::BOLT, tr("Animation effects")),
    }
}

#[test]
fn animations_alone_do_not_light_the_tile() {
    let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, tongue: Default::default(), accent: None };
    let mut st = State::new(Default::default(), look);
    st.aids = vec![(Aid::Animations, true), (Aid::Magnifier, false)];
    assert!(!lit(&st));
    st.aids[1].1 = true;
    assert!(lit(&st));
}
