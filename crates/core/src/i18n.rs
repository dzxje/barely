//! English is the source language; the key is the English text itself.
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

/// What the interface speaks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tongue {
    #[default]
    English,
    Polish,
    Vietnamese,
}
use Tongue::*;

static TONGUE: AtomicU8 = AtomicU8::new(0);

pub fn speak(t: Tongue) {
    TONGUE.store(t as u8, Ordering::Relaxed);
}
pub fn tongue() -> Tongue {
    [English, Polish, Vietnamese][TONGUE.load(Ordering::Relaxed) as usize % 3]
}
/// The two letters others know the language by.
pub fn code() -> &'static str {
    match tongue() {
        English => "en",
        Polish => "pl",
        Vietnamese => "vi",
    }
}
/// `1.5` as it is written here: `1,5` in Polish and in Vietnamese.
pub fn decimal(s: String) -> String {
    if tongue() == English {
        s
    } else {
        s.replace('.', ",")
    }
}

type Table = HashMap<&'static str, &'static str>;
fn table(t: Tongue) -> Option<&'static Table> {
    static PL: OnceLock<Table> = OnceLock::new();
    static VI: OnceLock<Table> = OnceLock::new();
    let read = |s: &'static str| s.lines().filter_map(|l| l.split_once(" = ")).collect();
    match t {
        English => None,
        Polish => Some(PL.get_or_init(|| read(include_str!("pl.txt")))),
        Vietnamese => Some(VI.get_or_init(|| read(include_str!("vi.txt")))),
    }
}

