//! Work done away from the interface: files, network, pictures. Each job sends its result back.
use crate::state::{Linked, Trouble};
use smooth_core::agents::Agent;
use smooth_core::color::Color;
use smooth_core::date::{self, Date};
use smooth_core::feeds::{self, Town, Weather};
use smooth_core::git;
use smooth_core::i18n::tr;
use smooth_core::ics::{self, Event};
use smooth_core::quota;
use smooth_core::removal::Remove;
use smooth_core::stash::{is_shot, Picture, StashKind};
use smooth_core::usage::{self, Plan};
use smooth_platform as os;
use smooth_platform::image::Pixels;
use smooth_platform::util::{data_dir, hwnd, thread, to_local};
use smooth_platform::Post;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// Everything that arrives from other threads.
pub enum Msg {
    Key(os::keys::Key),
    Track(Option<os::media::Track>),
    Players(Vec<os::media::Player>),
    Levels([f32; os::audio::BANDS]),
    Sound(os::audio::Sound),
    Net(os::net::Net),
    Cast(os::cast::Cast),
    Pair(os::pair::Pairing),
    /// The accessibility aids, and whether switching one has worked, if that was asked for.
    Aids(Vec<(os::access::Aid, bool)>, Option<bool>),
    Screens(Vec<os::power::Screen>),
    Schemes((Option<os::power::Mode>, Vec<os::power::Plan>, bool)),
    InUse(os::privacy::InUse),
    Notes(os::notify::Event),
    Tray(os::tray::Event),
    Windows(os::wins::Change),
    Stats(os::stats::Stats, Option<Vec<os::stats::Process>>),
    Copied(Copied),
    /// The pointer moves with something dragged out of the stash.
    Dragged,
    /// It has been let go; `true` when somebody took it.
    Taken(bool),
    Icon(String, Option<Pixels>),
    /// The id and the name of an app that is gone, or what went wrong.
    Uninstalled(String, String, Result<(), String>),
    Apps(Vec<os::apps::App>),
    /// The app files were let go on, and the files it could not be given.
    Unopened(String, Vec<String>),
    /// Installed apps changed on this computer.
    AppsChanged,
    /// What is pinned to the Windows taskbar.
    Pins(Vec<smooth_core::tasks::Shortcut>),
    Name(String, String),
    Recent(Vec<(String, String)>),
    Files(String, Vec<os::files::Hit>),
    Weather(Option<Weather>),
    Towns(Vec<Town>),
    /// What is in the linked calendars, how each of them is, and which round of asking that was.
    Events(Vec<Event>, Vec<Linked>, u64),
    Github(Vec<(Date, u8, u32)>),
    /// And the folders that were looked into for them besides the usual ones.
    Projects(Projects, Vec<String>),
    Pulls(Pulls),
    /// A folder with projects in it was chosen.
    ChosenFolder(String),
    Limits(Vec<Plan>, Found),
    Release(crate::update::Answer),
    /// How much of the new version is here, 0–1.
    Fetched(f32),
    /// It is in place, or what went wrong.
    /// Whether the new version is in place; not if somebody came back who was meant to be away.
    Updated(Result<bool, String>),
    /// The threads of T3 Code, if they could be read.
    Agents(Option<Vec<Agent>>),
    /// A small picture of the desktop, its colour, and blurred ones for glass, by screen.
    Wallpaper(Pixels, Option<Color>, Vec<(isize, Pixels)>),
    Wallpapers(Vec<String>),
    ChosenIcon(String, String),
    /// Colour under the pointer while picking; `true` when it was clicked.
    Picked(Option<(Color, i32, i32, bool)>),
}

/// A way back to the interface's thread, which it wakes up.
#[derive(Clone)]
pub struct Link {
    tx: Sender<Msg>,
    host: isize,
    woken: Arc<AtomicBool>,
}
impl Link {
    pub fn new(host: isize) -> (Link, Receiver<Msg>) {
        let (tx, rx) = channel();
        (Link { tx, host, woken: Default::default() }, rx)
    }
    pub fn send(&self, m: Msg) {
        let _ = self.tx.send(m);
        // One wake-up is enough for any number of messages.
        if !self.woken.swap(true, SeqCst) {
            unsafe {
                let _ = PostMessageW(Some(hwnd(self.host)), crate::win::WAKE, WPARAM(0), LPARAM(0));
            }
        }
    }
    /// Call before reading the messages.
    pub fn awake(&self) {
        self.woken.store(false, SeqCst);
    }
    pub fn post<T: 'static>(&self, wrap: fn(T) -> Msg) -> Post<T> {
        let me = Mutex::new(self.clone());
        Arc::new(move |v| me.lock().unwrap().send(wrap(v)))
    }
}

/// Loads pictures. Windows takes some 35 ms for one icon of a store app, hence several threads.
pub struct Loader(Sender<(String, Option<isize>)>);
impl Loader {
    pub fn new(link: &Link) -> Loader {
        let (tx, rx) = channel::<(String, Option<isize>)>();
        let rx = Arc::new(Mutex::new(rx));
        for _ in 0..4 {
            let (rx, link) = (rx.clone(), link.clone());
            thread("pictures", move || loop {
                let Ok((key, window)) = rx.lock().unwrap().recv() else { return };
                let p = crate::icons::load(&key, window);
                link.send(Msg::Icon(key, p));
            });
        }
        Loader(tx)
    }
    pub fn load(&self, key: String, window: Option<isize>) {
        let _ = self.0.send((key, window));
    }
}

pub struct Copied {
    pub kind: StashKind,
    pub picture: Option<Picture>,
    /// A small version of a screenshot, to show at once.
    pub small: Option<Pixels>,
}

