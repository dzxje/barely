//! What Windows writes down about its night light: one note says whether it is on, another how warm and when. Both are in
//! Microsoft's Bond format (compact binary, version 1) inside an envelope with the time of the last change. Nobody has
//! published what is in them, so whatever does not look exactly as expected is left alone.

/// Kelvin.
pub const COOLEST: u16 = 6500;
pub const WARMEST: u16 = 1200;
/// What Windows takes as long as nobody has chosen.
pub const USUAL: u16 = 4000;

const HEAD: [u8; 4] = [0x43, 0x42, 1, 0];
const BEFORE: [u8; 6] = [0x0a, 2, 1, 0, 0x2a, 6];
const BETWEEN: [u8; 3] = [0x2a, 0x2b, 0x0e];
const AFTER: [u8; 3] = [0; 3];

/// Reads from the front of some bytes.
struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    fn byte(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }
    fn expect(&mut self, b: &[u8]) -> Option<()> {
        (self.take(b.len())? == b).then_some(())
    }
    /// Seven bits at a time, the lowest first.
    fn number(&mut self) -> Option<u64> {
        let mut v = 0u64;
        for i in 0..10 {
            let b = self.byte()?;
            v |= ((b & 0x7f) as u64).checked_shl(7 * i)?;
            if b & 0x80 == 0 {
                return Some(v);
            }
        }
        None
    }
    /// Pass over a value of a type. Structures may contain others.
    fn skip(&mut self, kind: u8, depth: u8) -> Option<()> {
        match kind {
            2 | 3 | 14 => drop(self.byte()?),
            4 | 5 | 6 | 15 | 16 | 17 => drop(self.number()?),
            7 => drop(self.take(4)?),
            8 => drop(self.take(8)?),
            9 => {
                let n = self.number()?;
                self.take(usize::try_from(n).ok()?)?;
            }
            10 if depth < 8 => while self.field(depth + 1)?.is_some() {},
            11 | 12 if depth < 8 => {
                let of = self.byte()?;
                for _ in 0..self.count()? {
                    self.skip(of, depth + 1)?;
                }
            }
            _ => return None,
        }
        Some(())
    }
    /// No list is longer than what is left.
    fn count(&mut self) -> Option<u64> {
        self.number().filter(|n| *n <= self.0.len() as u64)
    }
    /// The next field, with its number and all its bytes; `Some(None)` at the end of the structure.
    fn field(&mut self, depth: u8) -> Option<Option<(u16, &'a [u8])>> {
        let from = self.0;
        let b = self.byte()?;
        if b == 0 {
            return Some(None);
        }
        let id = match b >> 5 {
            6 => self.byte()? as u16,
            7 => u16::from_le_bytes([self.byte()?, self.byte()?]),
            n => n as u16,
        };
        self.skip(b & 0x1f, depth)?;
        Some(Some((id, &from[..from.len() - self.0.len()])))
    }
}
fn number(mut v: u64) -> Vec<u8> {
    let mut out = vec![];
    while v >= 0x80 {
        out.push(v as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
    out
}

/// A note, taken apart.
struct Note {
    /// When it was written, in Unix seconds.
    at: u64,
    fields: Vec<(u16, Vec<u8>)>,
}
impl Note {
    fn read(data: &[u8]) -> Option<Note> {
        let mut r = Reader(data);
        r.expect(&HEAD)?;
        r.expect(&BEFORE)?;
        let at = r.number()?;
        r.expect(&BETWEEN)?;
        let n = r.count()?;
        let mut inner = Reader(r.take(n as usize)?);
        r.expect(&AFTER)?;
        inner.expect(&HEAD)?;
        let mut fields: Vec<(u16, Vec<u8>)> = vec![];
        while let Some((id, b)) = inner.field(0)? {
            // Each once and in order, or it is something else.
            if fields.last().is_some_and(|f| f.0 >= id) {
                return None;
            }
            fields.push((id, b.to_vec()));
        }
        (r.0.is_empty() && inner.0.is_empty()).then_some(Note { at, fields })
    }
    /// Put a field in its place, or take it out.
    fn set(&mut self, id: u16, value: Option<Vec<u8>>) {
        self.fields.retain(|f| f.0 != id);
        if let Some(v) = value {
            let at = self.fields.iter().position(|f| f.0 > id).unwrap_or(self.fields.len());
            self.fields.insert(at, (id, v));
        }
    }
    /// The value of a field that starts with these bytes.
    fn get(&self, id: u16, head: &[u8]) -> Option<Reader<'_>> {
        self.fields.iter().find(|f| f.0 == id)?.1.strip_prefix(head).map(Reader)
    }
    /// Windows takes no notice of what is not newer than what it has seen.
    fn write(&self, now: i64) -> Vec<u8> {
        let at = self.at.saturating_add(2).max(now.max(0) as u64);
        let inner: Vec<u8> = HEAD.iter().chain(self.fields.iter().flat_map(|f| &f.1)).copied().chain([0]).collect();
        [&HEAD[..], &BEFORE, &number(at), &BETWEEN, &number(inner.len() as u64), &inner, &AFTER].concat()
    }
}

/// Whether it is on. `None`: this is not a note we understand.
pub fn is_on(state: &[u8]) -> Option<bool> {
    let n = Note::read(state)?;
    match n.fields.iter().find(|f| f.0 == 0) {
        None => Some(false),
        Some(f) => (f.1 == [0x10, 0]).then_some(true),
    }
}
/// The same note with the light on or off, by hand and just now.
pub fn switched(state: &[u8], on: bool, now: i64) -> Option<Vec<u8>> {
    is_on(state)?;
    let mut n = Note::read(state)?;
    n.set(0, on.then(|| vec![0x10, 0]));
    n.set(10, Some(vec![0xd0, 10, 2]));
    // Tenths of a millionth of a second since 1601.
    let since = (now.max(0) as u64 + 11_644_473_600) * 10_000_000;
    n.set(20, Some([&[0xc6, 20][..], &number(since)].concat()));
    Some(n.write(now))
}
/// How warm it is when it is on, in kelvin. `None`: this is not a note we understand.
pub fn warmth(settings: &[u8]) -> Option<u16> {
    let n = Note::read(settings)?;
    if !n.fields.iter().any(|f| f.0 == 40) {
        return Some(USUAL);
    }
    // Signed numbers are stored doubled, with the sign as the last bit.
    let v = n.get(40, &[0xcf, 40])?.number()?;
    (v & 1 == 0).then(|| u16::try_from(v / 2).ok())?.filter(|k| (1000..=10_000).contains(k))
}
/// The same note with another warmth. `moving`: somebody is still choosing, and wants to see it at once.
pub fn warmed(settings: &[u8], kelvin: u16, moving: bool, now: i64) -> Option<Vec<u8>> {
    warmth(settings)?;
    let mut n = Note::read(settings)?;
    let v = kelvin.clamp(WARMEST, COOLEST) as u64 * 2;
    n.set(40, Some([&[0xcf, 40][..], &number(v)].concat()));
    n.set(70, moving.then(|| vec![0xc2, 70, 1]));
    Some(n.write(now))
}

#[cfg(test)]
mod tests {
    use super::*;
    // As Windows 11 build 26300 had them.
    const OFF: [u8; 41] = [
        0x43, 0x42, 0x01, 0x00, 0x0a, 0x02, 0x01, 0x00, 0x2a, 0x06, 0xbe, 0xa1, 0xbe, 0xd9, 0x06, 0x2a, 0x2b, 0x0e, 0x13, 0x43, 0x42, 0x01, 0x00, 0xd0, 0x0a, 0x02, 0xc6, 0x14, 0xd2, 0xbf, 0xca, 0xdf,
        0x83, 0xa4, 0xe5, 0xee, 0x01, 0x00, 0x00, 0x00, 0x00,
    ];
    const SETTINGS: [u8; 43] = [
        0x43, 0x42, 0x01, 0x00, 0x0a, 0x02, 0x01, 0x00, 0x2a, 0x06, 0xf6, 0x9c, 0xb8, 0xd9, 0x06, 0x2a, 0x2b, 0x0e, 0x15, 0x43, 0x42, 0x01, 0x00, 0xca, 0x14, 0x0e, 0x15, 0x00, 0xca, 0x1e, 0x0e, 0x07,
        0x00, 0xca, 0x32, 0x00, 0xca, 0x3c, 0x00, 0x00, 0x00, 0x00, 0x00,
    ];
    const NOW: i64 = 1_798_279_432;

    #[test]
    fn on_and_off() {
        assert_eq!((is_on(&OFF), is_on(&SETTINGS), is_on(&[])), (Some(false), Some(false), None));
        let on = switched(&OFF, true, NOW).unwrap();
        assert_eq!((is_on(&on), on[18], &on[19..25]), (Some(true), 0x15, &[0x43, 0x42, 1, 0, 0x10, 0][..]));
        let off = switched(&on, false, NOW).unwrap();
        assert_eq!((is_on(&off), off[18], off.len()), (Some(false), 0x13, OFF.len()));
        // Apart from the two times it is what Windows wrote itself.
        assert_eq!((&off[..10], &off[15..28], &off[37..]), (&OFF[..10], &OFF[15..28], &OFF[37..]));
    }
    #[test]
    fn every_note_is_newer_than_the_last() {
        let at = |b: &[u8]| Note::read(b).unwrap().at as i64;
        let mut n = OFF.to_vec();
        for (now, then) in [(NOW, NOW), (NOW, NOW + 2), (NOW - 500, NOW + 4), (NOW + 60, NOW + 60)] {
            n = switched(&n, true, now).unwrap();
            assert_eq!(at(&n), then);
        }
    }
    #[test]
    fn switched_by_its_schedule() {
        // Then the field that says "by hand" is missing.
        let mut n = Note::read(&OFF).unwrap();
        n.set(10, None);
        let by_itself = n.write(NOW);
        assert_eq!((is_on(&by_itself), by_itself[18]), (Some(false), 0x10));
        let on = switched(&by_itself, true, NOW).unwrap();
        assert_eq!((is_on(&on), on[18]), (Some(true), 0x15));
    }
    #[test]
    fn warmer_and_cooler() {
        assert_eq!(warmth(&SETTINGS), Some(USUAL));
        let mut n = SETTINGS.to_vec();
        for (k, is) in [(2700, 2700), (3400, 3400), (1200, 1200), (6500, 6500), (100, WARMEST), (60_000, COOLEST)] {
            n = warmed(&n, k, false, NOW).unwrap();
            assert_eq!((warmth(&n), n.len()), (Some(is), SETTINGS.len() + 4));
        }
        let n = warmed(&SETTINGS, 2700, false, NOW).unwrap();
        // Between the hours and the times of the sun.
        assert_eq!(&n[33..39], &[0xcf, 0x28, 0x98, 0x2a, 0xca, 0x32]);
        let moving = warmed(&n, 2700, true, NOW).unwrap();
        assert_eq!(&moving[moving.len() - 7..], &[0xc2, 0x46, 1, 0, 0, 0, 0]);
        let still = warmed(&moving, 2700, false, NOW).unwrap();
        assert_eq!((still.len(), &still[15..]), (n.len(), &n[15..]));
    }
    #[test]
    fn anything_else_is_left_alone() {
        for whole in [&OFF[..], &SETTINGS] {
            for n in 0..whole.len() {
                assert_eq!((is_on(&whole[..n]), warmth(&whole[..n])), (None, None), "cut off at {n}");
            }
            assert_eq!(is_on(&[whole, &[0]].concat()), None);
            for i in 0..whole.len() {
                for b in 0..=255 {
                    let mut x = whole.to_vec();
                    x[i] = b;
                    // Whatever is written can be read again and says what was asked for.
                    if let Some(y) = switched(&x, true, NOW) {
                        assert_eq!(is_on(&y), Some(true));
                    }
                    if let Some(y) = warmed(&x, 3000, true, NOW) {
                        assert_eq!(warmth(&y), Some(3000));
                    }
                }
            }
        }
    }
}
