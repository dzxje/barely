//! Shortcuts of the user's own.
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

/// Something a shortcut can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Deed {
    Mic,
    Mute,
    PlayPause,
    Next,
    Previous,
    Quiet,
    Focus,
    Dark,
    NightLight,
    Awake,
    Capture,
    Picker,
    Start,
    Home,
    Quick,
    Clips,
    Sound,
    Wifi,
    Bluetooth,
    Cast,
    System,
    Weather,
    Ai,
    Settings,
    Lock,
}

impl Deed {
    /// Every deed, in the order shown to the user.
    pub const ALL: &'static [Deed] = &[
        Deed::Mic,
        Deed::Mute,
        Deed::PlayPause,
        Deed::Next,
        Deed::Previous,
        Deed::Quiet,
        Deed::Focus,
        Deed::Dark,
        Deed::NightLight,
        Deed::Awake,
        Deed::Capture,
        Deed::Picker,
        Deed::Start,
        Deed::Home,
        Deed::Quick,
        Deed::Clips,
        Deed::Sound,
        Deed::Wifi,
        Deed::Bluetooth,
        Deed::Cast,
        Deed::System,
        Deed::Weather,
        Deed::Ai,
        Deed::Settings,
        Deed::Lock,
    ];

    /// The kebab-case word used for this deed in settings files.
    pub fn word(self) -> &'static str {
        match self {
            Deed::Mic => "mic",
            Deed::Mute => "mute",
            Deed::PlayPause => "play-pause",
            Deed::Next => "next",
            Deed::Previous => "previous",
            Deed::Quiet => "quiet",
            Deed::Focus => "focus",
            Deed::Dark => "dark",
            Deed::NightLight => "night-light",
            Deed::Awake => "awake",
            Deed::Capture => "capture",
            Deed::Picker => "picker",
            Deed::Start => "start",
            Deed::Home => "home",
            Deed::Quick => "quick",
            Deed::Clips => "clips",
            Deed::Sound => "sound",
            Deed::Wifi => "wifi",
            Deed::Bluetooth => "bluetooth",
            Deed::Cast => "cast",
            Deed::System => "system",
            Deed::Weather => "weather",
            Deed::Ai => "ai",
            Deed::Settings => "settings",
            Deed::Lock => "lock",
        }
    }

    /// Reads a deed from its kebab-case word.
    pub fn parse(s: &str) -> Option<Deed> {
        Self::ALL.iter().copied().find(|d| d.word() == s)
    }
}