/// Reads what was copied, when told that something was. Programs may take their time to hand it over,
/// and a big picture takes a while to save.
pub fn clips(link: &Link) -> Sender<()> {
    let (tx, rx) = channel::<()>();
    let link = link.clone();
    thread("clipboard", move || {
        let mut sequence = 0;
        while rx.recv().is_ok() {
            // Of several in a row only the last is still there.
            while rx.try_recv().is_ok() {}
            // What we copied ourselves is already where it belongs.
            if os::clipboard::owner() == link.host {
                continue;
            }
            // Asked first: the program may be gone once its picture has been read.
            let from = os::clipboard::owner_program().unwrap_or_default();
            let plain = |kind| Some(Copied { kind, picture: None, small: None });
            let c = os::clipboard::read_changed(0, &mut sequence).and_then(|c| match c {
                os::clipboard::Clip::Text(t) => plain(StashKind::Text(t)),
                os::clipboard::Clip::Files(f) => plain(StashKind::Files(f)),
                os::clipboard::Clip::Image(p) => keep_picture(&p, None, &from),
                os::clipboard::Clip::Png(b) => keep_picture(&os::image::decode(&b, 0).ok()?, Some(&b), &from),
            });
            if let Some(c) = c {
                link.send(Msg::Copied(c));
            }
        }
    });
    tx
}
/// The longer side of a picture that is looked at closely.
pub const BIG: u32 = 720;
/// Save a picture that was copied. It gets a name that says something wherever it is dragged to, in a
/// folder of its own.
fn keep_picture(p: &Pixels, png: Option<&[u8]>, from: &str) -> Option<Copied> {
    let shot = is_shot(from, os::keys::since_snip());
    let dir = data_dir().join("stash");
    // The same picture gets the same name, so copying it twice keeps it once.
    let sum = p.bgra.as_chunks::<8>().0.iter().fold(p.w as u64 * 31 + p.h as u64, |h, c| (h.rotate_left(5) ^ u64::from_le_bytes(*c)).wrapping_mul(0x517c_c1b7_2722_0a95));
    let own = dir.join(format!("{sum:016x}"));
    // Versions before 0.4 had no folders.
    let old = own.with_extension("png");
    let there = || std::fs::read_dir(&own).ok()?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "png"));
    let path = match Some(old).filter(|o| o.exists()).or_else(there) {
        Some(p) => p,
        None => {
            std::fs::create_dir_all(&own).ok()?;
            let what = if shot { tr("Screenshot") } else { tr("Picture") };
            let path = own.join(format!("{what} {}.png", date::stamp(os::util::local_now())));
            match png {
                Some(b) => smooth_core::store::write_atomic(&path, b).ok()?,
                None => os::image::save_png(&path, p).ok()?,
            }
            path
        }
    };
    let k = (BIG as f32 / p.w.max(p.h) as f32).min(1.0);
    Some(Copied {
        picture: Some(Picture { w: p.w, h: p.h, bytes: path.metadata().map_or(0, |m| m.len()), shot }),
        small: shot.then(|| p.shrink((p.w as f32 * k) as u32, (p.h as f32 * k) as u32)),
        kind: StashKind::Image(path.to_string_lossy().into_owned()),
    })
}

#[derive(Clone, Copy)]
pub struct StatsAsk {
    pub disks: bool,
    pub disk_activity: bool,
    pub top: Option<bool>,
}

/// Measures the computer when asked: `Some(true)` also lists what takes the most memory, `Some(false)` processor.
pub fn stats(link: &Link) -> Sender<StatsAsk> {
    let (tx, rx) = channel::<StatsAsk>();
    let link = link.clone();
    thread("stats", move || {
        let mut s = os::stats::Sampler::default();
        let mut last: Option<std::time::Instant> = None;
        while let Ok(mut ask) = rx.recv() {
            // Everything is measured since the last look: right after it the numbers would mean nothing.
            if let Some(t) = last {
                std::thread::sleep(std::time::Duration::from_millis(400).saturating_sub(t.elapsed()));
            }
            while let Ok(next) = rx.try_recv() {
                ask = next;
            }
            let now = s.sample(ask.disks, ask.disk_activity);
            last = Some(std::time::Instant::now());
            let list = match ask.top {
                Some(m) => Some(s.top(6, m)),
                None => {
                    s.clear_top();
                    None
                }
            };
            link.send(Msg::Stats(now, list));
        }
    });
    tx
}

/// Switches an accessibility aid, or only looks how they are.
pub fn aids(link: &Link) -> Sender<Option<(os::access::Aid, bool)>> {
    let (tx, rx) = channel::<Option<(os::access::Aid, bool)>>();
    let link = link.clone();
    thread("aids", move || {
        while let Ok(asked) = rx.recv() {
            let done = asked.map(|(a, on)| os::access::switch(a, on));
            link.send(Msg::Aids(os::access::look(), done));
        }
    });
    tx
}

