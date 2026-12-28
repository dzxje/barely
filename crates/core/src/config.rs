//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top });
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// Which limit of an account stands for all of them.
    Number { Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other, or also words.
    Detail { Rings, Numbers, Names }
);
choice!(
    /// Which news of the agents in T3 Code the pill tells: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
);
choice!(
    /// What the island with the clock shows besides the time.
    Sign { Weather, Network, Volume, Battery, Date }
);
choice!(Glass { Live, Wallpaper, Solid });
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(Size { Normal, Small, Large, Larger });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Apps,
    Memory,
    Cpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    Tray,
    ShowDesktop,
}

impl Island {
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Pill,
        Island::Apps,
        Island::Memory,
        Island::Cpu,
        Island::Disk,
        Island::Network,
        Island::Ai,
        Island::Github,
        Island::ScreenTime,
        Island::Wallpaper,
        Island::Tray,
        Island::ShowDesktop,
    ];
    /// The pill and the apps are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub feeds: Feeds,
    pub ai: Ai,
    pub shortcuts: crate::shortcuts::Shortcuts,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// `auto`, or the code of one of the languages in `i18n`.
    pub language: String,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    pub clock: Clock,
    pub week_starts_monday: bool,
    /// Days of the Vietnamese lunar calendar. `None` until somebody chooses: then only in Vietnamese.
    pub lunar: Option<bool>,
    pub welcomed: bool,
    /// Ask GitHub for new versions.
    pub updates: bool,
    /// Put them in place while nobody is at the computer.
    pub installs: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub glass: Glass,
    /// 0.3 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub marquee: bool,
    pub album_colour: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    pub order: Vec<Island>,
    pub all_screens: bool,
    /// Only with a bar on every screen.
    pub apps_on: AppsOn,
    /// Open panels beside the bar without moving its islands.
    pub floating_panels: bool,
    pub hide: Hide,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    pub magnify: bool,
    pub middle_click_closes: bool,
    pub labels: bool,
    pub disk: DiskShows,
    /// Processor, memory and disks share one island, see `Bar::group`.
    pub together: bool,
    /// Numbers next to the rings of that island.
    pub numbers: bool,
    /// Left out of the island with the clock.
    pub without: Vec<Sign>,
    /// How tall an island is; everything on the bar grows and shrinks with it.
    pub height: f32,
    /// Room between the islands.
    pub gap: f32,
    /// 1: round ends. The less, the more it looks like a box.
    pub round: f32,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
    /// Persistent notification icon identities, in the order they were pinned.
    pub tray_pins: Vec<String>,
    /// The icon of a typing program such as EVKey was pinned once. After that it is up to the user.
    pub typing_shown: bool,
}

/// Programs for typing Vietnamese. Their icon says which way of typing is on, so it has to be in sight.
const TYPING: [&str; 5] = ["evkey", "unikey", "openkey", "gotiengviet", "vietkey"];

impl Bar {
    /// Pin the icon of a typing program the first time there is one. Says whether anything changed.
    pub fn show_typing<'a>(&mut self, mut keys: impl Iterator<Item = &'a str>) -> bool {
        if self.typing_shown {
            return false;
        }
        let Some(key) = keys.find(|k| k.strip_prefix("app:").is_some_and(|k| TYPING.iter().any(|t| k.starts_with(t)))) else { return false };
        self.typing_shown = true;
        if !self.tray_pins.iter().any(|k| k == key) {
            self.toggle_tray_pin(key);
        }
        true
    }
    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
        } else {
            self.tray_pins.push(key.to_owned());
            if !self.order.contains(&Island::Tray) {
                let at = self.order.iter().position(|i| *i == Island::Status).unwrap_or(0);
                self.order.insert(at, Island::Tray);
            }
        }
    }
}