/// Windows virtual-key codes that have a name here, and the text used for each.
const KEYS: &[(u16, &str)] = &[
    (0x41, "A"),
    (0x42, "B"),
    (0x43, "C"),
    (0x44, "D"),
    (0x45, "E"),
    (0x46, "F"),
    (0x47, "G"),
    (0x48, "H"),
    (0x49, "I"),
    (0x4A, "J"),
    (0x4B, "K"),
    (0x4C, "L"),
    (0x4D, "M"),
    (0x4E, "N"),
    (0x4F, "O"),
    (0x50, "P"),
    (0x51, "Q"),
    (0x52, "R"),
    (0x53, "S"),
    (0x54, "T"),
    (0x55, "U"),
    (0x56, "V"),
    (0x57, "W"),
    (0x58, "X"),
    (0x59, "Y"),
    (0x5A, "Z"),
    (0x30, "0"),
    (0x31, "1"),
    (0x32, "2"),
    (0x33, "3"),
    (0x34, "4"),
    (0x35, "5"),
    (0x36, "6"),
    (0x37, "7"),
    (0x38, "8"),
    (0x39, "9"),
    (0x70, "F1"),
    (0x71, "F2"),
    (0x72, "F3"),
    (0x73, "F4"),
    (0x74, "F5"),
    (0x75, "F6"),
    (0x76, "F7"),
    (0x77, "F8"),
    (0x78, "F9"),
    (0x79, "F10"),
    (0x7A, "F11"),
    (0x7B, "F12"),
    (0x7C, "F13"),
    (0x7D, "F14"),
    (0x7E, "F15"),
    (0x7F, "F16"),
    (0x80, "F17"),
    (0x81, "F18"),
    (0x82, "F19"),
    (0x83, "F20"),
    (0x84, "F21"),
    (0x85, "F22"),
    (0x86, "F23"),
    (0x87, "F24"),
    (0x60, "Num0"),
    (0x61, "Num1"),
    (0x62, "Num2"),
    (0x63, "Num3"),
    (0x64, "Num4"),
    (0x65, "Num5"),
    (0x66, "Num6"),
    (0x67, "Num7"),
    (0x68, "Num8"),
    (0x69, "Num9"),
    (0x20, "Space"),
    (0x0D, "Enter"),
    (0x09, "Tab"),
    (0x08, "Backspace"),
    (0x1B, "Esc"),
    (0x2D, "Insert"),
    (0x2E, "Delete"),
    (0x24, "Home"),
    (0x23, "End"),
    (0x21, "PageUp"),
    (0x22, "PageDown"),
    (0x25, "Left"),
    (0x26, "Up"),
    (0x27, "Right"),
    (0x28, "Down"),
    (0x13, "Pause"),
    (0x91, "ScrollLock"),
    (0x2C, "PrintScreen"),
    (0x6A, "Multiply"),
    (0x6B, "Add"),
    (0x6D, "Subtract"),
    (0x6E, "Decimal"),
    (0x6F, "Divide"),
    (0xBA, ";"),
    (0xBB, "="),
    (0xBC, ","),
    (0xBD, "-"),
    (0xBE, "."),
    (0xBF, "/"),
    (0xC0, "`"),
    (0xDB, "["),
    (0xDC, "\\"),
    (0xDD, "]"),
    (0xDE, "'"),
];

fn key_name(key: u16) -> Option<&'static str> {
    KEYS.iter().find(|&&(k, _)| k == key).map(|&(_, name)| name)
}

fn parse_key(s: &str) -> Option<u16> {
    KEYS.iter().find(|&&(_, name)| name.eq_ignore_ascii_case(s)).map(|&(k, _)| k)
}

/// Whether this Windows virtual-key code has a name.
pub fn named(key: u16) -> bool {
    key_name(key).is_some()
}

/// A key together with the modifier keys held alongside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    /// Windows virtual-key code.
    pub key: u16,
}

impl fmt::Display for Chord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (held, name) in [(self.win, "Win"), (self.ctrl, "Ctrl"), (self.alt, "Alt"), (self.shift, "Shift")] {
            if held {
                f.write_str(name)?;
                f.write_str("+")?;
            }
        }
        match key_name(self.key) {
            Some(name) => f.write_str(name),
            None => write!(f, "0x{:02X}", self.key),
        }
    }
}

impl FromStr for Chord {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, ()> {
        let mut parts = s.split('+').map(str::trim);
        let Some(last) = parts.next_back() else { return Err(()) };
        let key = parse_key(last).ok_or(())?;
        let (mut ctrl, mut alt, mut shift, mut win) = (false, false, false, false);
        for p in parts {
            let flag = if p.eq_ignore_ascii_case("ctrl") {
                &mut ctrl
            } else if p.eq_ignore_ascii_case("alt") {
                &mut alt
            } else if p.eq_ignore_ascii_case("shift") {
                &mut shift
            } else if p.eq_ignore_ascii_case("win") {
                &mut win
            } else {
                return Err(());
            };
            if *flag {
                return Err(());
            }
            *flag = true;
        }
        Ok(Chord { ctrl, alt, shift, win, key })
    }
}

/// Why a chord cannot be used as a shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum No {
    /// The keyboard never sends it like this: Shift turns the number pad into arrows, Ctrl turns Pause into another key.
    Unfit,
    /// Would take a key or a common shortcut away from every program.
    Weak,
    /// Windows keeps it to itself.
    Windows,
    /// The shell already uses it.
    Ours,
}