static APPS: AtomicU64 = AtomicU64::new(0);
pub fn apps(link: &Link) {
    let link = link.clone();
    let turn = APPS.fetch_add(1, SeqCst) + 1;
    thread("apps", move || {
        // Quick to read, so the bar does not wait for the list of apps to have its pins.
        link.send(Msg::Pins(os::apps::taskbar_pins()));
        let mut v = os::apps::installed();
        for g in os::apps::steam() {
            // Keep the Start shortcut and let the manifest supply the game folder.
            if let Some(a) = v.iter_mut().find(|a| smooth_core::tasks::same_steam_game(&a.id, &a.name, &g.id, &g.name)) {
                if a.id == g.id && a.place.is_empty() {
                    a.place = g.place;
                }
            } else {
                v.push(g);
            }
        }
        v.sort_by_key(|a| a.name.chars().flat_map(|c| smooth_core::search::fold(c).to_lowercase()).collect::<String>());
        // A newer scan has started in the meantime.
        if APPS.load(SeqCst) == turn {
            link.send(Msg::Apps(v));
        }
    });
}
/// Remove an app, and tell when it is gone. An uninstaller asks questions and starts others to do the
/// work, so what counts is the list of Windows. After ten minutes nobody waits any more.
pub fn uninstall(link: &Link, a: os::apps::App) {
    let link = link.clone();
    thread("uninstall", move || {
        let there = || match &a.remove {
            Remove::Entry(e) => os::apps::listed(e),
            Remove::Steam(_) => os::apps::steam().iter().any(|g| g.id == a.id),
            _ => false,
        };
        let done = match os::apps::uninstall(&a.remove) {
            Ok(false) => return,
            Ok(true) => {
                let mut turns = 0;
                while there() {
                    turns += 1;
                    if turns > 300 {
                        return;
                    }
                    std::thread::sleep(Duration::from_secs(2));
                }
                Ok(())
            }
            Err(e) => Err(e),
        };
        link.send(Msg::Uninstalled(a.id, a.name, done));
    });
}
pub fn describe(link: &Link, exe: String) {
    let link = link.clone();
    thread("name", move || {
        let name = os::wins::describe(&exe);
        link.send(Msg::Name(exe, name));
    });
}
pub fn recent(link: &Link) {
    let link = link.clone();
    thread("recent", move || link.send(Msg::Recent(os::apps::recent(6))));
}
pub fn wallpapers(link: &Link) {
    let link = link.clone();
    thread("wallpapers", move || link.send(Msg::Wallpapers(os::wallpaper::choices(60))));
}

static QUERY: AtomicU64 = AtomicU64::new(0);
pub fn files(link: &Link, query: String) {
    let link = link.clone();
    let turn = QUERY.fetch_add(1, SeqCst) + 1;
    thread("files", move || {
        const MAX: usize = 8;
        // Something else may be typed in the meantime.
        let current = || QUERY.load(SeqCst) == turn;
        let mut hits = os::files::search(&query, MAX).unwrap_or_default();
        if current() {
            link.send(Msg::Files(query.clone(), hits.clone()));
        }
        if hits.len() < MAX && current() {
            let more = os::files::elsewhere(&query, MAX - hits.len());
            if !more.is_empty() && current() {
                hits.extend(more);
                link.send(Msg::Files(query, hits));
            }
        }
    });
}

pub fn weather(link: &Link, t: &Town) {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.3}&longitude={:.3}&current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code,is_day&hourly=temperature_2m,weather_code,precipitation_probability&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=7",
        t.lat, t.lon
    );
    let link = link.clone();
    thread("weather", move || link.send(Msg::Weather(os::web::get(&url).ok().and_then(|j| feeds::weather(&j)))));
}
pub fn towns(link: &Link, name: &str) {
    // It knows `zh`, but not `zh-tw`.
    let lang = smooth_core::i18n::language_code().split('-').next().unwrap_or("en");
    let url = format!("https://geocoding-api.open-meteo.com/v1/search?count=6&language={lang}&name={}", smooth_core::search::encode(name));
    let link = link.clone();
    thread("towns", move || link.send(Msg::Towns(os::web::get(&url).map(|j| feeds::towns(&j)).unwrap_or_default())));
}
static ROUND: AtomicU64 = AtomicU64::new(0);
/// Whether nobody has asked for the calendars again since that round.
pub fn latest(round: u64) -> bool {
    ROUND.load(SeqCst) == round
}
/// The token of Notion, locked up.
pub fn notion_file() -> PathBuf {
    data_dir().join("notion.key")
}
/// What the events of a calendar are marked with. An address may be a secret, so it is not told.
pub fn mark(key: &str) -> String {
    if key.starts_with("notion:") {
        key.into()
    } else {
        format!("{:016x}", hash(key))
    }
}
fn copies() -> PathBuf {
    data_dir().join("calendars")
}
/// Copies of calendars are lying about.
pub fn leftovers() -> bool {
    std::fs::read_dir(copies()).is_ok_and(|mut d| d.next().is_some())
}
/// No calendar is larger. One that is cut off would look complete.
const MOST: usize = 64 << 20;
/// Calendars from two months ago to next year; one that cannot be fetched keeps its last copy. `hidden`: databases of Notion.
pub fn calendars(link: &Link, urls: Vec<String>, hidden: Vec<String>) {
    let link = link.clone();
    let round = ROUND.fetch_add(1, SeqCst) + 1;
    thread("calendars", move || {
        let today = Date::of(os::util::local_now());
        let days = (today.add(-60), today.add(370));
        let dir = copies();
        let _ = std::fs::create_dir_all(&dir);
        let (mut all, mut linked, mut copies) = (vec![], vec![], vec![]);
        for u in &urls {
            let copy = dir.join(format!("{:016x}.ics", hash(u)));
            let (text, trouble) = match os::web::fetch(u, MOST, |_| {}).map(|b| String::from_utf8_lossy(&b).into_owned()) {
                Ok(t) if t.contains("BEGIN:VCALENDAR") && t.contains("END:VCALENDAR") => (Some(t), None),
                Ok(t) if t.contains("BEGIN:VCALENDAR") => (None, Some(Trouble::Away)),
                Ok(_) => (None, Some(Trouble::Strange)),
                Err(e) if os::web::missing(&e) || os::web::refused(&e) => (None, Some(Trouble::Gone)),
                Err(_) => (None, Some(Trouble::Away)),
            };
            if !latest(round) {
                return;
            }
            if let Some(t) = &text {
                let _ = smooth_core::store::write_atomic(&copy, t.as_bytes());
            }
            let text = text.or_else(|| std::fs::read_to_string(&copy).ok()).unwrap_or_default();
            let mut v = ics::events(&text, days.0, days.1, &to_local);
            v.iter_mut().for_each(|e| e.from = mark(u));
            linked.push(Linked { key: u.clone(), name: ics::name(&text).unwrap_or_default(), count: v.len(), trouble, at: os::util::local_now() });
            all.extend(v);
            copies.push(copy);
        }
        if notion_file().exists() {
            let Some((v, l)) = notion(&dir, days, &hidden, round, &mut copies) else { return };
            all.extend(v);
            linked.extend(l);
        }
        // Copies of calendars that are no longer linked are nobody's business any more.
        for f in std::fs::read_dir(&dir).into_iter().flatten().flatten().filter(|f| !copies.contains(&f.path())) {
            if latest(round) {
                let _ = std::fs::remove_file(f.path());
            }
        }
        all.sort_by_key(|e| e.start);
        link.send(Msg::Events(all, linked, round));
    });
}
/// How many databases are read, and how many hundreds of pages of each.
const DATABASES: usize = 40;
const HUNDREDS: usize = 10;

