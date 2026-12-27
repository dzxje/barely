//! "Dentist tomorrow 3pm" / "Dentysta jutro 15:30" / "Nha sĩ 3h chiều mai" → a title, a day and maybe a time.
use crate::date::Date;
use crate::i18n::Tongue;

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub title: String,
    pub day: Date,
    /// Minutes after midnight. `None` means a thing to do, not an appointment.
    pub minutes: Option<i64>,
}

const DAYS: [&[&str]; 7] = [
    &["monday", "mon", "poniedziałek", "poniedzialek", "pon"],
    &["tuesday", "tue", "wtorek", "wt"],
    &["wednesday", "wed", "środa", "środę", "sroda", "srode", "śr"],
    &["thursday", "thu", "czwartek", "czw"],
    &["friday", "fri", "piątek", "piatek", "pt"],
    &["saturday", "sat", "sobota", "sobotę", "sobote", "sob"],
    &["sunday", "sun", "niedziela", "niedzielę", "niedziele", "nd"],
];

fn time(tok: &str) -> Option<i64> {
    let t = tok.to_lowercase();
    let (body, pm) = if let Some(b) = t.strip_suffix("pm") {
        (b.to_string(), Some(true))
    } else if let Some(b) = t.strip_suffix("am") {
        (b.to_string(), Some(false))
    } else {
        (t, None)
    };
    let (h, m) = match body.split_once([':', '.']) {
        Some((h, m)) if m.len() == 2 => (h.parse::<i64>().ok()?, m.parse::<i64>().ok()?),
        Some(_) => return None,
        None if pm.is_some() => (body.parse().ok()?, 0),
        None => return None,
    };
    let h = match pm {
        Some(p) if (1..=12).contains(&h) => h % 12 + if p { 12 } else { 0 },
        Some(_) => return None,
        None => h,
    };
    ((0..24).contains(&h) && (0..60).contains(&m)).then_some(h * 60 + m)
}

/// The hour somebody means who says it with this part of the day.
fn at_part(h: i64, part: &str) -> i64 {
    match part {
        _ if h > 12 => h,
        "tối" | "đêm" if h == 12 => 0,
        "chiều" | "tối" => h % 12 + 12,
        "trưa" if h < 6 => h + 12,
        "đêm" if h > 6 => h + 12,
        _ => h,
    }
}
const PARTS: [&str; 5] = ["sáng", "trưa", "chiều", "tối", "đêm"];

