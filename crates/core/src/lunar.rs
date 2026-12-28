//! The Vietnamese lunar calendar, worked out as Hồ Ngọc Đức describes it: months begin on the day of the new moon and the
//! eleventh one holds the winter solstice, both by the clock of Vietnam (UTC+7) wherever the computer is.
//! <https://www.xemamlich.uhm.vn/calrules_en.html>
use crate::date::Date;
use crate::i18n::{tongue, Tongue};
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lunar {
    /// The year in which the lunar year began.
    pub y: i32,
    pub m: u8,
    pub d: u8,
    /// A second month with the same number.
    pub leap: bool,
}

/// Days between the beginning of the Julian day count and 1970-01-01.
const EPOCH: i64 = 2_440_588;
/// Between two new moons, on average.
const MONTH: f64 = 29.530588853;
/// The new moon counted as number 0, on 1 January 1900.
const FIRST: f64 = 2_415_021.076_998_695;

/// The local day, counted like `Date::days`, of new moon number `k`. After Jean Meeus, "Astronomical Algorithms", 1998.
fn new_moon(k: i64) -> i64 {
    let k = k as f64;
    // Julian centuries since noon on 0 January 1900.
    let t = k / 1236.85;
    let (t2, t3) = (t * t, t * t * t);
    let sin = |deg: f64| (deg * PI / 180.0).sin();
    let mean = 2_415_020.759_33 + 29.53058868 * k + 0.0001178 * t2 - 0.000000155 * t3 + 0.00033 * sin(166.56 + 132.87 * t - 0.009173 * t2);
    let sun = 359.2242 + 29.10535608 * k - 0.0000333 * t2 - 0.00000347 * t3;
    let moon = 306.0253 + 385.81691806 * k + 0.0107306 * t2 + 0.00001236 * t3;
    // How far the moon is from its node.
    let node = 21.2964 + 390.67050646 * k - 0.0016528 * t2 - 0.00000239 * t3;
    let shift = (0.1734 - 0.000393 * t) * sin(sun) + 0.0021 * sin(2.0 * sun) - 0.4068 * sin(moon) + 0.0161 * sin(2.0 * moon) - 0.0004 * sin(3.0 * moon) + 0.0104 * sin(2.0 * node)
        - 0.0051 * sin(sun + moon)
        - 0.0074 * sin(sun - moon)
        + 0.0004 * sin(2.0 * node + sun)
        - 0.0004 * sin(2.0 * node - sun)
        - 0.0006 * sin(2.0 * node + moon)
        + 0.0010 * sin(2.0 * node - moon)
        + 0.0005 * sin(2.0 * moon + sun);
    // Between the even time of astronomers and that of clocks.
    let delta = if t < -11.0 { 0.001 + 0.000839 * t + 0.0002261 * t2 - 0.00000845 * t3 - 0.000000081 * t * t3 } else { -0.000278 + 0.000265 * t + 0.000262 * t2 };
    (mean + shift - delta + 0.5 + 7.0 / 24.0).floor() as i64 - EPOCH
}

/// Which twelfth of its yearly way the sun is in as this local day begins; 9 starts at the winter solstice.
fn sun(day: i64) -> i64 {
    // Julian centuries since noon on 1 January 2000.
    let t = ((day + EPOCH) as f64 - 2_451_545.5 - 7.0 / 24.0) / 36525.0;
    let t2 = t * t;
    let rad = PI / 180.0;
    let mean = 357.52910 + 35999.05030 * t - 0.0001559 * t2 - 0.00000048 * t * t2;
    let long = 280.46645 + 36000.76983 * t + 0.0003032 * t2;
    let off = (1.914600 - 0.004817 * t - 0.000014 * t2) * (rad * mean).sin() + (0.019993 - 0.000101 * t) * (2.0 * rad * mean).sin() + 0.000290 * (3.0 * rad * mean).sin();
    ((long + off).rem_euclid(360.0) / 30.0) as i64
}

fn number(day: i64) -> i64 {
    (((day + EPOCH) as f64 - FIRST) / MONTH).floor() as i64
}

/// The new moon that begins the eleventh month, which holds the winter solstice of year `y`.
fn eleventh(y: i32) -> i64 {
    let k = number(Date::new(y, 12, 31).days());
    if sun(new_moon(k)) >= 9 {
        k - 1
    } else {
        k
    }
}

impl Lunar {
    pub fn of(date: Date) -> Self {
        let day = date.days();
        let mut k = number(day) + 1;
        while new_moon(k) > day {
            k -= 1;
        }
        // The eleventh months around this day.
        let (mut y, mut from, mut to) = (date.y, eleventh(date.y - 1), eleventh(date.y));
        if k >= to {
            (y, from, to) = (date.y + 1, to, eleventh(date.y + 1));
        }
        let nth = k - from;
        // With thirteen months between them, the first in which the sun stays in one twelfth is the leap month.
        let leap = if to - from > 12 { (1..=13).find(|i| sun(new_moon(from + i)) == sun(new_moon(from + i + 1))) } else { None };
        let back = leap.is_some_and(|l| nth >= l) as i64;
        let m = (nth - back + 10) % 12 + 1;
        if m >= 11 && nth < 4 {
            y -= 1;
        }
        Lunar { y, m: m as u8, d: (day - new_moon(k) + 1) as u8, leap: leap == Some(nth) }
    }