impl Chord {
    /// Whether this chord is safe to take as a global shortcut.
    pub fn check(self) -> Result<(), No> {
        let pad = matches!(self.key, 0x60..=0x69 | 0x6E);
        if !named(self.key) || self.shift && pad || self.ctrl && matches!(self.key, 0x13 | 0x91) {
            return Err(No::Unfit);
        }
        let m = (self.ctrl, self.alt, self.shift, self.win);
        let windows = self.key == 0x2C
            || (self.alt && !self.win && self.key == 0x09)
            || matches!(
                (m, self.key),
                ((false, false, false, true), 0x4C)
                    | ((false, true, false, false), 0x1B | 0x73 | 0x20)
                    | ((true, false, false, false), 0x1B)
                    | ((true, false, true, false), 0x1B)
                    | ((true, true, false, false), 0x2E)
                    | ((false, false, false, false), 0x7B)
                    | ((false, false, true, true), 0x53)
            );
        if windows {
            return Err(No::Windows);
        }
        let ours = matches!((m, self.key), ((false, false, false, true), 0x31..=0x39 | 0x41 | 0x42 | 0x51 | 0x53 | 0x56) | ((false, false, true, true), 0x31..=0x39));
        if ours {
            return Err(No::Ours);
        }
        if matches!(self.key, 0x7C..=0x87 | 0x13 | 0x91) {
            return Ok(());
        }
        if self.win {
            return Ok(());
        }
        if matches!(self.key, 0x70..=0x7B) {
            return if self.ctrl || self.alt || self.shift { Ok(()) } else { Err(No::Weak) };
        }
        let mods = u8::from(self.ctrl) + u8::from(self.alt) + u8::from(self.shift);
        // With Ctrl alone, what nearly every program uses itself stays free: copy, paste, undo, save, print, find,
        // open, new, close, tabs, reload, zoom, and moving through text.
        let common = matches!(self.key, 0x41 | 0x43 | 0x46 | 0x4E | 0x4F | 0x50 | 0x52 | 0x53 | 0x54 | 0x56..=0x5A | 0x30..=0x39 | 0x08..=0x0D | 0x20..=0x2E | 0xBB | 0xBD | 0x6B | 0x6D);
        // Alt with these moves back and forth, or opens what is chosen.
        let going = matches!(self.key, 0x0D | 0x25..=0x28);
        match (self.ctrl, self.alt, mods) {
            (_, _, 2..) => Ok(()),
            (true, ..) if !common => Ok(()),
            (_, true, _) if !going => Ok(()),
            _ => Err(No::Weak),
        }
    }
}

/// The shortcuts the user has chosen, one chord per deed at most.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shortcuts(BTreeMap<Deed, Chord>);

impl Shortcuts {
    /// The chord bound to this deed, if any.
    pub fn get(&self, deed: Deed) -> Option<Chord> {
        self.0.get(&deed).copied()
    }

    /// Every bound deed and its chord.
    pub fn iter(&self) -> impl Iterator<Item = (Deed, Chord)> + '_ {
        self.0.iter().map(|(&d, &c)| (d, c))
    }

    /// Gives `chord` to `deed`, taking it from whichever other deed had it and returning that one.
    pub fn set(&mut self, deed: Deed, chord: Option<Chord>) -> Option<Deed> {
        let Some(chord) = chord else {
            self.0.remove(&deed);
            return None;
        };
        let taken = self.0.iter().find(|&(&d, &c)| d != deed && c == chord).map(|(&d, _)| d);
        if let Some(other) = taken {
            self.0.remove(&other);
        }
        self.0.insert(deed, chord);
        taken
    }
}