fn plain(t: &str) -> String {
    t.trim_matches([',', ';']).to_lowercase()
}
/// Letters that only Vietnamese uses (đ, ă, ơ, ư, or U+1EA0..=U+1EF9).
fn is_vietnamese(text: &str) -> bool {
    text.chars().any(|c| matches!(c, 'đ' | 'Đ' | 'ă' | 'Ă' | 'ơ' | 'Ơ' | 'ư' | 'Ư' | '\u{1EA0}'..='\u{1EF9}'))
}
fn parse_u8(s: &str) -> Option<u8> {
    (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse().ok()).flatten()
}
fn parse_year(s: &str) -> Option<i32> {
    (s.len() == 4 && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse().ok()).flatten()
}
fn valid_date(y: i32, m: u8, d: u8) -> Option<Date> {
    let date = Date::new(y, m, d);
    ((1..=12).contains(&m) && d >= 1 && d <= date.month_len()).then_some(date)
}
/// Next occurrence of `d/m` from `today` on (today counts).
fn next_dm(today: Date, d: u8, m: u8) -> Option<Date> {
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    (0..=8).find_map(|dy| valid_date(today.y + dy, m, d).filter(|&dt| dt >= today))
}
/// Next occurrence of day `d` this month or a later month that has it.
fn next_day(today: Date, d: u8) -> Option<Date> {
    if !(1..=31).contains(&d) {
        return None;
    }
    (0..=12).find_map(|dm| {
        let t = today.y * 12 + today.m as i32 - 1 + dm;
        valid_date(t.div_euclid(12), (t.rem_euclid(12) + 1) as u8, d).filter(|&dt| dt >= today)
    })
}
/// `28/12`, `28/12/2026`, `28-12-2026` in day/month order.
fn num_date(tok: &str, today: Date, allow_dm: bool) -> Option<Date> {
    if let Some((d, rest)) = tok.split_once('/') {
        let d = parse_u8(d)?;
        return match rest.split_once('/') {
            Some((m, y)) => valid_date(parse_year(y)?, parse_u8(m)?, d),
            None if allow_dm => next_dm(today, d, parse_u8(rest)?),
            None => None,
        };
    }
    let mut parts = tok.split('-');
    let (d, m, y) = (parse_u8(parts.next()?)?, parse_u8(parts.next()?)?, parse_year(parts.next()?)?);
    parts.next().is_none().then(|| valid_date(y, m, d)).flatten()
}
fn is_day_word(w: &str) -> bool {
    matches!(w, "mai" | "hôm" | "ngày" | "thứ" | "chủ" | "cn" | "mùng" | "mồng" | "tuần")
        || (w.len() == 2 && w.starts_with('t') && matches!(w.as_bytes()[1], b'2'..=b'7'))
        || num_date(w, Date::new(2024, 1, 1), true).is_some()
}
/// `15h30`, `15 giờ 30`, `9h kém 15`, `3h chiều`, `7 giờ rưỡi tối` at the start of these words: hour and minute,
/// whether the part of the day was said, and how many words that took. Only for Vietnamese, since "1h" is a length elsewhere.
fn gio(toks: &[&str]) -> Option<(i64, i64, bool, usize)> {
    let word = |i: usize| toks.get(i).map_or(String::new(), |t| plain(t));
    let first = word(0).replace("giờ", "h");
    let (h, rest, mut used) = match first.split_once(['h', ':']) {
        // "3:30 pm" is not ours.
        Some((_, m)) if first.contains(':') && (m.len() != 2 || ["am", "pm"].contains(&word(1).as_str())) => return None,
        Some((h, m)) => (h.to_string(), m.to_string(), 1),
        None if ["giờ", "h"].contains(&word(1).as_str()) => (first, String::new(), 2),
        None => return None,
    };
    let mut h = h.parse::<i64>().ok()?;
    let mut m = match rest.len() {
        0 => 0,
        2 => rest.parse::<i64>().ok()?,
        _ => return None,
    };
    let mut kem = 0i64;
    if rest.is_empty() {
        let w = word(used);
        if w == "rưỡi" {
            (m, used) = (30, used + 1);
        } else if w == "kém" {
            if let Some(k) = parse_u8(&word(used + 1)).filter(|&n| (1..60).contains(&n)) {
                kem = k as i64;
                used += 2 + usize::from(matches!(word(used + 2).as_str(), "phút" | "p"));
            }
        } else if let Some(n) = parse_u8(&w).filter(|&n| n < 60) {
            let next = word(used + 1);
            if matches!(next.as_str(), "phút" | "p") {
                (m, used) = (n as i64, used + 2);
            } else if next.is_empty() || PARTS.contains(&next.as_str()) || is_day_word(&next) {
                (m, used) = (n as i64, used + 1);
            }
        }
    }
    if !(0..24).contains(&h) || !(0..60).contains(&m) {
        return None;
    }
    let part = word(used);
    let said = h <= 12 && PARTS.contains(&part.as_str());
    if said {
        (h, used) = (at_part(h, &part), used + 1);
    }
    if kem > 0 {
        (h, m) = ((h + 23) % 24, 60 - kem);
    }
    Some((h, m, said, used))
}
/// `mai`, `thứ 6`, `chủ nhật tuần sau`, `28/12`, `ngày 5 tháng 1` at the start of these words: days from today, and how many words that took.
fn ngay(toks: &[&str], today: Date, allow_dm: bool) -> Option<(i64, usize)> {
    // With a capital it is somebody's name.
    if toks.first()?.trim_matches([',', ';']) == "mai" {
        return Some((1, 1));
    }
    let word = |i: usize| toks.get(i).map_or(String::new(), |t| plain(t));
    let (a, b) = (word(0), word(1));
    if let Some(d) = num_date(&a, today, allow_dm) {
        return Some((d.days() - today.days(), 1));
    }
    if matches!(a.as_str(), "ngày" | "mùng" | "mồng") {
        if a == "ngày" {
            if let Some(d) = num_date(&b, today, true) {
                return Some((d.days() - today.days(), 2));
            }
        }
        if let Some(day) = parse_u8(&b) {
            let (date, used) = if word(2) == "tháng" {
                if let Some(m) = parse_u8(&word(3)) {
                    if word(4) == "năm" {
                        if let Some(y) = parse_year(&word(5)) {
                            (valid_date(y, m, day)?, 6)
                        } else {
                            (next_dm(today, day, m)?, 4)
                        }
                    } else {
                        (next_dm(today, day, m)?, 4)
                    }
                } else {
                    (next_day(today, day)?, 2)
                }
            } else {
                (next_day(today, day)?, 2)
            };
            return Some((date.days() - today.days(), used));
        }
    }
    let number = |s: &str| ["hai", "ba", "tư", "năm", "sáu", "bảy"].iter().position(|n| *n == s).map(|n| n as i64).or(s.parse::<i64>().ok().filter(|n| (2..=7).contains(n)).map(|n| n - 2));
    let (weekday, used) = match (a.as_str(), b.as_str()) {
        ("hôm", "nay") => return Some((0, 2)),
        ("ngày", "mai") => return Some((1, 2)),
        ("ngày", "kia" | "mốt") => return Some((2, 2)),
        ("tuần", "sau" | "tới") => return Some((7, 2)),
        ("chủ", "nhật") => (6, 2),
        ("cn", _) => (6, 1),
        ("thứ", n) => (number(n)?, 2),
        (t, _) => (number(t.strip_prefix('t').filter(|n| n.len() == 1)?)?, 1),
    };
    let now = today.weekday() as i64;
    if word(used) == "tuần" && ["sau", "tới"].contains(&word(used + 1).as_str()) {
        return Some((7 - now + weekday, used + 2));
    }
    Some((if weekday > now { weekday - now } else { weekday - now + 7 }, used))
}

