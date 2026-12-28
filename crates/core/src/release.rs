//! New versions: what GitHub says about the newest one, and what is remembered from one run to the next.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;

/// Where releases come from: the repository under its new name, and under the one it had. The first that answers counts.
pub const REPOS: [&str; 2] = ["dzxje/barely", "dzxje/smooth"];
/// The version of this copy: the one of the original it is made from, and which one of ours.
pub const OWN: &str = env!("CARGO_PKG_VERSION");
/// The file of a release that is the program. Copies up to 0.6.0-vi.6 look for `smooth.exe`, so a release has the same program under that name too.
const FILE: &str = "barely.exe";
/// Nothing this program has a reason to be bigger than.
pub const LARGEST: u64 = 64 << 20;

/// A version: the original's three numbers, and which one of ours (0 for one of the original).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u32, pub u32, pub u32, pub u32);
impl Version {
    /// `0.5.0`, or `0.5.0-vi.2` for one of ours, with or without a leading `v`. Anything else is none.
    pub fn parse(s: &str) -> Option<Version> {
        let num = |p: &str| p.parse::<u32>().ok().filter(|_| p.bytes().all(|b| b.is_ascii_digit()));
        let s = s.trim();
        let s = s.strip_prefix('v').unwrap_or(s);
        let (base, ours) = match s.split_once('-') {
            None => (s, 0),
            Some((base, tail)) => (base, num(tail.strip_prefix("vi.")?).filter(|&n| n > 0)?),
        };
        let mut n = base.split('.').map(num);
        let v = Version(n.next()??, n.next()??, n.next()??, ours);
        n.next().is_none().then_some(v)
    }
    /// The one that is running.
    pub fn own() -> Version {
        Version::parse(OWN).unwrap_or_default()
    }
}
impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self.3 {
            0 => write!(f, "{}.{}.{}", self.0, self.1, self.2),
            n => write!(f, "{}.{}.{}-vi.{n}", self.0, self.1, self.2),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Note {
    Head(String),
    Item(String),
    Text(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: Version,
    pub notes: Vec<Note>,
    /// Where the program can be fetched, and the same for somebody who has signed in.
    pub url: String,
    pub api: String,
    pub size: u64,
    /// SHA-256 in small hexadecimal letters.
    pub sum: String,
    pub page: String,
}

/// The answer of `/repos/…/releases/latest`. A release that lacks anything needed to check the file is none.
pub fn read(json: &str) -> Option<Release> {
    let v: Value = serde_json::from_str(json).ok()?;
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    if ["draft", "prerelease"].iter().any(|k| v.get(k).and_then(Value::as_bool).unwrap_or(false)) {
        return None;
    }
    let file = v.get("assets")?.as_array()?.iter().find(|a| text(a, "name") == FILE)?;
    let digest = text(file, "digest").to_lowercase();
    let r = Release {
        version: Version::parse(&text(&v, "tag_name"))?,
        notes: notes(&text(&v, "body")),
        url: text(file, "browser_download_url"),
        api: text(file, "url"),
        size: file.get("size")?.as_u64()?,
        sum: digest.strip_prefix("sha256:")?.into(),
        page: text(&v, "html_url"),
    };
    let from = |repo: &&str| {
        r.url.starts_with(&format!("https://github.com/{repo}/releases/download/"))
            && r.api.starts_with(&format!("https://api.github.com/repos/{repo}/releases/assets/"))
            && r.page.starts_with(&format!("https://github.com/{repo}/releases/"))
    };
    let ours = REPOS.iter().any(from);
    let whole = r.sum.len() == 64 && r.sum.bytes().all(|b| b.is_ascii_hexdigit()) && (1..=LARGEST).contains(&r.size);
    (ours && whole).then_some(r)
}

/// The Markdown of a release as plain lines.
fn notes(md: &str) -> Vec<Note> {
    let mut v: Vec<Note> = vec![];
    // Whether the next line still belongs to the last one.
    let mut on = false;
    for l in md.lines().map(str::trim) {
        if l.is_empty() || l.starts_with("<!--") {
            on = false;
        } else if l.starts_with('#') {
            v.push(Note::Head(plain(l.trim_start_matches('#'))));
            on = false;
        } else if let Some(t) = l.strip_prefix("- ").or(l.strip_prefix("* ")) {
            v.push(Note::Item(plain(t)));
            on = true;
        } else if let (true, Some(Note::Item(t) | Note::Text(t))) = (on, v.last_mut()) {
            *t = format!("{t} {}", plain(l));
        } else {
            v.push(Note::Text(plain(l)));
            on = true;
        }
    }
    v.retain(|n| !matches!(n, Note::Head(t) | Note::Item(t) | Note::Text(t) if t.is_empty()));
    v.truncate(60);
    v
}
/// Without the signs that make words bold, and with links reduced to their words.
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(a) = rest.find('[') {
        let Some((b, c)) = rest[a..].find("](").and_then(|b| Some((a + b, a + b + rest[a + b..].find(')')?))) else { break };
        out += &rest[..a];
        out += &rest[a + 1..b];
        rest = &rest[c + 1..];
    }
    out += rest;
    out.replace("**", "").replace('`', "").trim().chars().take(400).collect()
}

/// Kept in `update.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    /// The version that ran last.
    pub ran: String,
    /// The newest one the user was told about.
    pub told: String,
    /// One that did not start and was taken back.
    pub failed: String,
    /// The newest version that did not start here; it is not installed without being asked for again.
    pub skip: String,
}
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    Updated,
    Failed(String),
}
impl Memory {
    /// Called once at every start: is there something to say about the version now running?
    pub fn begin(&mut self, own: Version) -> Option<News> {
        let was = Version::parse(&std::mem::replace(&mut self.ran, own.to_string()));
        match std::mem::take(&mut self.failed) {
            f if !f.is_empty() => {
                if let Some(v) = Version::parse(&f) {
                    if self.may_install(v) {
                        self.skip = v.to_string();
                    }
                }
                Some(News::Failed(f))
            }
            _ => was.filter(|w| *w < own).map(|_| News::Updated),
        }
    }
    /// Whether this version is still news. It is only once.
    pub fn tell(&mut self, v: Version) -> bool {
        let new = Version::parse(&self.told).is_none_or(|t| t < v);
        if new {
            self.told = v.to_string();
        }
        new
    }
    /// Whether this version may be installed on its own: false when it is not newer than `skip`.
    pub fn may_install(&self, v: Version) -> bool {
        Version::parse(&self.skip).is_none_or(|s| s < v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(change: impl Fn(&mut Value)) -> Option<Release> {
        let mut v = serde_json::json!({
            "tag_name": "v0.3.0", "draft": false, "prerelease": false, "html_url": "https://github.com/dzxje/barely/releases/tag/v0.3.0",
            "body": "## New\r\n\r\n- **Updates** from the [program](https://x.y/z) itself,\r\n  with `notes`\r\n* Second\r\n\r\nThanks!\r\n",
            "assets": [{
                "name": "barely.exe", "size": 3000000, "digest": "sha256:BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD",
                "url": "https://api.github.com/repos/dzxje/barely/releases/assets/1",
                "browser_download_url": "https://github.com/dzxje/barely/releases/download/v0.3.0/barely.exe",
            }],
        });
        change(&mut v);
        read(&v.to_string())
    }

    #[test]
    fn versions() {
        let v = |s| Version::parse(s);
        assert_eq!(v("0.5.0"), Some(Version(0, 5, 0, 0)));
        assert_eq!(v("v0.5.0"), Some(Version(0, 5, 0, 0)));
        assert_eq!(v("0.5.0-vi.2"), Some(Version(0, 5, 0, 2)));
        assert_eq!(v("v0.5.0-vi.2"), Some(Version(0, 5, 0, 2)));
        assert_eq!(v("v0.2.10"), Some(Version(0, 2, 10, 0)));
        assert!(v("0.2.10") > v("0.2.9") && v("1.0.0") > v("0.99.99"));
        // Ordering and round trips of Display and parse.
        let ordered = ["0.5.0", "0.5.0-vi.1", "0.5.0-vi.2", "0.5.0-vi.10", "0.5.1", "0.6.0-vi.1"];
        let parsed: Vec<Version> = ordered.iter().map(|s| v(s).unwrap()).collect();
        assert!(parsed.windows(2).all(|w| w[0] < w[1]));
        for (&s, &ver) in ordered.iter().zip(&parsed) {
            assert_eq!(ver.to_string(), s);
            assert_eq!(v(s), Some(ver));
        }
        for bad in ["", "v", "1.2", "1.2.3.4", "1.+2.3", "1.2.99999999999", "0.3.0-beta", "0.5.0-vi", "0.5.0-vi.0", "0.5.0-vi.+1", "0.5.0-vi.1.2", "0.5.0-VI.1", "0.5.0-vi.99999999999"] {
            assert_eq!(v(bad), None, "{bad}");
        }
        // OWN must parse and be non-zero.
        assert_eq!(v(OWN), Some(Version::own()));
        assert!(Version::own() > Version::default());
    }
    #[test]
    fn a_release() {
        let r = answer(|_| {}).unwrap();
        assert_eq!((r.version, r.size), (Version(0, 3, 0, 0), 3_000_000));
        assert!(r.sum.starts_with("ba7816bf"));
        assert_eq!(r.notes, [Note::Head("New".into()), Note::Item("Updates from the program itself, with notes".into()), Note::Item("Second".into()), Note::Text("Thanks!".into())]);
        let ours = answer(|v| v["tag_name"] = "v0.5.0-vi.2".into()).unwrap();
        assert_eq!(ours.version, Version(0, 5, 0, 2));
    }
    /// Whatever cannot be checked, or comes from somewhere else, is not offered.
    #[test]
    fn not_a_release() {
        assert_eq!(answer(|v| v["prerelease"] = true.into()), None);
        assert_eq!(answer(|v| v["assets"][0]["name"] = "barely-arm64.exe".into()), None);
        assert_eq!(answer(|v| v["assets"][0]["digest"] = Value::Null), None);
        assert_eq!(answer(|v| v["assets"][0]["digest"] = "sha256:12".into()), None);
        assert_eq!(answer(|v| v["assets"][0]["size"] = (1u64 << 40).into()), None);
        assert_eq!(answer(|v| v["assets"][0]["browser_download_url"] = "https://github.com/dzxje/barely-shell/releases/download/v0.3.0/barely.exe".into()), None);
        assert_eq!(answer(|v| v["assets"][0]["browser_download_url"] = "https://github.com/fursonek/smooth/releases/download/v0.3.0/barely.exe".into()), None);
        assert_eq!(answer(|v| v["assets"][0]["browser_download_url"] = "http://github.com/dzxje/barely/releases/download/v0.3.0/barely.exe".into()), None);
        // Half from one name and half from the other is nothing GitHub would say.
        assert_eq!(answer(|v| v["html_url"] = "https://github.com/dzxje/smooth/releases/tag/v0.3.0".into()), None);
        assert_eq!(read(r#"{"message": "Not Found"}"#), None);
    }
    /// The same release is one of ours before and after the repository gets its new name.
    #[test]
    fn under_the_earlier_name() {
        let r = answer(|v| {
            v["html_url"] = "https://github.com/dzxje/smooth/releases/tag/v0.3.0".into();
            v["assets"][0]["url"] = "https://api.github.com/repos/dzxje/smooth/releases/assets/1".into();
            v["assets"][0]["browser_download_url"] = "https://github.com/dzxje/smooth/releases/download/v0.3.0/barely.exe".into();
        });
        assert_eq!(r.unwrap().version, Version(0, 3, 0, 0));
    }
    #[test]
    fn told_once() {
        let mut m = Memory::default();
        assert!(m.tell(Version(0, 3, 0, 0)) && !m.tell(Version(0, 3, 0, 0)) && !m.tell(Version(0, 2, 9, 0)) && m.tell(Version(0, 3, 1, 0)));
    }
    #[test]
    fn after_an_update() {
        let mut m = Memory::default();
        // The very first start is no update.
        assert_eq!(m.begin(Version(0, 2, 0, 0)), None);
        assert_eq!(m.begin(Version(0, 3, 0, 0)), Some(News::Updated));
        assert_eq!(m.begin(Version(0, 3, 0, 0)), None);
        // Back to an old one by hand.
        assert_eq!(m.begin(Version(0, 2, 0, 0)), None);
        m.failed = "0.3.1".into();
        assert_eq!(m.begin(Version(0, 2, 0, 0)), Some(News::Failed("0.3.1".into())));
        assert_eq!(m.skip, "0.3.1");
        assert_eq!(m.begin(Version(0, 2, 0, 0)), None);
    }
    /// A failed version is skipped until a newer one appears; an empty or unreadable skip never blocks.
    #[test]
    fn skip_failed() {
        let mut m = Memory::default();
        assert!(m.may_install(Version(0, 5, 0, 0)));
        m.skip = "not-a-version".into();
        assert!(m.may_install(Version(0, 5, 0, 0)));
        m.skip.clear();
        m.failed = "0.5.0-vi.2".into();
        assert_eq!(m.begin(Version(0, 5, 0, 1)), Some(News::Failed("0.5.0-vi.2".into())));
        assert_eq!(m.skip, "0.5.0-vi.2");
        assert!(!m.may_install(Version(0, 5, 0, 1)));
        assert!(!m.may_install(Version(0, 5, 0, 2)));
        assert!(m.may_install(Version(0, 5, 0, 3)));
        assert!(m.may_install(Version(0, 5, 1, 0)));
        // An older failure does not replace a newer skip; a newer one does.
        m.failed = "0.5.0-vi.1".into();
        assert_eq!(m.begin(Version(0, 5, 0, 0)), Some(News::Failed("0.5.0-vi.1".into())));
        assert_eq!(m.skip, "0.5.0-vi.2");
        m.failed = "0.5.0-vi.3".into();
        assert_eq!(m.begin(Version(0, 5, 0, 0)), Some(News::Failed("0.5.0-vi.3".into())));
        assert_eq!(m.skip, "0.5.0-vi.3");
        assert!(!m.may_install(Version(0, 5, 0, 3)));
    }
}
