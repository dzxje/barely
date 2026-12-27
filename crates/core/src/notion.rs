//! Dated pages of Notion databases as events. Only what is asked and what is answered; fetching is done elsewhere.
use crate::date::{Date, DAY};
use crate::ics::Event;
use serde_json::{json, Value};

pub const HOST: &str = "https://api.notion.com/v1/";
/// Later ones leave everything but the title out of an answer unless it is asked for by name.
pub const VERSION: &str = "2025-09-03";

/// A database with a date in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub id: String,
    pub name: String,
    /// The property that says when.
    pub date: String,
}

/// What somebody has pasted, if it can be a token.
pub fn token(text: &str) -> Option<&str> {
    let t = text.trim();
    let known = t.starts_with("ntn_") || t.starts_with("secret_");
    (known && (20..=300).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')).then_some(t)
}

/// Asks for the databases the token may read, a hundred at a time.
pub fn search(cursor: Option<&str>) -> String {
    page(json!({ "filter": { "property": "object", "value": "data_source" }, "page_size": 100 }), cursor)
}
/// Asks a database for what happens between two days.
pub fn query(s: &Source, from: Date, to: Date, cursor: Option<&str>) -> String {
    let date = |when: &str, d: Date| json!({ "property": s.date, "date": { when: d.key() } });
    // It compares the first day. What has been going on for months is wanted too, and the latest come first.
    let sorts = [json!({ "property": s.date, "direction": "descending" })];
    page(json!({ "filter": { "and": [date("on_or_after", from.add(-400)), date("on_or_before", to)] }, "sorts": sorts, "page_size": 100 }), cursor)
}
fn page(mut v: Value, cursor: Option<&str>) -> String {
    if let Some(c) = cursor {
        v["start_cursor"] = c.into();
    }
    v.to_string()
}
/// Where to go on, if that was not all.
fn next(v: &Value) -> Option<String> {
    v.get("has_more")?.as_bool()?.then(|| v.get("next_cursor")?.as_str().map(String::from))?
}
fn text(v: Option<&Value>) -> String {
    let parts = v.and_then(Value::as_array).into_iter().flatten();
    parts.filter_map(|t| t.get("plain_text").and_then(Value::as_str)).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Of several dates the one that sounds like the day something is on comes first.
fn rank(property: &str) -> u8 {
    let low = property.to_lowercase();
    let has = |list: &[&str]| list.iter().any(|w| low.contains(w));
    let word = |list: &[&str]| low.split(|c: char| !c.is_alphanumeric()).any(|x| list.contains(&x));
    match () {
        _ if word(&["updated", "edited", "modified", "created", "completed", "closed", "done", "finished", "end", "ended"]) => 3,
        _ if has(&["tạo", "cập nhật", "hoàn thành", "xong", "kết thúc"]) => 3,
        _ if word(&["due", "deadline", "start", "starts", "when", "event", "scheduled", "schedule", "termin"]) || has(&["hạn", "bắt đầu", "lịch", "diễn ra"]) => 0,
        _ if word(&["date", "day", "data"]) || has(&["ngày"]) => 1,
        _ => 2,
    }
}
/// The answer to `search`. Databases without a date are left out. `None`: that was no answer at all.
pub fn sources(answer: &str) -> Option<(Vec<Source>, Option<String>)> {
    let v: Value = serde_json::from_str(answer).ok()?;
    let read = |s: &Value| {
        let gone = ["in_trash", "archived", "is_archived"].iter().any(|k| s.get(*k).and_then(Value::as_bool).unwrap_or(false));
        // The id becomes part of an address.
        let id = s.get("id")?.as_str().filter(|i| !gone && !i.is_empty() && i.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))?;
        let dates = || s.get("properties").and_then(Value::as_object).into_iter().flatten().filter(|p| p.1.get("type").and_then(Value::as_str) == Some("date")).map(|p| p.0);
        let date = dates().min_by_key(|d| rank(d))?;
        Some(Source { id: id.into(), name: text(s.get("title")), date: date.clone() })
    };
    Some((v.get("results")?.as_array()?.iter().filter_map(read).collect(), next(&v)))
}

/// The answer to `query`. `to_local` turns UTC seconds into local ones, `to_utc` those of a zone like `Asia/Tokyo` into UTC.
pub fn events(answer: &str, s: &Source, to_local: &dyn Fn(i64) -> i64, to_utc: &dyn Fn(&str, i64) -> Option<i64>) -> Option<(Vec<Event>, Option<String>)> {
    let v: Value = serde_json::from_str(answer).ok()?;
    let read = |p: &Value| {
        let of = p.get("properties")?.as_object()?;
        let date = of.get(&s.date)?.get("date")?;
        let zone = date.get("time_zone").and_then(Value::as_str);
        let there = |t: i64| zone.and_then(|z| to_utc(z, t)).map_or(t, to_local);
        let (start, all_day) = moment(date.get("start")?.as_str()?, to_local, &there)?;
        let end = date.get("end").and_then(Value::as_str).and_then(|e| moment(e, to_local, &there)).map(|e| e.0);
        // The last day of several is one of them.
        let end = if all_day { end.unwrap_or(start) + DAY } else { end.unwrap_or(start) };
        let title = of.values().find(|v| v.get("type").and_then(Value::as_str) == Some("title")).map(|v| text(v.get("title"))).unwrap_or_default();
        let link = p.get("url").and_then(Value::as_str).filter(|u| u.starts_with("https://")).unwrap_or_default().to_string();
        Some(Event { title: if title.is_empty() { s.name.clone() } else { title }, place: s.name.clone(), start, end: end.max(start), all_day, link, from: String::new() })
    };
    Some((v.get("results")?.as_array()?.iter().filter_map(read).collect(), next(&v)))
}

/// `2026-09-15`, `2026-09-15T09:00:00.000+07:00`, or without a zone: then `there` knows whose clocks that are. Whether it
/// is a whole day.
fn moment(s: &str, to_local: &dyn Fn(i64) -> i64, there: &dyn Fn(i64) -> i64) -> Option<(i64, bool)> {
    let day = Date::parse(s.get(..10)?)?;
    if s.len() == 10 {
        return Some((day.at(0), true));
    }
    let n = |r: std::ops::Range<usize>| s.get(r).filter(|x| x.bytes().all(|b| b.is_ascii_digit())).and_then(|x| x.parse::<i64>().ok());
    let (h, m) = (n(11..13).filter(|h| *h < 24)?, n(14..16).filter(|m| *m < 60)?);
    let t = day.at(h * 60 + m);
    if s.ends_with('Z') {
        return Some((to_local(t), false));
    }
    let zone = s.len().checked_sub(6).filter(|i| *i >= 16).and_then(|i| s.get(i..)).filter(|z| z.starts_with(['+', '-']) && z.as_bytes()[3] == b':');
    let Some(z) = zone else { return Some((there(t), false)) };
    let away = z.get(1..3)?.parse::<i64>().ok()? * 3600 + z.get(4..6)?.parse::<i64>().ok()? * 60;
    Some((to_local(if z.starts_with('-') { t + away } else { t - away }), false))
}

#[cfg(test)]
mod tests {
    use super::*;
    const FOUND: &str = r#"{"object":"list","has_more":true,"next_cursor":"abc","results":[
        {"object":"data_source","id":"bc1211ca-0000","title":[{"plain_text":"Việc "},{"plain_text":"nhà"}],"properties":{"Name":{"type":"title"},"Created":{"type":"date"},"Ngày làm":{"type":"date"}}},
        {"object":"data_source","id":"no-date","title":[],"properties":{"Name":{"type":"title"}}},
        {"object":"data_source","id":"gone","in_trash":true,"title":[],"properties":{"Date":{"type":"date"}}},
        {"object":"data_source","id":"../users","title":[],"properties":{"Date":{"type":"date"}}},
        {"object":"data_source","id":"partial"}]}"#;
    fn source() -> Source {
        Source { id: "bc1211ca-0000".into(), name: "Việc nhà".into(), date: "Ngày làm".into() }
    }
    #[test]
    fn databases_with_a_date_are_found() {
        assert_eq!(sources(FOUND), Some((vec![source()], Some("abc".into()))));
        assert_eq!(sources(r#"{"object":"error","status":401}"#), None);
        assert_eq!(sources("<html>"), None);
    }
    #[test]
    fn the_right_one_of_several_dates() {
        for (names, best) in [
            (&["Updated", "Due"][..], "Due"),
            (&["Ngày hoàn thành", "Ngày tạo", "Hạn chót"], "Hạn chót"),
            (&["End date", "Start date"], "Start date"),
            (&["Completed date", "Date"], "Date"),
            (&["Ngày cập nhật", "Ngày"], "Ngày"),
            (&["Weekend", "Created"], "Weekend"),
            (&["Date", "Event day"], "Event day"),
        ] {
            assert_eq!(names.iter().min_by_key(|n| rank(n)), Some(&best), "{names:?}");
        }
    }
    #[test]
    fn asks_for_the_days_that_are_shown() {
        let v: Value = serde_json::from_str(&query(&source(), Date::new(2026, 1, 1), Date::new(2026, 3, 31), Some("x"))).unwrap();
        assert_eq!(v["filter"]["and"][0], json!({ "property": "Ngày làm", "date": { "on_or_after": "2024-11-27" } }));
        assert_eq!(v["filter"]["and"][1]["date"]["on_or_before"], "2026-03-31");
        assert_eq!((v["start_cursor"].as_str(), v["page_size"].as_i64()), (Some("x"), Some(100)));
        assert!(!search(None).contains("start_cursor"));
    }
    #[test]
    fn pages_become_events() {
        let page = |date: &str, title: &str| {
            format!(r#"{{"object":"page","url":"https://www.notion.so/p","properties":{{"Name":{{"type":"title","title":[{{"plain_text":"{title}"}}]}},"Ngày làm":{{"type":"date","date":{date}}}}}}}"#)
        };
        let all = [
            page(r#"{"start":"2026-12-24T09:30:00.000+07:00","end":"2026-12-24T10:00:00.000+07:00","time_zone":null}"#, "Họp"),
            page(r#"{"start":"2026-12-24","end":"2026-12-26"}"#, "Nghỉ"),
            page(r#"{"start":"2026-12-24","end":null}"#, ""),
            page(r#"{"start":"2026-12-24T08:00:00","time_zone":"Asia/Ho_Chi_Minh"}"#, "Ở đây"),
            page(r#"{"start":"2026-12-24T09:00:00","end":"2026-12-24T10:00:00","time_zone":"Asia/Tokyo"}"#, "Tokyo"),
            page(r#"{"start":"2026-12-24T01:00:00Z"}"#, "Z"),
            page("null", "Không có ngày"),
            page(r#"{"start":"soon"}"#, "Sai"),
        ];
        let text = format!(r#"{{"results":[{}],"has_more":false,"next_cursor":null}}"#, all.join(","));
        let (v, next) = events(&text, &source(), &|t| t + 7 * 3600, &|z, t| (z == "Asia/Tokyo").then_some(t - 9 * 3600)).unwrap();
        let d = Date::new(2026, 12, 24);
        let got: Vec<_> = v.iter().map(|e| (e.title.as_str(), e.start, e.end, e.all_day)).collect();
        assert_eq!(
            got,
            [
                ("Họp", d.at(570), d.at(600), false),
                ("Nghỉ", d.at(0), d.add(3).at(0), true),
                ("Việc nhà", d.at(0), d.add(1).at(0), true),
                ("Ở đây", d.at(480), d.at(480), false),
                ("Tokyo", d.at(420), d.at(480), false),
                ("Z", d.at(480), d.at(480), false),
            ]
        );
        assert_eq!((next, v[0].link.as_str()), (None, "https://www.notion.so/p"));
    }
    #[test]
    fn only_tokens_are_taken_for_tokens() {
        assert_eq!(token(" ntn_0123456789abcdefABCDEF \n"), Some("ntn_0123456789abcdefABCDEF"));
        for t in ["", "ntn_", "hello", "https://www.notion.so/x", "ntn_0123456789 abcdefABCDEF", "ntn_0123456789abc\r\nX: y"] {
            assert_eq!(token(t), None, "{t:?}");
        }
    }
}