/// The same for Vietnamese, where the part of the day may stand anywhere: "chiều mai 3h", "8h tối nay".
#[derive(Default)]
struct Spoken {
    /// Hour, minute, and whether its own part of the day came with it.
    time: Option<(i64, i64, bool)>,
    /// A part of the day on its own.
    part: Option<String>,
    /// Where in the title it goes if there is no hour it belongs to, and how it was written.
    left: Option<(usize, String)>,
    /// Days from today.
    day: Option<i64>,
}
impl Spoken {
    /// Take what belongs to the time from the start of `toks`. Returns how many words that were.
    fn take<'t>(&mut self, toks: &[&'t str], today: Date, has_time: bool, allow_dm: bool, allow_rest_dm: bool, words: &mut Vec<&'t str>) -> usize {
        let low = |i: usize| toks.get(i).map_or(String::new(), |t| plain(t));
        let before = words.last().map_or(String::new(), |w| plain(w));
        if let Some((h, m, said, n)) = gio(toks).filter(|_| !has_time && self.time.is_none()) {
            self.time = Some((h, m, said));
            drop_joiner(words, true);
            return n + self.nay(said && low(n) == "nay");
        }
        // "lần thứ hai" counts something.
        let counts = low(0) == "thứ" && ["lần", "hạng", "người", "tập", "số"].contains(&before.as_str());
        if let Some((d, n)) = ngay(toks, today, allow_dm).filter(|_| self.day.is_none() && !counts) {
            self.day = Some(d);
            drop_joiner(words, true);
            return n;
        }
        let rest = &toks[1..];
        let when = low(1) == "nay" || gio(rest).is_some() && !has_time && self.time.is_none() || ngay(rest, today, allow_rest_dm).is_some() && self.day.is_none();
        if self.part.is_none() && PARTS.contains(&low(0).as_str()) && when {
            // "Ăn tối" is what it is about, and says when all the same.
            if ["ăn", "bữa", "cơm"].contains(&before.as_str()) {
                words.push(toks[0]);
            } else {
                if before == "buổi" {
                    words.pop();
                }
                self.left = Some((words.len(), toks[0].into()));
            }
            self.part = Some(low(0));
            return 1 + self.nay(low(1) == "nay");
        }
        0
    }
    /// Minutes after midnight, once everything has been heard.
    fn minutes(&self) -> Option<i64> {
        let (h, m, said) = self.time?;
        let h = if said { h } else { self.part.as_ref().map_or(h, |p| at_part(h, p)) };
        Some(h * 60 + m)
    }
    fn nay(&mut self, here: bool) -> usize {
        if here {
            self.day = self.day.or(Some(0));
        }
        here as usize
    }
}

