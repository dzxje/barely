//! Shortcuts of the user's own: choosing the keys, and doing what they stand for. Windows itself listens for
//! them, so they also work in games and while a program that runs as administrator is in front.
use crate::app::{App, Tick};
use crate::state::*;
use crate::views::topic;
use crate::win;
use smooth_core::i18n::tr;
use smooth_core::shortcuts::{Chord, Deed, No};
use smooth_platform::media;
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// How long to wait for keys.
const PATIENCE: Duration = Duration::from_secs(5);
const HINT: &str = "Press the new keys. Esc: leave it, Del: remove it";

/// Ctrl, Alt, Shift and Windows.
fn held() -> [bool; 4] {
    [win::held(VK_CONTROL), win::held(VK_MENU), win::held(VK_SHIFT), win::held(VK_LWIN) || win::held(VK_RWIN)]
}

pub fn name(d: Deed) -> &'static str {
    match d {
        Deed::Mic => tr("Mute mic"),
        Deed::Mute => tr("Mute the sound"),
        Deed::PlayPause => tr("Play or pause"),
        Deed::Next => tr("Next song"),
        Deed::Previous => tr("Previous song"),
        Deed::Quiet => tr("Do not disturb"),
        Deed::Focus => tr("Focus"),
        Deed::Dark => tr("Dark or light"),
        Deed::NightLight => tr("Night light"),
        Deed::Awake => tr("Keep awake"),
        Deed::Capture => tr("Screenshot"),
        Deed::Picker => tr("Colour picker"),
        Deed::Start => tr("Start and search"),
        Deed::Home => tr("Home panel"),
        Deed::Quick => tr("Quick settings"),
        Deed::Clips => tr("What you copied"),
        Deed::Sound => tr("Sound"),
        Deed::Wifi => "Wi-Fi",
        Deed::Bluetooth => "Bluetooth",
        Deed::Cast => tr("Cast"),
        Deed::System => tr("System"),
        Deed::Weather => tr("Weather"),
        Deed::Ai => tr("AI limits"),
        Deed::Settings => tr("Settings"),
        Deed::Lock => tr("Lock"),
    }
}
/// The panel a shortcut opens and closes, if that is what it does.
fn panel(d: Deed) -> Option<What> {
    use smooth_core::config::Island;
    Some(match d {
        Deed::Start => What::Start,
        Deed::Home => What::Home,
        Deed::Quick => What::Quick(Quick::Main),
        Deed::Clips => What::Clips,
        Deed::Sound => What::Quick(Quick::Sound),
        Deed::Wifi => What::Quick(Quick::Wifi),
        Deed::Bluetooth => What::Quick(Quick::Bluetooth),
        Deed::Cast => What::Quick(Quick::Cast),
        Deed::System => What::System,
        Deed::Weather => What::Weather,
        Deed::Ai => What::Widget(Island::Ai),
        Deed::Settings => What::Settings(Page::General),
        _ => return None,
    })
}

impl App {
    /// Take the keys the settings name.
    pub fn hotkeys(&mut self) {
        // Automatic checks leave the keyboard alone.
        let all = self.st.cfg.shortcuts.clone();
        let none = self.run.hands_off || self.st.recording.is_some();
        self.st.refused = win::hotkeys(self.link_host(), all.iter().filter(|_| !none));
        self.dirty |= topic::VIEW;
    }
    /// Wait for keys, or no longer if that is what it does already.
    pub fn record(&mut self, d: Deed) {
        if self.st.recording.is_some_and(|r| r.deed == d) {
            return self.stop_recording();
        }
        self.set_field(None);
        let says = tr(HINT);
        self.st.recording = Some(Recording { deed: d, says, bad: None, held: [false; 4], until: Instant::now() + PATIENCE });
        self.after(Tick::Record, 60);
        // Ours have to come through to be seen.
        self.hotkeys();
    }
    pub fn stop_recording(&mut self) {
        if self.st.recording.take().is_some() {
            self.hotkeys();
        }
    }
    /// Say why these keys cannot be had, and wait for others.
    pub fn refuse(&mut self, why: &'static str, keys: Option<Chord>) {
        if let Some(r) = &mut self.st.recording {
            (r.says, r.bad, r.until) = (why, keys, Instant::now() + PATIENCE);
            self.dirty |= topic::VIEW;
        }
    }
    /// Show what is held, so that it can be seen to work, and give up when nothing comes.
    pub fn still_recording(&mut self) {
        let now = Instant::now();
        let held = held();
        let Some(r) = &mut self.st.recording else { return };
        if r.until <= now {
            return self.stop_recording();
        }
        if r.held != held {
            r.held = held;
            if held.contains(&true) {
                (r.says, r.bad, r.until) = (tr(HINT), None, now + PATIENCE);
            }
            self.dirty |= topic::VIEW;
        }
        self.after(Tick::Record, 60);
    }
    /// A key was pressed while waiting for one.
    pub fn recorded(&mut self, k: u16) {
        let Some(Recording { deed, .. }) = self.st.recording else { return };
        let key = VIRTUAL_KEY(k);
        if matches!(key, VK_CONTROL | VK_LCONTROL | VK_RCONTROL | VK_MENU | VK_LMENU | VK_RMENU | VK_SHIFT | VK_LSHIFT | VK_RSHIFT | VK_LWIN | VK_RWIN) {
            return;
        }
        let [ctrl, alt, shift, win] = held();
        let c = Chord { ctrl, alt, shift, win, key: k };
        let alone = !(c.ctrl || c.alt || c.shift || c.win);
        if alone && matches!(key, VK_ESCAPE | VK_DELETE | VK_BACK) {
            self.st.recording = None;
            if key != VK_ESCAPE {
                self.set(|cfg| _ = cfg.shortcuts.set(deed, None));
            }
            return self.hotkeys();
        }
        let why = match c.check() {
            Err(No::Unfit) => tr("This key cannot be used that way"),
            Err(No::Weak) => tr("Programs need these keys themselves. Add Ctrl, Alt or Shift"),
            Err(No::Windows) => tr("Windows keeps these keys to itself"),
            Err(No::Ours) => tr("Smooth already uses these keys"),
            // None of ours are taken now, so whoever has them is somebody else.
            Ok(()) if !self.run.hands_off && !win::hotkeys(self.link_host(), [(deed, c)].into_iter()).is_empty() => tr("Another program uses these keys"),
            Ok(()) => {
                self.st.recording = None;
                self.set(|cfg| _ = cfg.shortcuts.set(deed, Some(c)));
                return self.hotkeys();
            }
        };
        self.refuse(why, Some(c));
    }