impl Bar {
    pub const HEIGHT: f32 = 32.0;
    pub const HEIGHTS: (f32, f32) = (26.0, 48.0);
    pub const GAP: f32 = 6.0;
    pub const GAPS: (f32, f32) = (0.0, 24.0);
    pub const ROUNDS: (f32, f32) = (0.2, 1.0);
    /// How much larger the bar is than the size it was drawn for.
    pub fn zoom(&self) -> f32 {
        self.height / Bar::HEIGHT
    }
    pub fn shows(&self, s: Sign) -> bool {
        !self.without.contains(&s)
    }
    pub fn toggle_sign(&mut self, s: Sign) {
        if self.shows(s) {
            self.without.push(s);
        } else {
            self.without.retain(|x| *x != s);
        }
    }
    /// The looks the bar comes with. What is on it, and where, stays.
    pub fn reset_look(&mut self) {
        let d = Bar::default();
        (self.height, self.gap, self.round, self.icon_size) = (d.height, d.gap, d.round, d.icon_size);
        (self.numbers, self.without) = (d.numbers, d.without);
    }
    /// What says how busy the computer is, in the order it has in a shared island.
    const LOADS: [Island; 3] = [Island::Cpu, Island::Memory, Island::Disk];
    /// The loads that share an island. None, if there is only one or they are to stand alone.
    pub fn group(&self) -> Vec<Island> {
        let v: Vec<_> = Bar::LOADS.into_iter().filter(|i| self.together && self.order.contains(i)).collect();
        if v.len() > 1 {
            v
        } else {
            vec![]
        }
    }
    /// The island that shows this one: itself, or the first of those it shares one with.
    pub fn host(&self, i: Island) -> Island {
        let group = self.group();
        self.order.iter().copied().find(|o| group.contains(&i) && group.contains(o)).unwrap_or(i)
    }
    /// The islands there are to see, from left to right.
    pub fn row(&self) -> Vec<Island> {
        self.order.iter().copied().filter(|i| self.host(*i) == *i).collect()
    }
    /// The order with `i` in front of `next`, or at the end. Those that share an island go together.
    pub fn moved(&self, i: Island, next: Option<Island>) -> Vec<Island> {
        let host = self.host(i);
        let (these, mut rest): (Vec<_>, Vec<_>) = self.order.iter().copied().partition(|o| self.host(*o) == host);
        let at = next.and_then(|n| rest.iter().position(|o| *o == n)).unwrap_or(rest.len());
        rest.splice(at..at, these);
        rest
    }
    pub const ICON_SIZE_MIN: f32 = 14.0;
    /// More would not fit between the edges of the bar.
    pub const ICON_SIZE_MAX: f32 = 24.0;
    pub const ICON_SIZE: f32 = 22.0;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub focus_minutes: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    pub recent: bool,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
    /// Results as a short list, without the card about the chosen one.
    pub compact: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    pub in_pill: bool,
    pub codes: bool,
    pub seconds: u32,
    pub agents: Agents,
    /// The same for Claude Code, which tells through its hooks.
    pub claude: Agents,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    /// Speak up before something in the agenda begins, and as it does.
    pub reminders: bool,
    pub muted: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    /// Look for projects kept with Git while the panel that shows them is open.
    pub projects: bool,
    /// More folders to look into for them.
    pub folders: Vec<String>,
    /// Ask `gh` for pull requests.
    pub pulls: bool,
    pub calendars: Vec<String>,
    /// Databases of Notion that are not to be seen, by their ids.
    pub notion_hidden: Vec<String>,
    pub clipboard: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    pub codex: bool,
    /// Ask Claude Code how much is left.
    pub claude: bool,
    /// Ask the program of Antigravity how much is left.
    pub antigravity: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

impl General {
    pub fn shows_lunar(&self) -> bool {
        self.lunar.unwrap_or(crate::i18n::language_code() == "vi")
    }
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: "vi".into(),
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            media_keys: true,
            clips_key: true,
            clock: Clock::Auto,
            week_starts_monday: true,
            lunar: None,
            welcomed: false,
            updates: true,
            installs: true,
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Auto,
            glass: Glass::Live,
            tint: 0.62,
            accent: String::new(),
            font: String::new(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            marquee: true,
            album_colour: true,
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            order: vec![Disk, Memory, Cpu, Status, Pill, Apps, Ai],
            all_screens: true,
            apps_on: AppsOn::Everywhere,
            floating_panels: false,
            hide: Hide::Never,
            reserve_space: true,
            icon_size: Bar::ICON_SIZE,
            magnify: true,
            middle_click_closes: false,
            labels: true,
            disk: DiskShows::Free,
            together: true,
            numbers: true,
            without: vec![],
            height: Bar::HEIGHT,
            gap: Bar::GAP,
            round: 1.0,
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            tray_pins: vec![],
            typing_shown: false,
        }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self { media: true, timer: true, stash: true, todo: true, notifications: true, calendar: true, focus_minutes: 25 }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { engine: Engine::Google, files: true, recent: true, all_apps: true, compact: true }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self { do_not_disturb: false, in_pill: true, codes: true, seconds: 6, agents: Agents::Off, claude: Agents::Off, shots: true, reminders: true, muted: vec![] }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), projects: true, folders: vec![], pulls: false, calendars: vec![], notion_hidden: vec![], clipboard: true }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self { t3: true, codex: true, claude: true, antigravity: true, sources: vec![], number: Number::Fullest, count: Count::Left, detail: Detail::Rings, warn: true, accounts: BTreeMap::new() }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest.
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let mut one = toml::Table::new();
                one.insert(key.clone(), val.clone());
                if toml::Value::Table(one).try_into::<T>().is_ok() {
                    good.insert(key.clone(), val.clone());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
            shortcuts: section(&t, "shortcuts"),
        };
        c.repair();
        c
    }
    /// Does anything need the notifications of other programs? If not, nobody reads them.
    pub fn reads_notifications(&self) -> bool {
        self.home.notifications || self.alerts.in_pill || self.alerts.codes
    }
    pub fn repair(&mut self) {
        // A language this version does not have, from a newer one or a typo, follows the system.
        if crate::i18n::find(&self.general.language).is_none() {
            self.general.language = crate::i18n::AUTO.into();
        }
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| seen.insert(*i));
        for (must, at) in [(Island::Pill, self.bar.order.len() / 2), (Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        let within = |v: f32, (a, b): (f32, f32), or: f32| if v.is_finite() { v.clamp(a, b) } else { or };
        self.bar.height = within(self.bar.height, Bar::HEIGHTS, Bar::HEIGHT).round();
        self.bar.gap = within(self.bar.gap, Bar::GAPS, Bar::GAP).round();
        self.bar.round = within(self.bar.round, Bar::ROUNDS, 1.0);
        // A size from before, when the bar was taller, says nothing about this one.
        let size = self.bar.icon_size.round();
        self.bar.icon_size = if size.is_finite() && size <= Bar::ICON_SIZE_MAX { size.max(Bar::ICON_SIZE_MIN) } else { Bar::ICON_SIZE };
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn icons_fit_the_bar() {
        let size = |s: &str| Config::parse(&format!("[bar]\nicon_size = {s}")).bar.icon_size;
        assert_eq!(["26.0", "32.0", "nan", "24.0", "18.4", "3.0"].map(size), [22.0, 22.0, 22.0, 24.0, 18.0, 14.0]);
    }

    #[test]
    fn the_look_of_the_bar_stays_within_reason_and_can_be_reset() {
        let bar = |s: &str| Config::parse(&format!("[bar]\n{s}")).bar;
        let b = bar("height = 500.0\ngap = -3.0\nround = nan");
        assert_eq!((b.height, b.gap, b.round), (48.0, 0.0, 1.0));
        // One unknown word does not take the rest along.
        let b = bar("height = 40.0\nwithout = [\"smell\"]");
        assert_eq!((b.zoom(), b.without.len()), (1.25, 0));
        let mut b = bar("height = 40.0\nround = 0.5\nwithout = [\"date\"]\norder = [\"pill\", \"status\", \"apps\"]");
        assert!(!b.shows(Sign::Date) && b.shows(Sign::Volume));
        b.toggle_sign(Sign::Volume);
        b.toggle_sign(Sign::Date);
        assert_eq!(b.without, [Sign::Volume]);
        let order = b.order.clone();
        b.reset_look();
        assert_eq!(b, Bar { order, ..Default::default() });
    }

    #[test]
    fn loads_share_an_island() {
        use Island::*;
        let mut b = Bar { order: vec![Disk, Memory, Status, Cpu, Pill, Apps], ..Default::default() };
        assert_eq!(b.group(), [Cpu, Memory, Disk]);
        assert_eq!(b.row(), [Disk, Status, Pill, Apps]);
        assert_eq!((b.host(Cpu), b.host(Disk), b.host(Pill)), (Disk, Disk, Pill));
        // They move as one, and anything else moves around them.
        assert_eq!(b.moved(Disk, Some(Apps)), [Status, Pill, Disk, Memory, Cpu, Apps]);
        assert_eq!(b.moved(Disk, None), [Status, Pill, Apps, Disk, Memory, Cpu]);
        assert_eq!(b.moved(Status, Some(Disk)), [Status, Disk, Memory, Cpu, Pill, Apps]);
        // One alone is an island like any other.
        b.order = vec![Memory, Status, Pill, Apps];
        assert!(b.group().is_empty() && b.row() == b.order && b.host(Memory) == Memory);
        b.order.push(Cpu);
        b.together = false;
        assert!(b.group().is_empty() && b.row() == b.order);
        assert_eq!(b.moved(Cpu, Some(Status)), [Memory, Cpu, Status, Pill, Apps]);
        // Whoever has settings from before gets the shared one.
        assert!(Config::parse("[bar]\nmagnify = false").bar.together);
    }

    #[test]
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        assert!(!Config::parse("[bar]\nall_screens = false").bar.floating_panels);
        c.bar.floating_panels = true;
        assert!(!c.bar.order.contains(&Island::ShowDesktop));
        c.bar.order.push(Island::ShowDesktop);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn a_typing_program_is_pinned_once() {
        let mut c = Config::default();
        assert!(!c.bar.show_typing(["app:chat:1", "class:evkey:1"].into_iter()) && !c.bar.typing_shown);
        assert!(c.bar.show_typing(["app:chat:1", "app:evkey32:1000"].into_iter()));
        assert!(c.bar.tray_pins == ["app:evkey32:1000"] && c.bar.order.contains(&Island::Tray));
        c.bar.toggle_tray_pin("app:evkey32:1000");
        assert!(!c.bar.show_typing(["app:evkey32:1000"].into_iter()) && c.bar.tray_pins.is_empty(), "once taken off it stays off");
        c = Config::default();
        c.bar.toggle_tray_pin("app:unikeynt:5");
        assert!(c.bar.show_typing(["app:unikeynt:5"].into_iter()));
        assert_eq!(c.bar.tray_pins, ["app:unikeynt:5"], "pinned by hand before");
    }
    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]");
        assert!(c.bar.tray_pins.is_empty() && !c.bar.order.contains(&Island::Tray));
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Tray, Island::Status]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        c.bar.order.rotate_left(1);
        c.bar.toggle_tray_pin("guid:2222");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.order.last(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn languages_round_trip() {
        for lang in ["auto", "en", "pl", "ru"] {
            let c = Config::parse(&format!("[general]\nlanguage = \"{lang}\"\n"));
            assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
            assert_eq!(c.general.language, lang);
        }
        assert_eq!(Config::parse("[general]\nlanguage = \"unknown\"\n").general.language, "auto");
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 2));
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }
}
