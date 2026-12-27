//! Extra quota readings: Antigravity usage output and Claude rate-limit hits.
use crate::date::{Date, DAY};
use crate::usage::{moment, num, secs, Plan, Window};
use serde_json::Value;

const FIVE_HOURS: i64 = 5 * 3600;
const SEVEN_DAYS: i64 = 7 * DAY;

/// Window length in seconds for an Antigravity bucket label like `"5h"`, `"weekly"`, `"12h"`, or `"3d"`.
fn window_length(s: &str) -> Option<i64> {
    match s {
        "5h" => Some(FIVE_HOURS),
        "weekly" => Some(SEVEN_DAYS),
        other => {
            if let Some(n) = other.strip_suffix('h') {
                n.parse::<f64>().ok().filter(|n| n.is_finite() && *n > 0.0).map(|n| secs(n * 3600.0))
            } else if let Some(n) = other.strip_suffix('d') {
                n.parse::<f64>().ok().filter(|n| n.is_finite() && *n > 0.0).map(|n| secs(n * DAY as f64))
            } else {
                None
            }
        }
    }
}

/// Usage plans from what `agy usage --json` prints.
pub fn antigravity(json: &str, seen: i64) -> Vec<Plan> {
    let Ok(v) = serde_json::from_str::<Value>(json) else { return vec![] };
    if v.get("status").and_then(Value::as_str) != Some("SUCCESS") {
        return vec![];
    }
    let Some(groups) = v.pointer("/command/data/groups").and_then(Value::as_array) else { return vec![] };
    groups
        .iter()
        .filter_map(|g| {
            let buckets = g.get("buckets")?.as_array()?;
            let mut windows: Vec<Window> = buckets
                .iter()
                .filter_map(|b| {
                    let rem = num(b, &["remaining_fraction"])?;
                    let used = ((1.0 - rem) * 100.0).clamp(0.0, 100.0) as f32;
                    let resets_at = b.get("reset_time").and_then(moment).unwrap_or(0);
                    let kind = b.get("window").and_then(Value::as_str).unwrap_or_default();
                    let (length, label) = match window_length(kind) {
                        Some(len) => (len, String::new()),
                        None => (0, b.get("name").and_then(Value::as_str).unwrap_or_default().into()),
                    };
                    Some(Window { label, used, resets_at, length })
                })
                .collect();
            if windows.is_empty() {
                return None;
            }
            windows.sort_by_key(|w| w.length);
            let first_id = buckets.first().and_then(|b| b.get("id")).and_then(Value::as_str).unwrap_or_default();
            let prefix = first_id.split('-').next().unwrap_or_default();
            let raw_name = g.get("name").and_then(Value::as_str).unwrap_or_default();
            let name = raw_name.strip_suffix(" Models").or_else(|| raw_name.strip_suffix(" models")).unwrap_or(raw_name).replace(" and ", ", ");
            Some(Plan { id: format!("antigravity/{prefix}"), name, maker: "Antigravity".into(), windows, seen, spare: 0 })
        })
        .collect()
}

/// A moment when Claude reported that a limit was reached.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub at: i64,
    pub length: i64,
    pub resets_at: i64,
}

/// Rate-limit hits recorded in a Claude Code session file (one JSON object per line).
pub fn hits(jsonl: &str) -> Vec<Hit> {
    jsonl
        .lines()
        .filter(|l| l.contains("rateLimitType"))
        .filter_map(|l| {
            let v: Value = serde_json::from_str(l).ok()?;
            let at = v.get("timestamp").filter(|t| t.is_string()).and_then(moment)?;
            let info = v.get("quotaLimits").or_else(|| v.pointer("/apiErrorParams/rate_limit_info"))?;
            if info.get("status").and_then(Value::as_str) != Some("rejected") {
                return None;
            }
            let length = match info.get("rateLimitType").and_then(Value::as_str)? {
                "five_hour" => FIVE_HOURS,
                "seven_day" => SEVEN_DAYS,
                _ => return None,
            };
            let resets_at = secs(num(info, &["resetsAt"])?);
            Some(Hit { at, length, resets_at })
        })
        .collect()
}