/// What the token of Notion may read. `None`: somebody has asked again, so nobody is waiting for this.
fn notion(dir: &std::path::Path, (from, to): (Date, Date), hidden: &[String], round: u64, copies: &mut Vec<PathBuf>) -> Option<(Vec<Event>, Vec<Linked>)> {
    use smooth_core::notion::{self, Source};
    let now = os::util::local_now();
    let whole = |count, trouble| Linked { key: "notion".into(), name: "Notion".into(), count, trouble, at: now };
    let token = std::fs::read(notion_file()).ok().and_then(|b| os::util::unseal(&b)).and_then(|b| String::from_utf8(b).ok());
    // Locked up by another user or on another computer.
    let Some(token) = token.as_deref().and_then(notion::token) else { return Some((vec![], vec![whole(0, Some(Trouble::Refused))])) };
    let headers = format!("Authorization: Bearer {token}\r\nNotion-Version: {}\r\nContent-Type: application/json\r\n", notion::VERSION);
    let ask = |path: &str, body: &str| {
        let mut wait = 1;
        loop {
            match os::web::ask(&format!("{}{path}", notion::HOST), &headers, body) {
                Err(e) if os::web::hurried(&e) && wait <= 4 && latest(round) => std::thread::sleep(Duration::from_secs(wait)),
                r => return r,
            }
            wait *= 2;
        }
    };
    let trouble = |e: &windows::core::Error| if os::web::refused(e) { Trouble::Refused } else { Trouble::Away };
    let (list, mut wrong) = (dir.join("notion.json"), None);
    let (mut sources, mut cursor): (Vec<Source>, _) = (vec![], None);
    for _ in 0..HUNDREDS {
        match ask("search", &notion::search(cursor.as_deref())) {
            Ok(t) => match notion::sources(&t) {
                Some((v, next)) => {
                    sources.extend(v);
                    cursor = next;
                }
                None => wrong = Some(Trouble::Away),
            },
            Err(e) => wrong = Some(trouble(&e)),
        }
        if !latest(round) {
            return None;
        }
        if cursor.is_none() || wrong.is_some() || sources.len() >= DATABASES {
            break;
        }
    }
    copies.push(list.clone());
    match wrong {
        // Who may no longer read it should not go on seeing it.
        Some(Trouble::Refused) => return Some((vec![], vec![whole(0, wrong)])),
        Some(_) => sources = smooth_core::store::load::<Vec<(String, String, String)>>(&list).into_iter().map(|(id, name, date)| Source { id, name, date }).collect(),
        None => {
            sources.truncate(DATABASES);
            let kept: Vec<_> = sources.iter().map(|s| (&s.id, &s.name, &s.date)).collect();
            let _ = smooth_core::store::save(&list, &kept);
        }
    }
    let mut linked = vec![whole(sources.len(), wrong.or(sources.is_empty().then_some(Trouble::Nothing)))];
    let mut all = vec![];
    for s in &sources {
        let key = format!("notion:{}", s.id);
        if hidden.contains(&s.id) {
            linked.push(Linked { key, name: s.name.clone(), at: now, ..Default::default() });
            continue;
        }
        let copy = dir.join(format!("notion-{}.json", s.id));
        // Without an answer to the first question there is no point in asking the next.
        let (mut v, mut cursor, mut trouble_here) = (vec![], None, wrong);
        for _ in 0..HUNDREDS {
            if trouble_here.is_some() {
                break;
            }
            match ask(&format!("data_sources/{}/query", s.id), &notion::query(s, from, to, cursor.as_deref())).map(|t| notion::events(&t, s, &to_local, &os::util::zone_to_utc)) {
                Ok(Some((more, next))) => {
                    v.extend(more.into_iter().filter(|e| e.end.max(e.start + 1) > from.at(0)));
                    cursor = next;
                }
                Ok(None) => trouble_here = Some(Trouble::Away),
                Err(e) if os::web::missing(&e) => trouble_here = Some(Trouble::Gone),
                Err(e) => trouble_here = Some(trouble(&e)),
            }
            if !latest(round) {
                return None;
            }
            if cursor.is_none() {
                break;
            }
        }
        match trouble_here {
            None => drop(smooth_core::store::save(&copy, &v)),
            Some(Trouble::Away) => v = smooth_core::store::load(&copy),
            Some(_) => v.clear(),
        }
        copies.push(copy);
        v.iter_mut().for_each(|e| e.from = mark(&key));
        linked.push(Linked { key, name: s.name.clone(), count: v.len(), trouble: trouble_here, at: now });
        all.extend(v);
    }
    Some((all, linked))
}
fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}
pub fn github(link: &Link, user: &str) {
    if user.is_empty() || !user.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return;
    }
    let url = format!("https://github.com/users/{user}/contributions");
    let link = link.clone();
    thread("github", move || {
        if let Ok(t) = os::web::get(&url) {
            link.send(Msg::Github(feeds::contributions(&t)));
        }
    });
}