pub fn tr(en: &'static str) -> &'static str {
    table(tongue()).and_then(|t| t.get(en).copied()).unwrap_or(en)
}
/// In every language there is.
pub fn known(en: &str) -> bool {
    [Polish, Vietnamese].into_iter().filter_map(table).all(|t| t.contains_key(en))
}

/// `n` of something, with Polish plural forms and the one form Vietnamese has:
/// `plural(5, "app", "apps", ["aplikacja", "aplikacje", "aplikacji"], "ứng dụng")`.
pub fn plural(n: u64, one: &str, many: &str, pl: [&str; 3], vi: &str) -> String {
    let word = match tongue() {
        Polish => match (n, n % 10, n % 100) {
            (1, ..) => pl[0],
            (_, 2..=4, t) if !(12..=14).contains(&t) => pl[1],
            _ => pl[2],
        },
        Vietnamese => vi,
        English if n == 1 => one,
        English => many,
    };
    format!("{n} {word}")
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const MONTHS_PL: [&str; 12] = ["stycznia", "lutego", "marca", "kwietnia", "maja", "czerwca", "lipca", "sierpnia", "września", "października", "listopada", "grudnia"];
const MONTHS_PL_NOM: [&str; 12] = ["Styczeń", "Luty", "Marzec", "Kwiecień", "Maj", "Czerwiec", "Lipiec", "Sierpień", "Wrzesień", "Październik", "Listopad", "Grudzień"];
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const DAYS_PL: [&str; 7] = ["poniedziałek", "wtorek", "środa", "czwartek", "piątek", "sobota", "niedziela"];
const SHORT_PL: [&str; 7] = ["pon.", "wt.", "śr.", "czw.", "pt.", "sob.", "niedz."];
const DAYS_VI: [&str; 7] = ["Thứ Hai", "Thứ Ba", "Thứ Tư", "Thứ Năm", "Thứ Sáu", "Thứ Bảy", "Chủ Nhật"];
const SHORT_VI: [&str; 7] = ["T2", "T3", "T4", "T5", "T6", "T7", "CN"];

pub fn weekday(w: usize) -> &'static str {
    match tongue() {
        English => DAYS[w % 7],
        Polish => DAYS_PL[w % 7],
        Vietnamese => DAYS_VI[w % 7],
    }
}
pub fn weekday_short(w: usize) -> &'static str {
    match tongue() {
        English => &DAYS[w % 7][..3],
        Polish => SHORT_PL[w % 7],
        Vietnamese => SHORT_VI[w % 7],
    }
}
/// `December 2026` / `Grudzień 2026` / `Tháng 12 năm 2026`, above a calendar.
pub fn month_of(d: crate::date::Date) -> String {
    let i = (d.m.max(1) as usize - 1) % 12;
    match tongue() {
        English => format!("{} {}", MONTHS[i], d.y),
        Polish => format!("{} {}", MONTHS_PL_NOM[i], d.y),
        Vietnamese => format!("Tháng {} năm {}", i + 1, d.y),
    }
}
/// `Thu 24` / `czw. 24` / `T5 24/12`: with the month, or the number of the day would be taken for that of the weekday.
pub fn short_date(d: crate::date::Date) -> String {
    let w = weekday_short(d.weekday());
    match tongue() {
        Vietnamese => format!("{w} {}/{}", d.d, d.m),
        _ => format!("{w} {}", d.d),
    }
}
/// Polish names of days are written small, but not at the beginning of a line.
pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
/// `Thursday, December 24` / `czwartek, 24 grudnia` / `Thứ Năm, 24 tháng 12`.
pub fn long_date(d: crate::date::Date) -> String {
    let i = (d.m.max(1) as usize - 1) % 12;
    let w = weekday(d.weekday());
    match tongue() {
        English => format!("{w}, {} {}", MONTHS[i], d.d),
        Polish => format!("{w}, {} {}", d.d, MONTHS_PL[i]),
        Vietnamese => format!("{w}, {} tháng {}", d.d, i + 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plurals_and_dates() {
        let p = ["plik", "pliki", "plików"];
        let f = |n| plural(n, "file", "files", p, "tệp");
        let day = crate::date::Date::new(2026, 12, 24);
        assert_eq!((f(1), f(2)), ("1 file".into(), "2 files".into()));
        assert_eq!((month_of(day), short_date(day), decimal("1.5".into())), ("December 2026".into(), "Thu 24".into(), "1.5".into()));
        speak(Polish);
        assert_eq!((0..7).map(|d| capital(weekday(d))).collect::<String>(), "PoniedziałekWtorekŚrodaCzwartekPiątekSobotaNiedziela");
        assert_eq!([f(1), f(3), f(5), f(12), f(22)], ["1 plik", "3 pliki", "5 plików", "12 plików", "22 pliki"].map(String::from));
        assert_eq!(long_date(day), "czwartek, 24 grudnia");
        assert_eq!((month_of(day), short_date(day), decimal("1.5".into())), ("Grudzień 2026".into(), "czw. 24".into(), "1,5".into()));
        speak(Vietnamese);
        assert_eq!((f(1), f(2)), ("1 tệp".into(), "2 tệp".into()));
        assert_eq!(long_date(day), "Thứ Năm, 24 tháng 12");
        assert_eq!((month_of(day), short_date(day), decimal("1.5".into())), ("Tháng 12 năm 2026".into(), "T5 24/12".into(), "1,5".into()));
        assert_eq!((tr("Settings"), code()), ("Cài đặt", "vi"));
        speak(English);
        assert_eq!((long_date(day).as_str(), tr("Settings")), ("Thursday, December 24", "Settings"));
    }
    /// A line that is missing or misspelt would show up in English in the middle of everything else.
    #[test]
    fn every_language_says_the_same_things() {
        let lines = |s: &'static str| s.lines().map(|l| l.split_once(" = ").unwrap_or_else(|| panic!("no translation: {l}"))).collect::<Vec<_>>();
        let (pl, vi) = (lines(include_str!("pl.txt")), lines(include_str!("vi.txt")));
        assert_eq!(pl.iter().map(|l| l.0).collect::<Vec<_>>(), vi.iter().map(|l| l.0).collect::<Vec<_>>());
        for (en, there) in pl.into_iter().chain(vi) {
            assert_eq!(en.matches("{}").count(), there.matches("{}").count(), "{en}");
            assert_eq!(there.trim(), there, "{en}");
            assert!(!there.is_empty(), "{en}");
        }
    }
}