/// Apply Claude rate-limit hits that are still active and newer than the plan reading.
pub fn with_hits(plan: Option<Plan>, hits: &[Hit], now: i64) -> Option<Plan> {
    let mut best: Vec<Hit> = vec![];
    for &h in hits {
        if h.resets_at <= now {
            continue;
        }
        match best.iter_mut().find(|b| b.length == h.length) {
            Some(b) if h.at > b.at => *b = h,
            Some(_) => {}
            None => best.push(h),
        }
    }

    let plan_seen = plan.as_ref().map_or(i64::MIN, |p| p.seen);
    let applicable: Vec<Hit> = best.into_iter().filter(|h| plan_seen <= h.at).collect();
    if applicable.is_empty() {
        return plan;
    }

    let mut out = plan.unwrap_or_else(|| Plan { id: "claude".into(), name: "Claude".into(), maker: "Claude".into(), ..Default::default() });
    for h in applicable {
        match out.windows.iter_mut().find(|w| w.length == h.length) {
            Some(w) => {
                w.used = 100.0;
                w.resets_at = h.resets_at;
            }
            None => out.windows.push(Window { label: String::new(), used: 100.0, resets_at: h.resets_at, length: h.length }),
        }
        out.seen = out.seen.max(h.at);
    }
    out.windows.sort_by_key(|w| w.length);
    if out.windows.is_empty() {
        None
    } else {
        Some(out)
    }
}

/// What Claude Code answered when it was asked for its limits.
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    Plan(Plan),
    Nothing,
    /// It took the question for a prompt, which costs something: never ask that version again.
    Costly,
}

fn parse_month(s: &str) -> Option<u8> {
    const MONTHS: [&str; 12] = ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];
    let lower = s.to_ascii_lowercase();
    (lower.len() >= 3).then(|| MONTHS.iter().position(|m| m.starts_with(&lower)).map(|i| (i + 1) as u8)).flatten()
}

fn parse_month_day(s: &str) -> Option<(u8, u8)> {
    let mut it = s.split_whitespace();
    let m = parse_month(it.next()?)?;
    let d: u8 = it.next()?.parse().ok()?;
    (it.next().is_none() && d >= 1).then_some((m, d))
}

fn valid_date(y: i32, m: u8, d: u8) -> Option<Date> {
    if !(1..=12).contains(&m) || !(1970..=9999).contains(&y) {
        return None;
    }
    let dt = Date::new(y, m, d);
    (d >= 1 && d <= dt.month_len()).then_some(dt)
}

fn parse_time(s: &str) -> Option<i64> {
    let (rest, pm) = if let Some(r) = s.strip_suffix("am").or_else(|| s.strip_suffix("AM")) { (r, false) } else { (s.strip_suffix("pm").or_else(|| s.strip_suffix("PM"))?, true) };
    let (h_s, m_s) = match rest.split_once(':') {
        Some((h, m)) => (h, Some(m)),
        None => (rest, None),
    };
    let h: i64 = h_s.parse().ok()?;
    let m: i64 = match m_s {
        Some(ms) => ms.parse().ok()?,
        None => 0,
    };
    if !(1..=12).contains(&h) || !(0..60).contains(&m) {
        return None;
    }
    let h24 = match (h, pm) {
        (12, false) => 0,
        (12, true) => 12,
        (h, false) => h,
        (h, true) => h + 12,
    };
    Some(h24 * 3600 + m * 60)
}

fn parse_reset(rest: &str, seen: i64) -> Option<i64> {
    let after = rest.split_once("resets ")?.1.trim();
    let body = after.strip_suffix("(UTC)")?.trim();
    let parts: Vec<&str> = body.split(',').map(str::trim).collect();
    match parts.as_slice() {
        [time_s] => {
            let tod = parse_time(time_s)?;
            let t = Date::of(seen).days() * DAY + tod;
            Some(if t < seen { t + DAY } else { t })
        }
        [md_s, time_s] => {
            let (m, d) = parse_month_day(md_s)?;
            let tod = parse_time(time_s)?;
            let y = Date::of(seen).y;
            [y - 1, y, y + 1].into_iter().filter_map(|cy| valid_date(cy, m, d).map(|dt| dt.days() * DAY + tod)).min_by_key(|&t| t.abs_diff(seen))
        }
        [md_s, year_s, time_s] => {
            let (m, d) = parse_month_day(md_s)?;
            let y: i32 = year_s.parse().ok()?;
            let tod = parse_time(time_s)?;
            let dt = valid_date(y, m, d)?;
            Some(dt.days() * DAY + tod)
        }
        _ => None,
    }
}