/// A program that comes with others: on the path, or where its installer puts it.
fn program(name: &str, usual: &[(&str, &str)]) -> Option<PathBuf> {
    let on_path = std::env::var_os("PATH").into_iter().flat_map(|p| std::env::split_paths(&p).collect::<Vec<_>>());
    let usual = usual.iter().filter_map(|(v, dir)| Some(PathBuf::from(std::env::var_os(v)?).join(dir)));
    // Never the one in the folder we happen to be in.
    on_path.filter(|d| d.is_absolute()).chain(usual).map(|d| d.join(name)).find(|p| p.is_file())
}
/// What is known about the projects on this computer.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Projects {
    #[default]
    Looking,
    /// Git is not installed.
    NoGit,
    Here(Vec<git::Repo>),
}
/// More than that nobody has open at once.
const PROJECTS: usize = 8;
/// Where people keep their projects, in their own folder. Not where downloads are unpacked.
const USUAL: [&str; 11] = [r"source\repos", "repos", "projects", "code", "dev", "git", "src", "workspace", "github", r"Documents\GitHub", r"Documents\projects"];

/// Looks for projects and asks Git about each. Nothing leaves this computer: how far the server is, is what Git knew last.
pub fn projects(link: &Link, folders: &[String]) {
    let (link, folders) = (link.clone(), folders.to_vec());
    thread("projects", move || {
        let mut roots: Vec<_> = folders.iter().map(PathBuf::from).collect();
        if let Some(home) = std::env::var_os("USERPROFILE") {
            roots.extend(USUAL.iter().map(|d| PathBuf::from(&home).join(d)));
        }
        link.send(Msg::Projects(projects_in(&roots, &worked_in()), folders));
    });
}
fn projects_in(roots: &[PathBuf], seen: &[PathBuf]) -> Projects {
    let Some(exe) = program("git.exe", &[("ProgramFiles", r"Git\cmd"), ("LOCALAPPDATA", r"Programs\Git\cmd")]) else {
        return Projects::NoGit;
    };
    let ask = |path: PathBuf| {
        let mut c = std::process::Command::new(&exe);
        let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
        let Some(git) = git::harmless(&path) else { return git::Repo { name, state: None, path } };
        // Only looking: no locks, no questions, and nothing the project names for watching its files. Nor into the
        // projects inside it, which have settings of their own.
        c.env("GIT_OPTIONAL_LOCKS", "0")
            .env("GIT_NO_LAZY_FETCH", "1")
            .env("GIT_TERMINAL_PROMPT", "0")
            .args(["-c", "core.fsmonitor=false", "-C"])
            .arg(&path)
            .arg("--git-dir")
            .arg(git)
            .arg("--work-tree")
            .arg(&path);
        c.args(["status", "--porcelain=v2", "--branch", "--ignore-submodules=dirty"]);
        let said = os::util::output_of(&mut c, Duration::from_secs(5)).filter(|o| o.1);
        git::Repo { name, state: said.and_then(|o| git::state(&o.0)), path }
    };
    Projects::Here(git::projects(roots, seen, PROJECTS).into_iter().map(ask).collect())
}
/// The folders Claude Code worked in lately.
fn worked_in() -> Vec<PathBuf> {
    use std::io::Read;
    let inside = |p: PathBuf| std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path());
    let mut dirs: Vec<_> = claude_projects().map(inside).into_iter().flatten().filter_map(|d| Some((age(&d)?, d))).collect();
    dirs.sort_by_key(|d| std::cmp::Reverse(d.0));
    let newest = |d: PathBuf| inside(d).filter(|f| f.extension().is_some_and(|e| e == "jsonl")).filter_map(|f| Some((age(&f)?, f))).max();
    let start = |f: PathBuf| {
        let mut b = vec![];
        std::fs::File::open(f).ok()?.take(64 << 10).read_to_end(&mut b).ok()?;
        git::worked_in(&String::from_utf8_lossy(&b))
    };
    dirs.into_iter().take(20).filter_map(|d| start(newest(d.1)?.1)).collect()
}

/// What is known about pull requests.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Pulls {
    #[default]
    Asking,
    /// `gh` is not installed.
    NoGh,
    /// It gave no answer: nobody has signed in, or there is no network.
    Silent,
    Here(Vec<git::Pull>),
}
/// Asks GitHub through `gh`, which has signed in by itself. Smooth never sees the token.
pub fn pulls(link: &Link) {
    let link = link.clone();
    thread("pulls", move || {
        let answer = match program("gh.exe", &[("ProgramFiles", "GitHub CLI"), ("LOCALAPPDATA", r"Programs\GitHub CLI"), ("LOCALAPPDATA", r"Microsoft\WinGet\Links")]) {
            None => Pulls::NoGh,
            Some(gh) => {
                // It also calls it a failure when one organization of several wants another sign-in, and still says the rest.
                let said = os::util::output_of(std::process::Command::new(gh).args(["api", "graphql", "-f", git::QUESTION]), Duration::from_secs(20));
                said.and_then(|t| git::pulls(&t.0)).map_or(Pulls::Silent, Pulls::Here)
            }
        };
        link.send(Msg::Pulls(answer));
    });
}
pub fn choose_folder(link: &Link) {
    let link = link.clone();
    thread("folder", move || {
        if let Some(p) = crate::pick::folder() {
            link.send(Msg::ChosenFolder(p));
        }
    });
}

/// Where the status line command leaves what Claude Code told it.
pub fn claude_file() -> PathBuf {
    data_dir().join("claude.json")
}
fn age(p: &std::path::Path) -> Option<i64> {
    Some(p.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64)
}
/// What the search for limits came upon.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// A change to local sign-in state can mean a different account.
    pub codex_since: Option<i64>,
    /// Accounts T3 Code knows; `None` when it is not on this PC.
    pub t3: Option<usize>,
    /// Whether Claude Code gave an answer, once it was asked; `None` when it is not on this PC.
    pub claude: Option<Option<bool>>,
    /// Whether the Claude app writes its limits down here.
    pub claude_app: bool,
    /// Accounts Antigravity told us about; `None` when it is not on this PC.
    pub antigravity: Option<usize>,
    /// Accounts in each source of one's own.
    pub own: Vec<usize>,
}