    /// Below the number of a day in a month: `15`, and `1/8` where a month begins.
    pub fn small(&self) -> String {
        if self.d == 1 {
            format!("1/{}", self.m)
        } else {
            self.d.to_string()
        }
    }

    /// The first and the fifteenth, days for offerings.
    pub fn marked(&self) -> bool {
        matches!(self.d, 1 | 15)
    }

    /// `Bính Ngọ`: the name of the year.
    pub fn year(&self) -> String {
        const STEMS: [&str; 10] = ["Canh", "Tân", "Nhâm", "Quý", "Giáp", "Ất", "Bính", "Đinh", "Mậu", "Kỷ"];
        const BRANCHES: [&str; 12] = ["Thân", "Dậu", "Tuất", "Hợi", "Tý", "Sửu", "Dần", "Mão", "Thìn", "Tỵ", "Ngọ", "Mùi"];
        format!("{} {}", STEMS[self.y.rem_euclid(10) as usize], BRANCHES[self.y.rem_euclid(12) as usize])
    }

    /// `20/11 âm lịch`, for a line with little room.
    pub fn short(&self) -> String {
        let (d, m) = (self.d, self.m);
        match (tongue(), self.leap) {
            (Tongue::Vietnamese, false) => format!("{d}/{m} âm lịch"),
            (Tongue::Vietnamese, true) => format!("{d}/{m} nhuận âm lịch"),
            (Tongue::Polish, false) => format!("księżycowy {d}/{m}"),
            (Tongue::Polish, true) => format!("księżycowy {d}/{m} przestępny"),
            (Tongue::English, false) => format!("lunar {d}/{m}"),
            (Tongue::English, true) => format!("lunar {d}/{m} leap"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on(y: i32, m: u8, d: u8) -> (i32, u8, u8, bool) {
        let l = Lunar::of(Date::new(y, m, d));
        (l.y, l.m, l.d, l.leap)
    }

    #[test]
    fn new_years() {
        // 1968, 1985 and 2007 are years in which Vietnam and China began the year on different days.
        let tet = [
            (1968, 1, 29),
            (1985, 1, 21),
            (2000, 2, 5),
            (2007, 2, 17),
            (2020, 1, 25),
            (2021, 2, 12),
            (2022, 2, 1),
            (2023, 1, 22),
            (2024, 2, 10),
            (2025, 1, 29),
            (2026, 2, 17),
            (2027, 2, 6),
            (2028, 1, 26),
            (2029, 2, 13),
            (2030, 2, 2),
        ];
        for (y, m, d) in tet {
            assert_eq!(on(y, m, d), (y, 1, 1, false));
            let eve = Lunar::of(Date::new(y, m, d).add(-1));
            assert_eq!((eve.y, eve.m), (y - 1, 12));
        }
    }

    #[test]
    fn leap_months() {
        let found = |y| (0..366).map(|i| Lunar::of(Date::new(y, 1, 1).add(i))).find(|l| l.leap && l.y == y).map(|l| l.m);
        assert_eq!([2017, 2020, 2023, 2025, 2028, 2031, 2033, 2036].map(found), [6, 4, 2, 6, 5, 3, 11, 6].map(Some));
        assert_eq!([2024, 2026, 2027].map(found), [None; 3]);
    }

    #[test]
    fn days_follow_each_other() {
        let mut last = Lunar::of(Date::new(1900, 1, 1));
        for z in Date::new(1900, 1, 2).days()..Date::new(2100, 1, 1).days() {
            let l = Lunar::of(Date::from_days(z));
            if l.d == 1 {
                assert!(last.d == 29 || last.d == 30, "{last:?} {l:?}");
                assert!(if l.leap { l.m == last.m } else { l.m == last.m % 12 + 1 }, "{last:?} {l:?}");
                assert_eq!(l.y, last.y + (l.m == 1 && !l.leap) as i32, "{last:?} {l:?}");
            } else {
                assert_eq!(l, Lunar { d: last.d + 1, ..last });
            }
            last = l;
        }
    }

    #[test]
    fn names() {
        let l = Lunar::of(Date::new(2026, 12, 28));
        assert_eq!((l.d, l.m, l.year().as_str(), l.small().as_str(), l.marked()), (20, 11, "Bính Ngọ", "20", false));
        let l = Lunar::of(Date::new(2024, 2, 10));
        assert_eq!((l.year().as_str(), l.small().as_str(), l.marked()), ("Giáp Thìn", "1/1", true));
    }
}