/// Reads what `claude -p /usage --output-format json` prints with its clock set to UTC.
pub fn claude_usage(json: &str, seen: i64) -> Answer {
    let Ok(v) = serde_json::from_str::<Value>(json) else { return Answer::Nothing };
    if num(&v, &["num_turns"]).is_some_and(|n| n > 0.0) || num(&v, &["total_cost_usd"]).is_some_and(|n| n > 0.0) {
        return Answer::Costly;
    }
    if v.get("is_error").and_then(Value::as_bool) == Some(true) {
        return Answer::Nothing;
    }
    let Some(result) = v.get("result").and_then(Value::as_str) else { return Answer::Nothing };

    let mut windows = vec![];
    for raw in result.lines() {
        let line = raw.trim();
        let (length, label, rest) = if let Some(rest) = line.strip_prefix("Current session: ") {
            (FIVE_HOURS, String::new(), rest)
        } else if let Some(after) = line.strip_prefix("Current week (") {
            let Some((kind, rest)) = after.split_once("): ") else { continue };
            let label = if kind == "all models" { String::new() } else { kind.strip_suffix(" only").unwrap_or(kind).trim().to_string() };
            (SEVEN_DAYS, label, rest)
        } else {
            continue;
        };
        let Some((pct_part, _)) = rest.split_once("% used") else { continue };
        let Some(pct) = pct_part.split_whitespace().last().and_then(|s| s.parse::<f64>().ok()).filter(|n| n.is_finite()) else {
            continue;
        };
        let used = pct.clamp(0.0, 100.0) as f32;
        let resets_at = parse_reset(rest, seen).unwrap_or(0);
        windows.push(Window { label, used, resets_at, length });
    }
    if windows.is_empty() {
        Answer::Nothing
    } else {
        Answer::Plan(Plan { id: "claude".into(), name: "Claude".into(), maker: "Claude".into(), windows, seen, spare: 0 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AGY: &str = r#"{"status":"SUCCESS","command":{"name":"usage","data":{"groups":[{"name":"Gemini Models","buckets":[{"id":"gemini-weekly","name":"Weekly Limit Remaining","window":"weekly","remaining_fraction":0.916,"reset_time":"2027-01-01T06:55:06Z"},{"id":"gemini-5h","name":"Five Hour Limit Remaining","window":"5h","remaining_fraction":0.806,"reset_time":"2026-12-26T14:18:55Z"}]},{"name":"Claude and GPT models","buckets":[{"id":"3p-weekly","window":"weekly","remaining_fraction":1},{"id":"3p-5h","window":"5h","remaining_fraction":1}]}]}}}"#;

    #[test]
    fn reads_antigravity() {
        let plans = antigravity(AGY, 42);
        assert_eq!(plans.len(), 2);

        assert_eq!(plans[0].id, "antigravity/gemini");
        assert_eq!(plans[0].name, "Gemini");
        assert_eq!(plans[0].maker, "Antigravity");
        assert_eq!(plans[0].seen, 42);
        assert_eq!(plans[0].spare, 0);
        assert_eq!(plans[0].windows.len(), 2);
        assert_eq!(plans[0].windows[0].length, FIVE_HOURS);
        assert!((plans[0].windows[0].used - 19.4).abs() < 0.01);
        assert_eq!(plans[0].windows[0].label, "");
        assert!(plans[0].windows[0].resets_at > 0);
        assert_eq!(plans[0].windows[1].length, SEVEN_DAYS);
        assert!((plans[0].windows[1].used - 8.4).abs() < 0.01);

        assert_eq!(plans[1].id, "antigravity/3p");
        assert_eq!(plans[1].name, "Claude, GPT");
        assert_eq!(plans[1].windows[0].used, 0.0);
        assert_eq!(plans[1].windows[0].resets_at, 0);
    }

    #[test]
    fn antigravity_custom_and_bad_inputs() {
        let custom = r#"{"status":"SUCCESS","command":{"data":{"groups":[{"name":"Other","buckets":[{"id":"o-1","name":"Weird","window":"weird","remaining_fraction":1.5},{"id":"o-2","window":"12h","remaining_fraction":-0.2},{"id":"o-3","window":"3d","remaining_fraction":0.5},{"id":"o-4","window":"5h"}]},{"name":"Empty","buckets":[{"id":"e-1","window":"5h"}]}]}}}"#;
        let plans = antigravity(custom, 1);
        assert_eq!(plans.len(), 1);
        assert_eq!(plans[0].windows.len(), 3);
        assert_eq!((plans[0].windows[0].length, plans[0].windows[0].label.as_str(), plans[0].windows[0].used), (0, "Weird", 0.0));
        assert_eq!((plans[0].windows[1].length, plans[0].windows[1].used), (12 * 3600, 100.0));
        assert_eq!((plans[0].windows[2].length, plans[0].windows[2].used), (3 * DAY, 50.0));

        for bad in ["", "{", "[]", "null", "7", "garbage", r#"{"status":"ERROR","command":{"data":{"groups":[]}}}"#, r#"{"status":"SUCCESS"}"#] {
            assert!(antigravity(bad, 0).is_empty(), "{bad}");
        }
    }

    #[test]
    fn reads_claude_hits() {
        let jsonl = [
            r#"{"timestamp":"1970-01-01T00:00:10Z","quotaLimits":{"status":"rejected","resetsAt":500,"rateLimitType":"five_hour"}}"#,
            r#"{"timestamp":"1970-01-01T00:00:20Z","apiErrorParams":{"rate_limit_info":{"status":"rejected","resetsAt":900,"rateLimitType":"seven_day"}}}"#,
            r#"{"timestamp":"1970-01-01T00:00:30Z","quotaLimits":{"status":"allowed","resetsAt":900,"rateLimitType":"five_hour"}}"#,
            r#"{"timestamp":"1970-01-01T00:00:40Z","quotaLimits":{"status":"rejected","resetsAt":900,"rateLimitType":"other"}}"#,
            r#"{"no_rate_limit_here":true}"#,
            r#"truncated {"rateLimitType":"five_hour""#,
        ]
        .join("\n");
        let h = hits(&jsonl);
        assert_eq!(h, vec![Hit { at: 10, length: FIVE_HOURS, resets_at: 500 }, Hit { at: 20, length: SEVEN_DAYS, resets_at: 900 },]);
        assert!(hits("").is_empty());
        assert!(hits("garbage\n{\"rateLimitType\":").is_empty());
    }

    #[test]
    fn applies_hits_to_plan() {
        let all = [
            Hit { at: 10, length: FIVE_HOURS, resets_at: 500 },
            Hit { at: 30, length: FIVE_HOURS, resets_at: 600 },
            Hit { at: 40, length: SEVEN_DAYS, resets_at: 90 }, // expired at now=100
        ];
        // Without a plan, creates claude plan with active hit.
        let p = with_hits(None, &all, 100).unwrap();
        assert_eq!((p.id.as_str(), p.name.as_str(), p.maker.as_str(), p.seen), ("claude", "Claude", "Claude", 30));
        assert_eq!(p.windows, vec![Window { label: String::new(), used: 100.0, resets_at: 600, length: FIVE_HOURS }]);

        // Newer plan ignores older hit.
        let newer = Plan { id: "claude".into(), name: "Claude".into(), maker: "Claude".into(), seen: 50, ..Default::default() };
        assert_eq!(with_hits(Some(newer.clone()), &all, 100), Some(newer));

        // Older plan gets updated and sorted.
        let older = Plan {
            id: "claude".into(),
            name: "Claude".into(),
            maker: "Claude".into(),
            windows: vec![Window { label: String::new(), used: 20.0, resets_at: 999, length: SEVEN_DAYS }],
            seen: 5,
            spare: 0,
        };
        let merged = with_hits(Some(older), &all, 100).unwrap();
        assert_eq!(merged.seen, 30);
        assert_eq!(merged.windows.len(), 2);
        assert_eq!((merged.windows[0].length, merged.windows[0].used, merged.windows[0].resets_at), (FIVE_HOURS, 100.0, 600));
        assert_eq!((merged.windows[1].length, merged.windows[1].used), (SEVEN_DAYS, 20.0));

        // No active hits -> None if no plan.
        assert_eq!(with_hits(None, &[], 100), None);
    }

    #[test]
    fn reads_claude_usage() {
        let seen = Date::new(2026, 12, 27).days() * DAY + 12 * 3600;
        let sample = r#"{"is_error":false,"num_turns":0,"total_cost_usd":0,"local_command":"usage","result":"You are currently using your subscription ...\n\nCurrent session: 2% used · 5m of 5h · resets Dec 27, 1:10pm (UTC)\nCurrent week (all models): 24% used · day 6 of 7 · resets Dec 29, 6am (UTC)\n\nWhat's contributing ..."}"#;
        let Answer::Plan(p) = claude_usage(sample, seen) else { panic!("expected plan") };
        assert_eq!((p.id.as_str(), p.name.as_str(), p.maker.as_str(), p.seen, p.spare), ("claude", "Claude", "Claude", seen, 0));
        assert_eq!(
            p.windows,
            vec![
                Window { label: String::new(), used: 2.0, resets_at: Date::new(2026, 12, 27).days() * DAY + 13 * 3600 + 10 * 60, length: FIVE_HOURS },
                Window { label: String::new(), used: 24.0, resets_at: Date::new(2026, 12, 29).days() * DAY + 6 * 3600, length: SEVEN_DAYS },
            ]
        );

        // Decimals, label ("Sonnet only" -> "Sonnet"), clamping, explicit year, and time-only (today vs tomorrow).
        let text = r#"{"is_error":false,"num_turns":0,"total_cost_usd":0,"result":"Current session: 2.5% used · resets 1:10pm (UTC)\nCurrent week (Sonnet only): 105% used · resets Jan 3, 2027, 6am (UTC)\nCurrent session: no percent here"}"#;
        let Answer::Plan(p1) = claude_usage(text, seen) else { panic!("expected plan") };
        assert_eq!(p1.windows.len(), 2);
        assert_eq!(p1.windows[0], Window { label: String::new(), used: 2.5, resets_at: Date::new(2026, 12, 27).days() * DAY + 13 * 3600 + 10 * 60, length: FIVE_HOURS });
        assert_eq!(p1.windows[1], Window { label: "Sonnet".into(), used: 100.0, resets_at: Date::new(2027, 1, 3).days() * DAY + 6 * 3600, length: SEVEN_DAYS });
        let later = Date::new(2026, 12, 27).days() * DAY + 14 * 3600;
        let Answer::Plan(p2) = claude_usage(text, later) else { panic!("expected plan") };
        assert_eq!(p2.windows[0].resets_at, Date::new(2026, 12, 28).days() * DAY + 13 * 3600 + 10 * 60);

        // New Year both ways.
        let dec30 = Date::new(2026, 12, 30).days() * DAY;
        let jan2 = Date::new(2027, 1, 2).days() * DAY;
        let ny_fwd = r#"{"result":"Current week (all models): 10% used · resets Jan 2, 12am (UTC)"}"#;
        let Answer::Plan(pf) = claude_usage(ny_fwd, dec30) else { panic!("expected plan") };
        assert_eq!(pf.windows[0].resets_at, jan2);
        let ny_back = r#"{"result":"Current week (all models): 10% used · resets Dec 30, 12pm (UTC)"}"#;
        let Answer::Plan(pb) = claude_usage(ny_back, jan2) else { panic!("expected plan") };
        assert_eq!(pb.windows[0].resets_at, dec30 + 12 * 3600);

        // Bad zone -> resets_at 0.
        let bad_zone = r#"{"result":"Current session: 10% used · resets Dec 27, 1:10pm (PST)"}"#;
        let Answer::Plan(pz) = claude_usage(bad_zone, seen) else { panic!("expected plan") };
        assert_eq!(pz.windows[0].resets_at, 0);

        // Times that are none.
        for when in ["Feb 30, 6am (UTC)", "Dec 27, 13pm (UTC)", "Dec 27, 1:75pm (UTC)", "Jan 3, 2147483647, 6am (UTC)", "Tết, 6am (UTC)", "(UTC)", ", , (UTC)", "Dec 27"] {
            let Answer::Plan(p) = claude_usage(&format!(r#"{{"result":"Current session: 10% used · resets {when}"}}"#), seen) else { panic!("expected plan") };
            assert_eq!(p.windows[0].resets_at, 0, "{when}");
        }

        // Costly (checked before is_error).
        assert_eq!(claude_usage(r#"{"is_error":true,"num_turns":1,"total_cost_usd":0,"result":""}"#, seen), Answer::Costly);
        assert_eq!(claude_usage(r#"{"is_error":false,"num_turns":0,"total_cost_usd":0.001,"result":""}"#, seen), Answer::Costly);

        // Error and garbage.
        assert_eq!(claude_usage(r#"{"is_error":true,"num_turns":0,"total_cost_usd":0,"result":"Current session: 2% used"}"#, seen), Answer::Nothing);
        for bad in ["", "{", "[]", "garbage", r#"{"result":"nothing here"}"#, r#"{"result":"Current session: bad% used"}"#] {
            assert_eq!(claude_usage(bad, seen), Answer::Nothing, "{bad}");
        }
    }
}
