//! Everything the interface can show, and everything it can ask for.
use smooth_compose::Bitmap;
use smooth_core::agents::{Agent, Phase};
use smooth_core::claude::Told;
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, AppsOn, Config, Island};
use smooth_core::date::{minutes, Date};
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Town, Weather};
use smooth_core::ics::Event;
use smooth_core::release::{Release, Version};
use smooth_core::remind;
use smooth_core::shortcuts::{Chord, Deed};
use smooth_core::stash::{Sort, Stash};
use smooth_core::store::{OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::Plan;
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    Home,
    Start,
    Code,
    /// What was copied, to choose from.
    Clips,
    /// The screenshot that was just taken.
    Shot,
    /// A new version, and what is new in it.
    Update,
    Switcher,
    Quick(Quick),
    Widget(Island),
    /// Processor, memory and disks together, where they share an island.
    System,
    Weather,
    /// The windows of one app.
    Windows(String),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    Settings(Page),
    Welcome(u8),
}

/// What the computer does when it is left alone: seconds, 0 for never, and what closing the lid does.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Habits {
    /// On the mains or on the battery: Windows keeps both apart.
    pub plugged: bool,
    pub screen: Option<u32>,
    pub sleep: Option<u32>,
    pub lid: Option<u32>,
}
impl Habits {
    pub fn read(plugged: bool) -> Habits {
        use os::idle::{read, Habit};
        Habits { plugged, screen: read(Habit::Screen, plugged), sleep: read(Habit::Sleep, plugged), lid: read(Habit::Lid, plugged) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    Tray,
    Wifi,
    Bluetooth,
    Pair,
    Sound,
    Power,
    Cast,
    Night,
    Awake,
    Access,
}

/// How long the computer is kept from falling asleep.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stay {
    No,
    Minutes(u32),
    /// Until somebody says otherwise.
    On,
}
/// A shortcut that is being chosen.
#[derive(Clone, Copy, Debug)]
pub struct Recording {
    pub deed: Deed,
    /// What is said about it, and the keys that could not be had.
    pub says: &'static str,
    pub bad: Option<Chord>,
    /// Ctrl, Alt, Shift and Windows as they are held right now.
    pub held: [bool; 4],
    /// Nobody waits for ever.
    pub until: Instant,
}
/// It is being kept awake.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Awake {
    pub how: Stay,
    /// When that ends, if it does, and the same in local time.
    pub until: Option<(Instant, i64)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    App(String),
    StartApp(String),
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    File(String),
    Bar,
    Power,
    /// The languages to choose from.
    Language,
    Stash(u64),
    /// A program that may have nothing but its icon in the notification area.
    Tray(Option<u32>, String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Look,
    Bar,
    Islands,
    Home,
    Search,
    Alerts,
    Keys,
    Ai,
    Calendars,
    Feeds,
    Privacy,
    About,
}
impl Page {
    pub const ALL: [Page; 13] =
        [Page::General, Page::Look, Page::Bar, Page::Islands, Page::Home, Page::Search, Page::Alerts, Page::Keys, Page::Ai, Page::Calendars, Page::Feeds, Page::Privacy, Page::About];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Stash,
    Todo,
    Notes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Search,
    Todo,
    Agenda,
    Timer,
    WifiPassword,
    Town,
    Github,
    Calendar,
    /// The token of Notion.
    Notion,
    /// A file or address with limits.
    Limits,
    Name,
    Font,
    Filter,
    /// The search in what was copied.
    Clips,
}

impl Field {
    /// Shown as dots, never copied out, and gone when the panel is.
    pub fn secret(self) -> bool {
        matches!(self, Field::WifiPassword | Field::Notion)
    }
}

/// A calendar that is linked, and how that went the last time.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Linked {
    /// Its address; `notion`, or `notion:` and the id of a database.
    pub key: String,
    pub name: String,
    /// How many events it has around these days; for `notion` how many databases.
    pub count: usize,
    pub trouble: Option<Trouble>,
    /// Local seconds.
    pub at: i64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// No answer; what was there before is still shown.
    Away,
    /// The address leads nowhere any more.
    Gone,
    /// Something answers, but it is no calendar.
    Strange,
    /// The token is not accepted.
    Refused,
    /// The token may not read any database with a date.
    Nothing,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    Volume,
    Brightness(isize),
    App(String),
    Seek,
    Tint,
    IconSize,
    BarHeight,
    BarGap,
    BarRound,
    /// Of the night light.
    Warmth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
}