    /// Say what a shortcut did, briefly, even over a video.
    fn answer(&mut self, title: &str, body: &str) {
        self.say(title, body);
        let until = Instant::now() + Duration::from_millis(1000);
        if let Some(t) = &mut self.st.toast {
            t.until = until;
        }
        self.st.answer_until = Some(until);
        self.after(Tick::Look, 0);
    }
    /// Open a panel where the pointer is, or close it if it is open.
    pub fn flip(&mut self, w: What) {
        if self.panel() == Some(&w) && !self.soft {
            self.close(true)
        } else {
            self.open(w, Some(self.here()), None)
        }
    }
    /// Do what a shortcut stands for. What nobody would see happen is told.
    pub fn perform(&mut self, d: Deed) {
        if let Some(w) = panel(d) {
            // Everything is hidden while a game runs, and must not take the keyboard from it.
            if !self.game {
                // Another page of the same panel is closed too.
                if matches!((&w, self.panel()), (What::Quick(Quick::Main), Some(What::Quick(_)))) && !self.soft {
                    self.close(true);
                } else if matches!(w, What::Settings(_)) {
                    match self.shown.window {
                        Some(_) if self.window_has_keyboard() => self.shut(true),
                        Some(_) => self.keyboard_to_window(),
                        None => self.settings(),
                    }
                } else {
                    self.flip(w);
                }
            }
            return;
        }
        let word = |on| if on { tr("On") } else { tr("Off") };
        let at = self.keyboard();
        match d {
            Deed::Mic => match self.st.sound.mic {
                Some(off) => {
                    self.act(Act::MicMute(!off), at);
                    // In a game there is nothing to see it by.
                    if self.game && !self.run.hands_off {
                        smooth_platform::audio::blip(off);
                    }
                    self.answer(if off { tr("Microphone is on") } else { tr("Microphone is off") }, "");
                }
                None => self.answer(tr("No mic"), ""),
            },
            Deed::Mute => self.key(smooth_platform::keys::Key::Mute),
            Deed::PlayPause => self.act(Act::Media(media::Cmd::Toggle), at),
            Deed::Next => self.act(Act::Media(media::Cmd::Next), at),
            Deed::Previous => self.act(Act::Media(media::Cmd::Prev), at),
            Deed::Quiet => {
                self.set(|c| c.alerts.do_not_disturb ^= true);
                self.answer(name(d), word(self.st.cfg.alerts.do_not_disturb));
            }
            Deed::Focus => {
                let on = self.st.timer.as_ref().is_some_and(|t| t.focus);
                self.act(if on { Act::TimerStop } else { Act::Focus }, at);
            }
            Deed::Dark => {
                use smooth_core::config::Theme;
                let dark = self.st.pal.dark;
                self.set(|c| c.look.theme = if dark { Theme::Light } else { Theme::Dark });
            }
            Deed::NightLight => {
                // Windows may have switched it since the last look.
                self.st.night = smooth_platform::night::read();
                match self.st.night {
                    Some(n) => {
                        self.act(Act::NightLight(!n.on), at);
                        if self.st.night.is_some_and(|x| x.on != n.on) {
                            self.answer(name(d), word(!n.on));
                        }
                    }
                    None => self.answer(tr("That did not work"), ""),
                }
            }
            Deed::Awake => {
                let on = self.st.awake.is_none();
                // On battery only for a while.
                let how = match &self.st.battery {
                    _ if !on => Stay::No,
                    Some(b) if !b.plugged => Stay::Minutes(60),
                    _ => Stay::On,
                };
                self.act(Act::Awake(how), at);
                if self.st.awake.is_some() == on {
                    self.answer(name(d), word(on));
                }
            }
            Deed::Capture => self.act(Act::Url("ms-screenclip:".into()), at),
            Deed::Picker => self.act(Act::ColorPicker, at),
            Deed::Lock => self.act(Act::Session(Session::Lock), at),
            _ => {}
        }
    }
}