pub fn parse(text: &str, today: Date) -> Option<Entry> {
    parse_in(text, today, crate::i18n::tongue())
}
fn parse_in(text: &str, today: Date, tongue: Tongue) -> Option<Entry> {
    let vi = tongue == Tongue::Vietnamese || is_vietnamese(text);
    let mut day = today;
    let mut spoken = Spoken::default();
    let mut minutes = None;
    let mut words: Vec<&str> = Vec::new();
    let toks: Vec<&str> = text.split_whitespace().collect();
    let has_time = vi
        && (0..toks.len()).any(|k| {
            let low = plain(toks[k]);
            gio(&toks[k..]).is_some()
                || time(&low).is_some()
                || toks.get(k + 1).is_some_and(|n| {
                    let n = n.to_lowercase();
                    (n == "am" || n == "pm") && time(&format!("{low}{n}")).is_some()
                })
        });
    let has_ngay = vi && toks.iter().any(|t| plain(t) == "ngày");
    let mut i = 0;
    while i < toks.len() {
        let raw = toks[i];
        let low = raw.trim_matches([',', ';']).to_lowercase();
        if vi {
            let allow_dm = has_time || has_ngay || i == 0 || i + 1 == toks.len();
            let allow_rest_dm = has_time || has_ngay || i + 2 == toks.len();
            let n = spoken.take(&toks[i..], today, minutes.is_some(), allow_dm, allow_rest_dm, &mut words);
            if n > 0 {
                i += n;
                continue;
            }
        }
        i += 1;
        if minutes.is_none() && spoken.time.is_none() {
            // "3 pm"
            if let Some(next) = toks.get(i).map(|t| t.to_lowercase()).filter(|t| t == "pm" || t == "am") {
                if let Some(m) = time(&format!("{low}{next}")) {
                    minutes = Some(m);
                    i += 1;
                    drop_joiner(&mut words, vi);
                    continue;
                }
            }
            if let Some(m) = time(&low) {
                minutes = Some(m);
                drop_joiner(&mut words, vi);
                continue;
            }
        }
        if day == today && spoken.day.is_none() {
            let hit = match low.as_str() {
                "today" => Some(today),
                "tomorrow" => Some(today.add(1)),
                "dzisiaj" | "dziś" | "dzis" if !vi => Some(today),
                "jutro" if !vi => Some(today.add(1)),
                "pojutrze" if !vi => Some(today.add(2)),
                _ => DAYS.iter().position(|n| (if vi { &n[..2] } else { *n }).contains(&low.as_str())).map(|wd| {
                    let ahead = (wd as i64 - today.weekday() as i64).rem_euclid(7);
                    today.add(if ahead == 0 { 7 } else { ahead })
                }),
            };
            if let Some(d) = hit {
                day = d;
                drop_joiner(&mut words, vi);
                continue;
            }
        }
        words.push(raw);
    }
    if let Some((at, part)) = spoken.left.as_ref().filter(|_| spoken.time.is_none()) {
        words.insert((*at).min(words.len()), part);
    }
    let day = spoken.day.map_or(day, |d| today.add(d));
    let minutes = minutes.or(spoken.minutes());
    let title = words.join(" ").trim_matches([',', ' ']).to_string();
    (!title.is_empty()).then_some(Entry { title, day, minutes })
}

fn drop_joiner(words: &mut Vec<&str>, vi: bool) {
    let last = |words: &[&str], any: &[&str]| words.last().is_some_and(|w| any.contains(&w.to_lowercase().as_str()));
    let joiners: &[&str] = if vi { &["at", "on", "@", "lúc", "vào"] } else { &["at", "on", "o", "w", "we", "na", "@"] };
    if last(words, joiners) {
        // "vào lúc" are two.
        if words.pop().is_some_and(|w| w.to_lowercase() == "lúc") && last(words, &["vào"]) {
            words.pop();
        }
    }
}