/// A change to the settings.
pub type Change = Rc<dyn Fn(&mut Config)>;

/// Which programs of Claude tell its limits. Claude Code has to be connected; the app is read as well then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Claude {
    Off,
    App,
    Code,
}

/// What happens when something is clicked.
#[derive(Clone)]
pub enum Act {
    None,
    Open(What),
    Toggle(What),
    Close,
    App(String),
    Windows(String),
    Launch(String),
    Admin(String),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    Uninstall(String),
    HideApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    Window(isize),
    ShowDesktop,
    CloseWindow(isize),
    Media(os::media::Cmd),
    Timer(i64),
    Focus,
    TimerPause,
    TimerStop,
    Tab(Tab),
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    Sort(Sort),
    /// Draw on a picture.
    Edit(String),
    TodoDone(usize),
    TodoDelete(usize),
    NoteOpen(u32),
    /// Show a thread of T3 Code.
    Agent(String),
    NoteDismiss(u32),
    NotesClear,
    CopyCode,
    Day(Date),
    Month,
    AgendaMore,
    EventDelete(usize),
    Field(Field),
    Submit(Field),
    /// Link the calendar at this address.
    CalendarAdd(String),
    CalendarsNow,
    /// List what takes the most memory, or what works the hardest.
    TopBy(bool),
    NotionForget,
    Slide(Slide),
    Result(usize),
    Session(Session),
    Wifi(bool),
    RefreshWifi,
    Bluetooth(bool),
    /// Show the picture on the wireless display with this id.
    CastTo(String),
    CastStop,
    /// Pair with the Bluetooth device with this id.
    PairWith(String),
    PairAnswer(bool),
    PairStop,
    Spread(os::cast::Spread),
    SpreadKeep,
    NightLight(bool),
    Awake(Stay),
    /// Mute every microphone, or let them hear again.
    MicMute(bool),
    /// Put the settings away; a sign on the bar brings them back.
    Tuck,
    /// Close them.
    Shut,
    /// Wait for the keys that shall do this from now on.
    Record(Deed),
    /// Switch an accessibility aid.
    Aid(os::access::Aid, bool),
    /// Show what the computer does when it is left alone, plugged in or not.
    HabitsFor(bool),
    /// One step longer, or shorter.
    Habit(os::idle::Habit, bool),
    Connect(String, bool),
    Disconnect,
    Device(String, bool),
    Output(String),
    Mixer,
    Mute,
    MuteApp(String, bool),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    Wallpaper(String),
    ScreenDay(i64),
    Url(String),
    Reveal(String),
    Copy(String),
    Town(Town),
    Set(Change),
    Autostart(bool),
    Claude(Claude),
    /// Ask for a new version now.
    LookForUpdate,
    Update,
    ColorPicker,
    /// Choose a folder to look into for projects.
    AddFolder,
    /// Open a terminal in this folder.
    Terminal(std::path::PathBuf),
    Quit,
    RestartExplorer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, &'static str, Act)>,
    pub score: i32,
}

#[derive(Clone, Debug)]
pub struct Timer {
    pub total: i64,
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
}

/// Something the pill says for a few seconds.
#[derive(Clone, Debug)]
pub struct Toast {
    pub note: os::notify::Note,
    pub until: Instant,
    /// Where a click leads.
    pub to: To,
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Whoever sent it.
    Sender,
    /// This window.
    Window(isize),
    /// A thread of T3 Code.
    Thread(String),
    Update,
    /// This calendar can be linked.
    Calendar(String),
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
    /// When GitHub answered last, in local time.
    pub looked: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    /// In place; this copy is about to end.
    Ready,
    Failed(String),
}
impl Update {
    /// A version newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Fetching(_) | Stage::Ready)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub until: Instant,
}