/// Where T3 Code keeps the state of its providers, one file for each.
fn t3_files() -> Option<Vec<PathBuf>> {
    let dir = std::fs::read_dir(os::agents::root()?.join("caches")).ok()?;
    let mut v: Vec<_> = dir.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    v.sort();
    Some(v)
}
pub fn agents(link: &Link) {
    let link = link.clone();
    thread("agents", move || {
        let rows = os::agents::root().and_then(|r| os::agents::read(&r));
        link.send(Msg::Agents(rows.map(|r| smooth_core::agents::agents(&r))));
    });
}
static LIMITS: AtomicU64 = AtomicU64::new(0);
/// The command line program of Antigravity.
fn agy() -> Option<PathBuf> {
    let on_path = std::env::var_os("PATH").into_iter().flat_map(|p| std::env::split_paths(&p).collect::<Vec<_>>());
    let winget = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Microsoft\WinGet");
    let packages = std::fs::read_dir(winget.join("Packages")).into_iter().flatten().flatten();
    let packages = packages.filter(|e| e.file_name().to_string_lossy().starts_with("Google.AntigravityCLI")).map(|e| e.path());
    on_path.chain([winget.join("Links")]).chain(packages).map(|d| d.join("agy.exe")).find(|p| p.is_file())
}
/// Claude Code: on its own, or the one its desktop app brings along, where every version has a folder.
fn claude() -> Option<PathBuf> {
    let var = |v: &str| std::env::var_os(v).map(PathBuf::from);
    let inside = |p: PathBuf| std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path());
    let alone = std::env::var_os("PATH").into_iter().flat_map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).chain(var("USERPROFILE").map(|p| p.join(r".local\bin")));
    let app = var("LOCALAPPDATA").into_iter().flat_map(|p| inside(p.join("Claude-Data"))).chain(var("APPDATA").map(|p| p.join("Claude")));
    let versions = app.flat_map(|p| inside(p.join("claude-code"))).flat_map(|v| std::iter::once(v.clone()).chain(inside(v)));
    let brought = versions.map(|d| d.join("claude.exe")).filter_map(|f| Some((age(&f)?, f))).max().map(|f| f.1);
    alone.map(|d| d.join("claude.exe")).find(|p| p.is_file()).or(brought)
}
/// What Claude Code answers to `/usage`. It signs in by itself, so the account stays its own business,
/// and it answers without a model, which costs nothing.
fn ask_claude(exe: &std::path::Path) -> Vec<Plan> {
    /// Not to be asked again, or not for a while.
    static REST: Mutex<Option<(PathBuf, Option<Instant>)>> = Mutex::new(None);
    let mut rest = REST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if rest.as_ref().is_some_and(|(p, until)| p == exe && until.is_none_or(|t| Instant::now() < t)) {
        return vec![];
    }
    let mut c = std::process::Command::new(exe);
    // Nothing of the user's own: no hooks, no servers, no record of a conversation.
    c.args(["-p", "/usage", "--output-format", "json", "--model", "haiku", "--no-session-persistence", "--setting-sources", "", "--strict-mcp-config", "--tools", ""]);
    // Started from one of its own terminals it would take itself for a part of that session.
    for (k, _) in std::env::vars_os() {
        let name = k.to_string_lossy().to_uppercase();
        if (name.starts_with("CLAUDE") || name.starts_with("ANTHROPIC")) && name != "CLAUDE_CONFIG_DIR" {
            c.env_remove(&k);
        }
    }
    c.env("TZ", "UTC").current_dir(os::util::data_dir());
    match os::util::output_of(&mut c, Duration::from_secs(20)).map(|t| quota::claude_usage(&t.0, os::util::now())) {
        Some(quota::Answer::Plan(p)) => vec![p],
        Some(quota::Answer::Costly) => {
            *rest = Some((exe.into(), None));
            vec![]
        }
        Some(quota::Answer::Nothing) => vec![],
        // Silence may mean that it is thinking, which is not free.
        None => {
            *rest = Some((exe.into(), Some(Instant::now() + Duration::from_secs(900))));
            vec![]
        }
    }
}
/// The last answer of a program: when, whether it was one, and the plans.
type Kept = Mutex<Option<(Instant, bool, Vec<Plan>)>>;
/// Asking takes seconds and goes over the network, so not more often than `older`.
fn asked(kept: &Kept, older: Duration, ask: impl FnOnce() -> Vec<Plan>) -> Vec<Plan> {
    // While one asks, the others wait for the same answer.
    let mut kept = kept.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let old = match kept.as_ref() {
        // After a failure it is worth trying again sooner.
        Some((at, well, plans)) if at.elapsed() < if *well { older } else { older.min(Duration::from_secs(290)) } => return plans.clone(),
        k => k.map(|k| k.2.clone()).unwrap_or_default(),
    };
    let new = ask();
    // Offline or signed out: the numbers from before, which say how old they are.
    let well = !new.is_empty();
    let plans = if well { new } else { old };
    *kept = Some((Instant::now(), well, plans.clone()));
    plans
}
/// Where Claude Code keeps the logs of its sessions, a folder for each project.
fn claude_projects() -> Option<PathBuf> {
    let own = || Some(PathBuf::from(std::env::var_os("USERPROFILE")?).join(".claude"));
    Some(std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).or_else(own)?.join("projects"))
}
/// When Claude Code has run into a limit lately. The desktop app writes that down too, though never how much is left.
fn claude_hits() -> Vec<quota::Hit> {
    use std::io::{Read, Seek, SeekFrom};
    static KEPT: Mutex<Vec<(PathBuf, i64, Vec<quota::Hit>)>> = Mutex::new(vec![]);
    let Some(root) = claude_projects() else { return vec![] };
    let inside = |p: PathBuf| std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path());
    // No limit lasts longer than a week.
    let since = os::util::now() - 7 * date::DAY;
    let mut files: Vec<_> = inside(root).flat_map(inside).filter(|f| f.extension().is_some_and(|e| e == "jsonl")).filter_map(|f| Some((age(&f)?, f))).filter(|f| f.0 > since).collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    files.truncate(40);
    let mut kept = KEPT.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    kept.retain(|k| files.iter().any(|f| f.1 == k.0 && f.0 == k.1));
    for (at, f) in files {
        if kept.iter().any(|k| k.0 == f) {
            continue;
        }
        // Whoever ran into a limit stops there, so it is near the end.
        let end = || {
            let mut f = std::fs::File::open(&f).ok()?;
            let len = f.metadata().ok()?.len();
            f.seek(SeekFrom::Start(len.saturating_sub(512 << 10))).ok()?;
            let mut b = vec![];
            f.read_to_end(&mut b).ok()?;
            Some(quota::hits(&String::from_utf8_lossy(&b)))
        };
        let hits = end().unwrap_or_default();
        kept.push((f, at, hits));
    }
    kept.iter().flat_map(|k| k.2.iter().copied()).collect()
}
/// Reads the limits the tools left on this computer, and whatever else the settings name.
/// `looking`: somebody has the panel open. `None`: nobody sees them at all.
pub fn limits(link: &Link, cfg: &smooth_core::config::Ai, looking: Option<bool>) {
    let (link, cfg) = (link.clone(), cfg.clone());
    let turn = LIMITS.fetch_add(1, SeqCst) + 1;
    thread("limits", move || {
        // Somewhat less than the pace of `Tick::Limits`, or every other turn would come too early.
        let older = Duration::from_secs(match looking {
            Some(true) => 50,
            Some(false) => 290,
            None => 3590,
        });
        let (cc, agy) = (claude(), agy());
        static CLAUDE: Kept = Mutex::new(None);
        static ANTIGRAVITY: Kept = Mutex::new(None);
        // Both take seconds, so side by side.
        let (told, google) = std::thread::scope(|s| {
            let told = s.spawn(|| cc.as_deref().filter(|_| cfg.claude).map(|e| asked(&CLAUDE, older, || ask_claude(e))).unwrap_or_default());
            let google = agy
                .as_deref()
                .filter(|_| cfg.antigravity)
                .map(|e| asked(&ANTIGRAVITY, older, || os::util::output(e, &["usage", "--json"], Duration::from_secs(20)).map(|t| quota::antigravity(&t, os::util::now())).unwrap_or_default()));
            (told.join().unwrap_or_default(), google.unwrap_or_default())
        });
        let f = claude_file();
        let line = std::fs::read_to_string(&f).ok().filter(|_| cfg.claude).and_then(|t| usage::claude(&t, age(&f)?));
        let claude = cc.map(|_| cfg.claude.then_some(!told.is_empty()));
        let app = claude_app_file();
        let claude_app_here = app.is_some();
        let mut all: Vec<Plan> = vec![];
        if cfg.claude {
            let newest = told.into_iter().chain(line).chain(app.and_then(claude_app)).reduce(usage::join);
            all.extend(quota::with_hits(newest, &claude_hits(), os::util::now()));
        }
        let home = cfg.codex.then(codex_home).flatten();
        let codex_since = home.as_ref().and_then(|p| age(&p.join("auth.json")));
        if let Some(home) = &home {
            all.extend(codex(home.join("sessions"), codex_since));
        }
        let files = t3_files();
        let mut t3: Vec<Plan> = files.iter().flatten().filter_map(|f| usage::t3(&std::fs::read_to_string(f).ok()?)).collect();
        // It reads all accounts together, so one that stayed behind was removed there.
        let newest = t3.iter().map(|p| p.seen).max().unwrap_or(0);
        t3.retain(|p| p.seen > newest - 86400);
        let mut found = Found { codex_since, t3: files.map(|_| t3.len()), claude, claude_app: claude_app_here, antigravity: agy.map(|_| google.len()), own: vec![] };
        all.extend(google);
        if cfg.t3 {
            all.extend(t3);
        }
        for s in &cfg.sources {
            let own = match s.starts_with("https://") {
                true => usage::own(&fetched(s), s, os::util::now()),
                false => std::fs::read_to_string(s).map(|t| usage::own(&t, s, age(s.as_ref()).unwrap_or(0))).unwrap_or_default(),
            };
            found.own.push(own.len());
            all.extend(own);
        }
        all = usage::merge(all);
        // Claude and Codex first, accounts of one service together.
        let maker: Vec<String> = all.iter().map(|p| p.maker.clone()).collect();
        all.sort_by_key(|p| match p.id.as_str() {
            "claude" => 0,
            "codex" => 1,
            _ => 2 + maker.iter().position(|m| *m == p.maker).unwrap_or(0),
        });
        // Whoever was asked later has the newer numbers, and a slow source may have kept this one alive across an account switch.
        if LIMITS.load(SeqCst) == turn && home.as_ref().and_then(|p| age(&p.join("auth.json"))) == codex_since {
            link.send(Msg::Limits(all, found));
        }
    });
}
/// A page, asked for at most every five minutes.
fn fetched(url: &str) -> String {
    static KEPT: Mutex<Vec<(String, Instant, String)>> = Mutex::new(vec![]);
    let mut kept = KEPT.lock().unwrap();
    if let Some(k) = kept.iter().find(|k| k.0 == url && k.1.elapsed().as_secs() < 290) {
        return k.2.clone();
    }
    let text = os::web::get(url).unwrap_or_default();
    kept.retain(|k| k.0 != url);
    kept.push((url.into(), Instant::now(), text.clone()));
    text
}
type Dated = (std::time::SystemTime, PathBuf);
/// In the folder of the Claude app: there is one for each edition of it.
fn claude_app_file() -> Option<Dated> {
    const NAME: &str = "plan-usage-history.json";
    let dir = |v: &str| std::env::var_os(v).map(PathBuf::from);
    let editions = std::fs::read_dir(dir("LOCALAPPDATA")?.join("Claude-Data")).into_iter().flatten().flatten().map(|e| e.path());
    let files = editions.chain(dir("APPDATA").map(|d| d.join("Claude"))).map(|d| d.join(NAME));
    files.filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f))).max_by_key(|f| f.0)
}
fn claude_app(f: Dated) -> Option<Plan> {
    // It is written a few times an hour and looked at more often.
    static KEPT: Mutex<Option<(Dated, String)>> = Mutex::new(None);
    let mut kept = KEPT.lock().unwrap();
    if kept.as_ref().is_none_or(|k| k.0 != f) {
        let text = std::fs::read_to_string(&f.1).ok()?;
        *kept = Some((f, text));
    }
    usage::claude_app(&kept.as_ref()?.1, os::util::now())
}
fn codex_home() -> Option<PathBuf> {
    std::env::var_os("CODEX_HOME").filter(|p| !p.is_empty()).map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("USERPROFILE")?).join(".codex")))
}
fn codex(root: PathBuf, since: Option<i64>) -> Option<Plan> {
    use std::io::{Read, Seek, SeekFrom};
    // Year, month, day: the newest folders are the last ones by name.
    let newest = |p: &PathBuf| {
        let mut v: Vec<PathBuf> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).collect();
        v.sort();
        v.reverse();
        v
    };
    let days = newest(&root).into_iter().take(2).flat_map(|y| newest(&y).into_iter().take(2)).flat_map(|m| newest(&m).into_iter().take(4));
    let mut files: Vec<_> = days.take(6).flat_map(|d| newest(&d)).filter_map(|f| Some((age(&f)?, f))).collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    files.truncate(5);
    usage::newest_codex(&files, since, |f| {
        // The limits are repeated all the time, so the end of the file is enough.
        let mut f = std::fs::File::open(f).ok()?;
        let len = f.metadata().ok()?.len();
        f.seek(SeekFrom::Start(len.saturating_sub(512 << 10))).ok()?;
        let mut b = vec![];
        f.read_to_end(&mut b).ok()?;
        Some(b)
    })
}

