//! When to speak up about something in the agenda: ten minutes before, and as it begins.

/// How long before the start the first word comes.
pub const AHEAD: i64 = 10 * 60;
/// A start slept through is still worth telling this long after.
pub const LATE: i64 = 15 * 60;
/// A clock put back further than this is a new clock, not summer time ending.
const PUT_BACK: i64 = 2 * 3600;

/// One thing to say: which of the starts, and whether it is still ahead.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Due {
    pub at: usize,
    pub soon: bool,
}

/// What has become due after `last` and up to `now`. All times are local seconds.
pub fn due(now: i64, last: i64, starts: &[i64]) -> Vec<Due> {
    let passed = |moment: i64| last < moment && moment <= now;
    let one = |(at, &start): (usize, &i64)| {
        if passed(start) && now - start <= LATE {
            Some(Due { at, soon: false })
        } else {
            (passed(start - AHEAD) && now < start).then_some(Due { at, soon: true })
        }
    };
    starts.iter().enumerate().filter_map(one).collect()
}

/// Remembers how far it has looked, so that no moment counts twice.
#[derive(Debug, Default)]
pub struct Watch(Option<i64>);

impl Watch {
    /// The first look only notes the time.
    pub fn look(&mut self, now: i64, starts: &[i64]) -> Vec<Due> {
        let last = self.0.unwrap_or(now);
        self.0 = Some(if now < last - PUT_BACK { now } else { last.max(now) });
        due(now, last, starts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const T: i64 = 15 * 3600;
    const SOON: Due = Due { at: 0, soon: true };
    const NOW: Due = Due { at: 0, soon: false };

    #[test]
    fn ten_minutes_before_and_at_the_start() {
        let mut w = Watch::default();
        assert!(w.look(T - 660, &[T]).is_empty());
        assert_eq!(w.look(T - 600, &[T]), [SOON]);
        assert!(w.look(T - 600, &[T]).is_empty() && w.look(T - 540, &[T]).is_empty());
        assert_eq!(w.look(T, &[T]), [NOW]);
        assert!(w.look(T + 60, &[T]).is_empty());
    }
    #[test]
    fn nothing_from_before_the_first_look() {
        for now in [T - 600, T, T + 60] {
            assert!(Watch::default().look(now, &[T]).is_empty());
        }
    }
    #[test]
    fn after_sleep() {
        let slept = T - 3600;
        assert_eq!(due(T - 120, slept, &[T]), [SOON]);
        assert_eq!(due(T, slept, &[T]), [NOW]);
        assert_eq!(due(T + LATE, slept, &[T]), [NOW]);
        assert!(due(T + LATE + 1, slept, &[T]).is_empty());
    }
    #[test]
    fn added_at_short_notice() {
        let mut w = Watch::default();
        w.look(T - 300, &[]);
        assert!(w.look(T - 240, &[T]).is_empty(), "its ten minutes had passed before it was there");
        assert_eq!(w.look(T, &[T]), [NOW]);
    }
    #[test]
    fn the_clock_put_back() {
        let mut w = Watch::default();
        w.look(T - 60, &[T]);
        assert_eq!(w.look(T, &[T]), [NOW]);
        assert!(w.look(T - 3600, &[T]).is_empty() && w.look(T, &[T]).is_empty(), "the hour that comes twice");
        w.look(T - 86400, &[T]);
        assert_eq!(w.look(T - 600, &[T]), [SOON], "set back by a day");
    }
}