/// A screenshot the pill has on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    /// Its picture is still on the way there.
    pub away: bool,
}

/// What the pill is showing while closed; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    /// Agents that wait or work, when there is nothing else to tell.
    Agents,
    Volume,
    Toast,
    Shot,
    Code,
    Timer,
    Media,
    /// Something in the agenda that begins within the hour.
    Next {
        title: String,
        start: i64,
    },
    Idle,
}

pub struct State {
    pub cfg: Config,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Local time in seconds.
    pub now: i64,
    pub user: String,

    pub apps: Vec<os::apps::App>,
    pub wins: Vec<os::wins::Win>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    pub tasks: Vec<Task>,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// The same pins as Windows keeps them.
    pub shortcuts: Vec<smooth_core::tasks::Shortcut>,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    pub wanted: RefCell<HashSet<String>>,

    pub track: Option<os::media::Track>,
    pub players: Vec<os::media::Player>,
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, Option<Color>)>,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    pub mixer: bool,
    pub net: os::net::Net,
    pub battery: Option<os::power::Battery>,
    pub screens: Vec<os::power::Screen>,
    pub mode: Option<os::power::Mode>,
    pub plans: Vec<os::power::Plan>,
    pub in_use: os::privacy::InUse,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub traffic: VecDeque<(f32, f32)>,
    pub top: Vec<os::stats::Process>,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    pub toast: Option<Toast>,
    /// The threads of T3 Code, once they are known.
    pub agents: Option<Vec<Agent>>,
    /// Sessions of Claude Code that wait for the user, and the window each is in.
    pub claude: Vec<Told>,
    pub awake: Option<Awake>,
    pub code: Option<Code>,
    pub shot: Option<Shot>,
    pub volume_until: Option<Instant>,
    /// The toast is the answer to a shortcut that was just pressed.
    pub answer_until: Option<Instant>,
    pub tray: Vec<os::tray::Icon>,

    pub weather: Option<Weather>,
    pub towns: Vec<Town>,
    pub events: Vec<Event>,
    /// `top` is about memory.
    pub top_memory: bool,
    pub linked: Vec<Linked>,
    /// The accessibility aids that can be switched, and whether they are on.
    pub aids: Vec<(os::access::Aid, bool)>,
    pub habits: Habits,
    /// The night light, where Windows lets us have it.
    pub night: Option<os::night::Night>,
    /// Displays the picture can go to.
    pub cast: os::cast::Cast,
    /// Bluetooth devices that can be added.
    pub pair: os::pair::Pairing,
    /// There is a token for Notion.
    pub notion: bool,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub accounts: Vec<Plan>,
    pub found: crate::jobs::Found,
    pub github: Vec<(Date, u8, u32)>,
    pub projects: crate::jobs::Projects,
    pub pulls: crate::jobs::Pulls,
    pub update: Update,
    pub wallpaper: Option<Rc<Bitmap>>,
    pub wallpapers: Vec<String>,
    pub recent: Vec<(String, String)>,
    pub timer: Option<Timer>,

    // The interface itself.
    pub tab: Tab,
    pub day: Date,
    pub agenda_from: usize,
    pub month: bool,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    pub sort: Sort,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    pub switch: Vec<isize>,
    pub monitor: isize,
    /// The main one of the screens with a bar.
    pub main: isize,
    /// The page of the settings that was open when they were put away.
    pub tucked: Option<Page>,
    pub recording: Option<Recording>,
    /// Shortcuts Windows would not give us, as somebody else has them.
    pub refused: Vec<Deed>,
    pub claude_ready: bool,
    pub autostart: bool,
}