/// `screens`: the ones that need a blurred picture, as id, x, y, width, height.
pub fn wallpaper(link: &Link, main: (i32, i32), screens: Vec<(isize, i32, i32, i32, i32)>) {
    let link = link.clone();
    thread("wallpaper", move || {
        let small = os::wallpaper::pixels(&os::wallpaper::current(main.0, main.1), 320, 180);
        let accent = smooth_core::color::accent(&small.rgba());
        let blurred = screens
            .into_iter()
            .map(|(id, x, y, w, h)| {
                let mut p = os::wallpaper::pixels(&os::wallpaper::current(x + w / 2, y + h / 2), (w / 8).max(1) as u32, (h / 8).max(1) as u32);
                p.blur(9);
                (id, p)
            })
            .collect();
        link.send(Msg::Wallpaper(small, accent, blurred));
    });
}

/// Let the user choose a picture for an app.
pub fn choose_icon(link: &Link, id: String) {
    let link = link.clone();
    thread("icon", move || {
        if let Some(p) = crate::pick::file() {
            link.send(Msg::ChosenIcon(id, p));
        }
    });
}

#[cfg(test)]
mod asking {
    use super::os;
    /// Needs Claude Code, signed in, and the network: `cargo test -- --ignored asks_claude`.
    #[test]
    #[ignore]
    fn asks_claude_for_real() {
        let exe = super::claude().expect("no Claude Code here");
        let plans = super::ask_claude(&exe);
        println!("{} {plans:?}", exe.display());
        assert!(plans[0].windows.len() >= 2 && plans[0].windows.iter().all(|w| w.resets_at > os::util::now()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn git_tells_how_a_project_stands() {
        let Some(exe) = program("git.exe", &[("ProgramFiles", r"Git\cmd")]) else { return };
        let root = std::env::temp_dir().join(format!("smooth-projects-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("lịch âm");
        std::fs::create_dir_all(&dir).unwrap();
        let run = |args: &[&str]| assert!(std::process::Command::new(&exe).arg("-C").arg(&dir).args(args).output().unwrap().status.success(), "{args:?}");
        run(&["init", "-q"]);
        run(&["checkout", "-q", "-b", "nhánh"]);
        std::fs::write(dir.join("a.txt"), "a").unwrap();
        run(&["add", "."]);
        run(&["-c", "user.name=a", "-c", "user.email=a@example.com", "commit", "-q", "-m", "a"]);
        let look = || match projects_in(std::slice::from_ref(&root), &[]) {
            Projects::Here(v) if v.len() == 1 && v[0].name == "lịch âm" => v[0].state.clone(),
            other => panic!("{other:?}"),
        };
        assert_eq!(look(), Some(git::State { branch: "nhánh".into(), ..Default::default() }));
        std::fs::write(dir.join("a.txt"), "changed").unwrap();
        std::fs::write(dir.join("b.txt"), "b").unwrap();
        assert_eq!(look().unwrap().changed, 2);
        // It would run a program of the project now, so it is left alone.
        run(&["config", "filter.x.clean", "git --version"]);
        assert_eq!(look(), None);
        let _ = std::fs::remove_dir_all(&root);
    }
}