impl Serialize for Shortcuts {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut map = s.serialize_map(Some(self.0.len()))?;
        for (&deed, &chord) in &self.0 {
            map.serialize_entry(deed.word(), &chord.to_string())?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for Shortcuts {
    /// What cannot be read or used is left out, so that a slip made by hand does not take the rest along.
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let mut out = Shortcuts::default();
        for (word, chord) in BTreeMap::<String, toml::Value>::deserialize(d)? {
            let chord = chord.as_str().and_then(|t| t.parse::<Chord>().ok()).filter(|c| c.check().is_ok());
            if let (Some(deed), Some(chord)) = (Deed::parse(&word), chord) {
                if !out.0.values().any(|c| *c == chord) {
                    out.0.insert(deed, chord);
                }
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_named_key_round_trips() {
        let mut count = 0;
        for key in 0u16..=0xFF {
            if !named(key) {
                continue;
            }
            count += 1;
            let bare = Chord { ctrl: false, alt: false, shift: false, win: false, key };
            assert_eq!(bare.to_string().parse::<Chord>(), Ok(bare));
            let with_mods = Chord { ctrl: true, alt: false, shift: true, win: false, key };
            assert_eq!(with_mods.to_string().parse::<Chord>(), Ok(with_mods));
        }
        assert_eq!(count, KEYS.len());
        assert!(!named(0x00) && !named(0x6C) && !named(0xFF));
    }

    #[test]
    fn reading_odd_text() {
        let c: Chord = "ctrl + alt+ m".parse().unwrap();
        assert_eq!(c, Chord { ctrl: true, alt: true, shift: false, win: false, key: 0x4D });
        assert_eq!(c.to_string(), "Ctrl+Alt+M");

        let reordered: Chord = "win + shift + alt + ctrl + f5".parse().unwrap();
        assert_eq!(reordered.to_string(), "Win+Ctrl+Alt+Shift+F5");

        for bad in ["", "+", "Ctrl+", "M+Ctrl", "Ctrl+Alt+M+N", "+M", "Ctrl++M", "Ctrl+Ctrl+M"] {
            assert_eq!(bad.parse::<Chord>(), Err(()), "expected error for {bad:?}");
        }
    }

    #[test]
    fn check_enforces_every_rule() {
        let parse = |s: &str| s.parse::<Chord>().unwrap().check();

        // Keys that never arrive like this.
        for s in ["Ctrl+Pause", "Ctrl+Alt+ScrollLock", "Ctrl+Shift+Num7", "Win+Shift+Decimal"] {
            assert_eq!(parse(s), Err(No::Unfit), "expected Unfit for {s}");
        }
        assert_eq!(parse("Ctrl+Alt+Num7"), Ok(()));
        assert_eq!(Chord { ctrl: true, alt: true, shift: false, win: false, key: 0x00 }.check(), Err(No::Unfit));

        // Windows keeps these to itself.
        for s in [
            "Win+L",
            "Alt+Tab",
            "Alt+Shift+Tab",
            "Ctrl+Alt+Tab",
            "Ctrl+Alt+Shift+Tab",
            "Alt+Esc",
            "Ctrl+Esc",
            "Ctrl+Shift+Esc",
            "Alt+F4",
            "Alt+Space",
            "Ctrl+Alt+Delete",
            "PrintScreen",
            "Ctrl+PrintScreen",
            "Ctrl+Alt+PrintScreen",
            "F12",
            "Win+Shift+S",
        ] {
            assert_eq!(parse(s), Err(No::Windows), "expected Windows for {s}");
        }

        // The shell already uses these.
        for s in ["Win+1", "Win+5", "Win+9", "Win+A", "Win+B", "Win+S", "Win+Q", "Win+V", "Win+Shift+1", "Win+Shift+9"] {
            assert_eq!(parse(s), Err(No::Ours), "expected Ours for {s}");
        }

        // Allowed alone or with anything.
        for s in ["F13", "F24", "Shift+F13", "Pause", "Shift+Pause", "ScrollLock", "Shift+ScrollLock"] {
            assert_eq!(parse(s), Ok(()), "expected Ok for {s}");
        }

        // Weak shortcuts.
        for s in ["M", "Shift+M", "F1", "Ctrl+C", "Ctrl+V", "Ctrl+Z", "Ctrl+1", "Ctrl+Left", "Ctrl+Enter", "Ctrl+Space", "Alt+Left", "Alt+Enter"] {
            assert_eq!(parse(s), Err(No::Weak), "expected Weak for {s}");
        }

        // Strong enough shortcuts.
        for s in [
            "Ctrl+M",
            "Alt+M",
            "Alt+1",
            "Ctrl+`",
            "Ctrl+Num1",
            "Shift+F1",
            "Shift+F12",
            "Ctrl+Shift+C",
            "Ctrl+Shift+M",
            "Ctrl+Alt+M",
            "Alt+Shift+M",
            "Win+M",
            "Win+0",
            "Win+Ctrl+1",
            "Win+Shift+A",
            "Win+Ctrl+L",
            "Win+Alt+Tab",
            "Ctrl+F1",
            "Alt+F1",
            "Ctrl+F12",
            "Alt+F12",
            "Win+F1",
        ] {
            assert_eq!(parse(s), Ok(()), "expected Ok for {s}");
        }
    }

    #[test]
    fn deed_words_round_trip_without_duplicates() {
        let mut deeds = BTreeSet::new();
        let mut words = BTreeSet::new();
        for &d in Deed::ALL {
            assert!(deeds.insert(d));
            assert!(words.insert(d.word()));
            assert_eq!(Deed::parse(d.word()), Some(d));
        }
        assert_eq!(Deed::ALL.len(), 25);
        assert_eq!(Deed::parse("unknown"), None);
    }

    #[test]
    fn set_moves_a_chord_between_deeds() {
        let mut s = Shortcuts::default();
        let c: Chord = "Ctrl+Alt+M".parse().unwrap();
        assert_eq!(s.set(Deed::Mic, Some(c)), None);
        assert_eq!(s.get(Deed::Mic), Some(c));
        assert_eq!(s.set(Deed::Mic, Some(c)), None);
        assert_eq!(s.set(Deed::Mute, Some(c)), Some(Deed::Mic));
        assert_eq!(s.get(Deed::Mic), None);
        assert_eq!(s.get(Deed::Mute), Some(c));
        assert_eq!(s.iter().collect::<Vec<_>>(), vec![(Deed::Mute, c)]);
        assert_eq!(s.set(Deed::Mute, None), None);
        assert_eq!(s.get(Deed::Mute), None);
        assert_eq!(s.iter().count(), 0);
    }

    #[test]
    fn shortcuts_round_trip_through_toml_and_drop_bad_entries() {
        #[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
        #[serde(default)]
        struct Holder {
            shortcuts: Shortcuts,
        }

        let raw = r#"
[shortcuts]
ai = "Ctrl+Alt+A"
mic = "Ctrl+Alt+A"
mute = "F13"
night-light = "Ctrl+Shift+N"
bogus = "Ctrl+Alt+K"
home = 42
start = true
quick = ["Ctrl+Alt+Q"]
clips = { nested = "Ctrl+Alt+C" }
dark = "Ctrl+"
lock = "Win+L"
focus = "Ctrl+F"
sound = "Win+1"
"#;
        let parsed: Holder = toml::from_str(raw).unwrap();
        let mut expected = Shortcuts::default();
        expected.set(Deed::Ai, Some("Ctrl+Alt+A".parse().unwrap()));
        expected.set(Deed::Mute, Some("F13".parse().unwrap()));
        expected.set(Deed::NightLight, Some("Ctrl+Shift+N".parse().unwrap()));
        assert_eq!(parsed.shortcuts, expected);

        let text = toml::to_string_pretty(&parsed).unwrap();
        let again: Holder = toml::from_str(&text).unwrap();
        assert_eq!(again, parsed);
    }
}