/// Whether an id from Windows' list means the program at `path`. Apps of the Store are listed by family,
/// `Name_hash`, and lie in a folder `Name_version_kind__hash`.
fn same_program(id: &str, path: &str) -> bool {
    let family = path.split('\\').skip_while(|p| !p.eq_ignore_ascii_case("WindowsApps")).nth(1).and_then(|f| Some((f.split_once('_')?.0, f.rsplit_once('_')?.1)));
    id.eq_ignore_ascii_case(path) || family.is_some_and(|(name, hash)| id.eq_ignore_ascii_case(&format!("{name}_{hash}")))
}
#[test]
fn a_store_app_is_one_program() {
    let teams = r"C:\Program Files\WindowsApps\MSTeams_25.1.2.3_x64__8wekyb3d8bbwe\ms-teams.exe";
    assert!(same_program("MSTeams_8wekyb3d8bbwe", teams));
    assert!(!same_program("Claude_pzs8sxrjxfjjc", teams));
    assert!(same_program(r"c:\apps\discord.exe", r"C:\Apps\Discord.exe"));
    assert!(!same_program("MSTeams_8wekyb3d8bbwe", r"C:\Apps\Discord.exe"));
}

impl State {
    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = smooth_core::color::rgb(0x7aa2f7);
        let now = os::util::local_now();
        State {
            pal: Palette::new(true, accent, cfg.look.tint),
            cfg,
            look,
            accent,
            now,
            user: String::new(),
            apps: vec![],
            wins: vec![],
            owner: Default::default(),
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            agents: None,
            claude: vec![],
            awake: None,
            tasks: vec![],
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            icons: Default::default(),
            wanted: Default::default(),
            track: None,
            players: vec![],
            cover: None,
            levels: Default::default(),
            sound: Default::default(),
            mixer: false,
            net: Default::default(),
            battery: None,
            screens: vec![],
            mode: None,
            plans: vec![],
            in_use: Default::default(),
            stats: Default::default(),
            cpu: Default::default(),
            traffic: Default::default(),
            top: vec![],
            notes: vec![],
            notes_denied: false,
            toast: None,
            code: None,
            shot: None,
            volume_until: None,
            answer_until: None,
            tray: vec![],
            weather: None,
            towns: vec![],
            events: vec![],
            top_memory: false,
            linked: vec![],
            aids: vec![],
            habits: Habits::default(),
            night: None,
            cast: Default::default(),
            pair: Default::default(),
            notion: false,
            own: vec![],
            todos: vec![],
            stash: Default::default(),
            screen: Default::default(),
            accounts: vec![],
            found: Default::default(),
            github: vec![],
            projects: Default::default(),
            pulls: Default::default(),
            update: Update::default(),
            wallpaper: None,
            wallpapers: vec![],
            recent: vec![],
            timer: None,
            tab: Tab::Stash,
            day: Date::of(now),
            agenda_from: 0,
            month: false,
            drafts: Default::default(),
            field: None,
            results: vec![],
            clips: vec![],
            sort: Sort::All,
            selected: 0,
            screen_day: 0,
            wifi_ask: None,
            switch: vec![],
            monitor: 0,
            main: 0,
            tucked: None,
            recording: None,
            refused: vec![],
            claude_ready: false,
            autostart: false,
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    pub fn h24(&self) -> bool {
        use smooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        let (id, name) = (&n.aumid, &n.app);
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).clone()
    }
    pub fn app_name(&self, id: &str) -> String {
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    /// Programs that are recording. Windows no longer writes that down for all of them, so whoever
    /// has a microphone open counts too.
    pub fn listening(&self) -> Vec<String> {
        let mut out = self.in_use.microphone.clone();
        out.extend(self.sound.listeners.iter().filter(|l| !self.in_use.microphone.iter().any(|m| same_program(m, l))).cloned());
        out
    }
    /// Whether an icon of the tray is worth showing: next to the shell's own sign the one of Windows says nothing new.
    pub fn in_tray(&self, t: &os::tray::Icon) -> bool {
        t.available() && !(t.of_microphone() && !self.sound.listeners.is_empty())
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    /// Whether the bar of a screen leaves out what is on the others.
    fn own_only(&self, monitor: isize) -> bool {
        let b = &self.cfg.bar;
        b.all_screens && (b.apps_on == AppsOn::Own || b.apps_on == AppsOn::MainAndOwn && monitor != self.main)
    }
    /// The app buttons of one screen.
    pub fn tasks_on(&self, monitor: isize) -> Vec<Task> {
        if !self.own_only(monitor) {
            return self.tasks.clone();
        }
        smooth_core::tasks::only(&self.tasks, monitor == self.main, |h| self.wins.iter().any(|w| w.hwnd == h && w.monitor == monitor))
    }
    /// The windows an app button of that screen stands for, front to back. If they are all elsewhere, those.
    pub fn windows_on(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let all: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect();
        let own: Vec<_> = all.iter().copied().filter(|w| w.monitor == monitor).collect();
        if own.is_empty() || !self.own_only(monitor) {
            all
        } else {
            own
        }
    }
    pub fn pill(&self) -> Pill {
        let now = Instant::now();
        let toast = self.toast.as_ref().map(|t| t.until).filter(|t| *t > now);
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        if self.volume_until.is_some_and(|t| t > now) {
            Pill::Volume
        } else if shot.is_some() && shot > toast {
            // Of these two whichever came last.
            Pill::Shot
        } else if toast.is_some() {
            Pill::Toast
        } else if self.code.as_ref().is_some_and(|c| c.until > now) {
            Pill::Code
        } else if self.timer.is_some() {
            Pill::Timer
        } else {
            self.pill_at_ease()
        }
    }
    /// What the pill shows when nothing presses. What begins within ten minutes goes before the music.
    fn pill_at_ease(&self) -> Pill {
        let next = self.next_event();
        let close = next.is_some_and(|e| e.0 - self.now <= remind::AHEAD);
        if !close && self.claude.is_empty() && self.track.as_ref().is_some_and(|t| t.playing) {
            Pill::Media
        } else if let Some((start, title, _)) = next.filter(|_| close || self.claude.is_empty()) {
            Pill::Next { title: title.into(), start }
        } else if !self.claude.is_empty() || !self.busy_agents().is_empty() {
            Pill::Agents
        } else if self.track.is_some() {
            Pill::Media
        } else {
            Pill::Idle
        }
    }
    /// How many pull requests wait for the user, once that is known.
    pub fn pulls_waiting(&self) -> Option<usize> {
        match &self.pulls {
            crate::jobs::Pulls::Here(v) if self.cfg.feeds.pulls => Some(v.iter().filter(|p| p.waits()).count()),
            _ => None,
        }
    }
    /// T3 Code, if it is installed.
    pub fn t3(&self) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.name.starts_with("T3 Code"))
    }
    /// The agents that wait for the user, or else those at work, if that is of interest.
    pub fn busy_agents(&self) -> Vec<&Agent> {
        let all = || self.agents.iter().flatten();
        let waiting: Vec<_> = all().filter(|a| a.phase.waits()).collect();
        if waiting.is_empty() && self.cfg.alerts.agents == Agents::All {
            all().filter(|a| a.phase == Phase::Working).collect()
        } else {
            waiting
        }
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w) || self.claude.iter().any(|a| a.window == *w))
            || !t.windows.is_empty() && self.t3().is_some_and(|a| a.id == t.id) && self.agents.iter().flatten().any(|a| a.phase.waits())
    }
    /// Linked events and own entries that have a time of day: start, title, place.
    fn with_a_time(&self) -> impl Iterator<Item = (i64, &str, &str)> {
        let linked = self.events.iter().filter(|e| !e.all_day).map(|e| (e.start, e.title.as_str(), e.place.as_str()));
        // An own entry at midnight was given no time.
        linked.chain(self.own.iter().filter(|e| minutes(e.start) != 0).map(|e| (e.start, e.title.as_str(), "")))
    }
    /// The same in order, and what is there twice only once.
    pub fn timed(&self) -> Vec<(i64, &str, &str)> {
        let mut v: Vec<_> = self.with_a_time().collect();
        v.sort_by_key(|e| (e.0, e.1));
        v.dedup_by_key(|e| (e.0, e.1));
        v
    }
    /// What starts within the hour, or has only just.
    fn next_event(&self) -> Option<(i64, &str, &str)> {
        self.with_a_time().filter(|e| e.0 >= self.now - 300 && e.0 <= self.now + 3600).min_by_key(|e| e.0)
    }
    /// Events of one day, own ones included, in order: start, end, title, place, index of an own event.
    pub fn agenda(&self, day: Date) -> Vec<(i64, i64, String, String, Option<usize>, String)> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<_> = self
            .events
            .iter()
            .filter(|e| e.start < b && e.end.max(e.start + 1) > a)
            .map(|e| (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.clone(), e.place.clone(), None, e.link.clone()))
            .collect();
        v.extend(self.own.iter().enumerate().filter(|(_, e)| e.start >= a && e.start < b).map(|(i, e)| (e.start, e.start, e.title.clone(), String::new(), Some(i), String::new())));
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        v
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_second_screen_shows_what_is_on_it() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.main = 1;
        for (hwnd, id, monitor) in [(10, "a", 1), (11, "a", 2), (12, "b", 1)] {
            st.wins.push(os::wins::Win { hwnd, title: "x".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: false, monitor });
            st.owner.insert(hwnd, id.into());
        }
        let task = |id: &str, windows: &[isize], pinned| Task { id: id.into(), windows: windows.to_vec(), pinned };
        st.tasks = vec![task("pin", &[], true), task("a", &[10, 11], false), task("b", &[12], false)];
        let shown = |st: &State, m| st.tasks_on(m).iter().map(|t| format!("{}{}", t.id, t.windows.len())).collect::<Vec<_>>().join(" ");
        let windows = |st: &State, id, m| st.windows_on(id, m).iter().map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "pin0 a2 b1".into()));
        st.cfg.bar.apps_on = AppsOn::MainAndOwn;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "a1".into()));
        assert_eq!((windows(&st, "a", 1), windows(&st, "a", 2)), (vec![10, 11], vec![11]));
        assert_eq!(windows(&st, "b", 2), [12], "better the one elsewhere than a second one");
        st.cfg.bar.apps_on = AppsOn::Own;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a1 b1".into(), "a1".into()));
        // With a single bar nothing may go missing.
        st.cfg.bar.all_screens = false;
        assert_eq!(shown(&st, 1), "pin0 a2 b1");
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true, ..Default::default() }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }
    #[test]
    fn what_begins_soon_goes_before_the_music() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        let linked = |title: &str, start, all_day| Event { title: title.into(), start, end: start + 1800, all_day, ..Default::default() };
        let own = |title: &str, start| OwnEvent { title: title.into(), start };
        st.events = vec![linked("Holiday", d.at(0), true), linked("Review", d.at(900), false)];
        st.own = vec![own("Call", d.at(870)), own("Review", d.at(900)), own("Sometime", d.at(0))];
        assert_eq!(st.timed().iter().map(|e| e.1).collect::<Vec<_>>(), ["Call", "Review"]);
        st.track = Some(os::media::Track {
            app: "p".into(),
            title: "Song".into(),
            artist: String::new(),
            cover: None,
            playing: true,
            position: 0.0,
            duration: 0.0,
            at: Instant::now(),
            can_next: false,
            can_prev: false,
            can_seek: false,
            sources: 1,
        });
        st.now = d.at(830);
        assert_eq!(st.pill(), Pill::Media);
        st.now = d.at(860);
        assert_eq!(st.pill(), Pill::Next { title: "Call".into(), start: d.at(870) });
        st.track = None;
        st.now = d.at(830);
        assert_eq!(st.pill(), Pill::Next { title: "Call".into(), start: d.at(870) });
    }
    #[test]
    fn the_pill_shows_events_of_your_own() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        let own = |title: &str, start| OwnEvent { title: title.into(), start };
        st.now = d.at(14 * 60 + 30);
        st.own = vec![own("Later", d.at(16 * 60)), own("Dentist", d.at(15 * 60))];
        assert_eq!(st.pill(), Pill::Next { title: "Dentist".into(), start: d.at(15 * 60) });
        st.events = vec![Event { title: "Call".into(), place: String::new(), start: d.at(14 * 60 + 45), end: d.at(15 * 60), ..Default::default() }];
        assert_eq!(st.pill(), Pill::Next { title: "Call".into(), start: d.at(14 * 60 + 45) });
        // One without a time is kept at midnight, and does not start then.
        st.now = d.at(23 * 60 + 30);
        st.own = vec![own("Birthday", d.add(1).at(0))];
        assert_eq!(st.next_event(), None);
    }
}
