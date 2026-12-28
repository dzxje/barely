//! The settings behave like a window: they stay when something else is clicked, can be moved, and put away.
use crate::app::App;
use crate::overlay::{Panel, Slot};
use crate::state::*;
use crate::views::topic;
use crate::win;
use smooth_core::Rect;
use smooth_platform::wins;

impl App {
    /// Open the settings, at the page where they were put away.
    pub fn settings(&mut self) {
        self.open(What::Settings(self.st.tucked.unwrap_or(Page::General)), None, None);
    }
    pub fn open_window(&mut self, page: Page, monitor: Option<isize>) {
        // Whoever had the keyboard before a panel gets it back after this window.
        let before = self.before;
        self.close(false);
        self.stop_recording();
        self.before = before;
        let here = self.shown.window.as_ref().map(|w| w.monitor);
        let monitor = monitor.or(here).filter(|m| self.screen(*m).is_some()).unwrap_or_else(|| self.here());
        let what = What::Settings(page);
        let fresh = self.shown.window.as_ref().is_none_or(|w| w.what != what);
        self.shown.window = Some(Panel { what: what.clone(), monitor, from: Rect::default() });
        self.vanish();
        self.st.monitor = monitor;
        self.st.tucked = None;
        self.focus = None;
        self.set_field(None);
        if fresh {
            self.prepare(&what);
        }
        self.dirty |= topic::VIEW | topic::PRIVACY;
        self.keyboard_to_window();
    }
    pub fn window_has_keyboard(&self) -> bool {
        let input = self.shown.window.as_ref().and_then(|w| self.screen(w.monitor)).map(|s| s.input);
        !self.run.hands_off && input == Some(wins::foreground())
    }
    pub fn keyboard_to_window(&mut self) {
        let monitor = self.shown.window.as_ref().map(|w| w.monitor);
        if let Some(h) = monitor.and_then(|m| self.screen(m)).map(|s| s.input) {
            self.enter_window(h);
        }
    }
    /// The settings were clicked: they get the keyboard, and what was open over them goes.
    pub fn enter_window(&mut self, h: isize) {
        if self.shown.panel.is_some() {
            self.close(false);
        }
        let front = wins::foreground();
        if self.run.hands_off || front == h {
            return;
        }
        if !self.screens.iter().any(|s| s.input == front) {
            self.before = front;
        }
        win::focus(h);
    }
    /// Something else has the keyboard now. The window stays, but does not wait for keys any longer.
    pub fn leave_window(&mut self) {
        if self.shown.window.is_some() && (self.shown.panel.is_none() || self.soft) {
            self.stop_recording();
            self.commit_field();
            self.set_field(None);
            self.show_focus(None);
        }
    }
    /// Close the settings. `back`: return the keyboard to whoever had it.
    pub fn shut(&mut self, back: bool) {
        self.stop_recording();
        self.leave_window();
        if self.shown.window.take().is_none() {
            return;
        }
        self.close_menu();
        self.shown.tip = None;
        self.shown.gripped = false;
        self.forget_password();
        self.rest_soon();
        self.dirty |= topic::VIEW;
        let mine = wins::foreground();
        if back && self.before != 0 && self.screens.iter().any(|s| s.input == mine) && wins::exists(self.before) {
            wins::activate(self.before);
        }
        self.before = 0;
    }
    /// Put them away; a sign on the bar brings them back.
    pub fn tuck(&mut self, back: bool) {
        let Some(What::Settings(page)) = self.shown.window.as_ref().map(|w| w.what.clone()) else { return };
        self.shut(back);
        self.st.tucked = Some(page);
        self.dirty |= topic::PRIVACY;
    }
    /// Something opens that would come up behind the settings it was asked for in.
    pub fn make_way(&mut self, from: Slot) {
        if from == Slot::Window {
            self.tuck(false);
        }
    }
    /// The screens were set up anew.
    pub fn put_back(&mut self, mut w: Panel, keyboard: bool) {
        if self.screen(w.monitor).is_none() {
            let Some(s) = self.screens.first() else { return };
            w.monitor = s.m.id;
        }
        self.shown.window = Some(w);
        self.dirty |= topic::VIEW;
        if keyboard {
            self.keyboard_to_window();
        }
    }

    /// The window follows the pointer, also to another screen.
    pub fn drag_window(&mut self, gx: f32, gy: f32) {
        let (x, y) = self.last;
        let inside = |s: &&crate::overlay::Overlay| (s.m.x..s.m.x + s.m.w).contains(&x) && (s.m.y..s.m.y + s.m.h).contains(&y);
        let Some(s) = self.screens.iter().find(inside) else { return };
        let (px, py) = s.point(x - s.m.x, y - s.m.y);
        let monitor = s.m.id;
        let Some(w) = &mut self.shown.window else { return };
        let old = std::mem::replace(&mut w.monitor, monitor);
        let scroll = (old != monitor).then(|| self.screen(old)?.surface(Slot::Window)?.page.scrolled()).flatten();
        self.st.monitor = monitor;
        self.shown.at = Some((px - gx, py - gy));
        if old != monitor {
            // The new screen may have to wake up first.
            self.aside();
        }
        for s in &mut self.screens {
            if s.drag_room(&self.st, self.motion, &self.shown).is_err() {
                self.dirty |= topic::VIEW;
            }
        }
        // It is painted anew there, at the same part of the page.
        if let (Some(at), Some(s)) = (scroll, self.screens.iter_mut().find(|s| s.m.id == monitor)) {
            let _ = s.with(&self.st, self.motion, Slot::Window, |cx, s| s.page.scroll_to(cx, &s.what.clone(), at));
        }
    }
    pub fn drop_room(&mut self) {
        self.shown.gripped = false;
        self.dirty |= topic::VIEW;
        self.keyboard_to_window();
    }
}