/// `25`, `10m`, `1h 30m`, `90s`, `1:30` → seconds.
pub fn duration(text: &str) -> Option<i64> {
    let t = text.trim().to_lowercase();
    if let Ok(m) = t.parse::<i64>() {
        return (1..=1440).contains(&m).then(|| m * 60);
    }
    if let Some((m, s)) = t.split_once(':') {
        let v = m.trim().parse::<i64>().ok()?.checked_mul(60)?.checked_add(s.trim().parse().ok()?)?;
        return (v > 0 && v <= DAY_MAX).then_some(v);
    }
    let (mut total, mut last_k, mut num) = (0i64, 0i64, String::new());
    let mut unit = String::new();
    let mut flush = |num: &mut String, unit: &mut String| -> Option<()> {
        if num.is_empty() && unit.is_empty() {
            return Some(());
        }
        let k = match unit.as_str() {
            "h" | "hr" | "hour" | "hours" | "godz" | "g" | "giờ" | "gio" | "tiếng" => 3600,
            "m" | "min" | "mins" | "minutes" | "minut" | "phút" | "phut" | "p" => 60,
            "s" | "sec" | "secs" | "sek" | "giây" | "giay" => 1,
            "" if last_k == 3600 => 60,
            "" if last_k == 60 => 1,
            _ => return None,
        };
        last_k = k;
        let secs = (num.replace(',', ".").parse::<f64>().ok()? * k as f64).round();
        if !(0.0..=DAY_MAX as f64).contains(&secs) {
            return None;
        }
        total = total.checked_add(secs as i64)?;
        num.clear();
        unit.clear();
        Some(())
    };
    for c in t.chars() {
        if c.is_ascii_digit() {
            if !unit.is_empty() {
                flush(&mut num, &mut unit)?;
            }
            num.push(c);
        } else if matches!(c, '.' | ',') && !num.is_empty() && unit.is_empty() {
            // "1.5h", or "2,5 min" the way it is written in Polish and Vietnamese.
            num.push(c);
        } else if c.is_alphabetic() {
            unit.push(c);
        }
    }
    flush(&mut num, &mut unit)?;
    (total > 0 && total <= DAY_MAX).then_some(total)
}
const DAY_MAX: i64 = 86_400;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn understands() {
        let t = Date::new(2026, 12, 24); // Thursday
        let p = |s: &str| parse_in(s, t, Tongue::English).map(|e| (e.title, e.day, e.minutes));
        assert_eq!(p("Dentist 3pm"), Some(("Dentist".into(), t, Some(900))));
        assert_eq!(p("Dentist at 3 pm tomorrow"), Some(("Dentist".into(), t.add(1), Some(900))));
        assert_eq!(p("Dentysta jutro o 15:30"), Some(("Dentysta".into(), t.add(1), Some(930))));
        assert_eq!(p("Call Sam on Friday"), Some(("Call Sam".into(), t.add(1), None)));
        assert_eq!(p("Obiad w czwartek 12.00"), Some(("Obiad".into(), t.add(7), Some(720))));
        assert_eq!(p("Buy 2 tickets"), Some(("Buy 2 tickets".into(), t, None)));
        assert_eq!(p("15:00"), None);
        assert_eq!(p("  "), None);
    }
    #[test]
    fn understands_vietnamese() {
        let t = Date::new(2026, 12, 24); // Thursday
        let p = |s: &str| parse_in(s, t, Tongue::Vietnamese).map(|e| (e.title, (e.day.days() - t.days(), e.minutes)));
        for (s, title, when) in [
            ("Nha sĩ 15h30", "Nha sĩ", (0, Some(930))),
            ("Nha sĩ lúc 3h chiều mai", "Nha sĩ", (1, Some(900))),
            ("Họp nhóm vào lúc 9 giờ sáng thứ hai", "Họp nhóm", (4, Some(540))),
            ("Ăn tối 7 giờ rưỡi tối hôm nay", "Ăn tối", (0, Some(1170))),
            ("Ăn trưa 12h trưa chủ nhật", "Ăn trưa", (3, Some(720))),
            ("Đón con 1h trưa T6", "Đón con", (1, Some(780))),
            ("Ra sân bay 12h đêm ngày mai", "Ra sân bay", (1, Some(0))),
            ("Nộp báo cáo ngày kia", "Nộp báo cáo", (2, None)),
            ("Đá bóng thứ năm 17:30", "Đá bóng", (7, Some(1050))),
            ("Lunch tomorrow 1pm", "Lunch", (1, Some(780))),
            ("Gọi cho Mai", "Gọi cho Mai", (0, None)),
            ("Mua 2 vé", "Mua 2 vé", (0, None)),
            ("Mua 5g vàng", "Mua 5g vàng", (0, None)),
            ("Gặp khách 3giờ chiều", "Gặp khách", (0, Some(900))),
            ("Mua giấy thứ 9", "Mua giấy thứ 9", (0, None)),
            ("Thi 25h", "Thi 25h", (0, None)),
            // The part of the day comes first, or belongs to the day.
            ("Họp chiều mai 3h", "Họp", (1, Some(900))),
            ("Họp lúc 3h chiều nay", "Họp", (0, Some(900))),
            ("Xem phim tối nay 8h", "Xem phim", (0, Some(1200))),
            ("Xem phim 8h tối nay", "Xem phim", (0, Some(1200))),
            ("Họp buổi sáng thứ hai 9h30", "Họp", (4, Some(570))),
            ("Ăn tối mai 7h", "Ăn tối", (1, Some(1140))),
            ("Họp chiều mai", "Họp chiều", (1, None)),
            ("Tập hát buổi tối", "Tập hát buổi tối", (0, None)),
            ("Đón bạn 12h tối", "Đón bạn", (0, Some(0))),
            ("Họp 3:30 chiều mai", "Họp", (1, Some(930))),
            ("Call Sam 3:30 pm", "Call Sam", (0, Some(930))),
            ("Nộp báo cáo thứ sáu tuần sau", "Nộp báo cáo", (8, None)),
            ("Đi chợ chủ nhật tuần tới 8h", "Đi chợ", (10, Some(480))),
            ("Tiêm vắc xin lần thứ hai", "Tiêm vắc xin lần thứ hai", (0, None)),
            // Spaced minutes, "kém", and guarded counted nouns.
            ("Họp 15 giờ 30", "Họp", (0, Some(930))),
            ("Họp 9h 15", "Họp", (0, Some(555))),
            ("Họp 3 giờ 15 phút chiều", "Họp", (0, Some(915))),
            ("Họp 3 giờ 15 chiều", "Họp", (0, Some(915))),
            ("Họp 9h kém 15", "Họp", (0, Some(525))),
            ("Họp 9 giờ kém 15 phút sáng", "Họp", (0, Some(525))),
            ("Họp 9h 5 người", "Họp 5 người", (0, Some(540))),
            // Numeric dates and "tuần sau"/"tuần tới" alone.
            ("Họp 28/12", "Họp", (4, None)),
            ("Họp 28/12/2026", "Họp", (4, None)),
            ("Họp 28-12-2026", "Họp", (4, None)),
            ("Họp ngày 28", "Họp", (4, None)),
            ("Họp ngày 28/12", "Họp", (4, None)),
            ("Họp ngày 5 tháng 1", "Họp", (12, None)),
            ("Họp ngày 5 tháng 1 năm 2027", "Họp", (12, None)),
            ("Họp mùng 1 tháng 3", "Họp", (67, None)),
            ("Họp mồng 1", "Họp", (8, None)),
            ("Họp 31/2", "Họp 31/2", (0, None)),
            ("Họp 45/3", "Họp 45/3", (0, None)),
            ("Mua 1/2 kg thịt", "Mua 1/2 kg thịt", (0, None)),
            ("Họp 1/2 9h", "Họp", (39, Some(540))),
            ("Họp tuần sau", "Họp", (7, None)),
            ("Họp tuần tới", "Họp", (7, None)),
            // Polish words/joiners must not touch Vietnamese text.
            ("Tập với PT 18h", "Tập với PT", (0, Some(1080))),
            ("Mua na mai", "Mua na", (1, None)),
        ] {
            assert_eq!(p(s), Some((title.into(), when)), "{s}");
        }
        // Year rollover from 2026-12-24.
        let day_of = |s: &str| parse_in(s, t, Tongue::Vietnamese).unwrap().day;
        assert_eq!(day_of("Họp 5/1"), Date::new(2027, 1, 5));
        assert_eq!(day_of("Họp ngày 5"), Date::new(2027, 1, 5));
        assert_eq!(day_of("Họp ngày 31"), Date::new(2026, 12, 31));
        assert_eq!(p("15h"), None);
        assert_eq!(parse_in("Read 1h", t, Tongue::English).unwrap().minutes, None);
        // Vietnamese text under English interface.
        assert_eq!(parse_in("Họp 15 giờ 30", t, Tongue::English), Some(Entry { title: "Họp".into(), day: t, minutes: Some(930) }));
    }
    #[test]
    fn durations() {
        for (s, v) in [
            ("25", 1500),
            ("10m", 600),
            ("1h 30m", 5400),
            ("1h30", 5400),
            ("1 giờ 30", 5400),
            ("10m30", 630),
            ("90s", 90),
            ("1:30", 90),
            ("5 min", 300),
            ("0", 0),
            ("abc", 0),
            ("99999999999999999999h", 0),
            ("1.5h", 5400),
            ("2,5 min", 150),
            ("0.5 h 10m", 2400),
            ("1..5h", 0),
            ("1.5", 0),
            ("10 phút", 600),
            ("1 giờ 30 phút", 5400),
            ("1,5 tiếng", 5400),
            ("1h 30p", 5400),
            ("45 giây", 45),
        ] {
            assert_eq!(duration(s).unwrap_or(0), v, "{s}");
        }
    }
}
