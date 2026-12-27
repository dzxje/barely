//! Screen timeout, sleep timeout, and lid close action in the active power plan.
use windows::core::GUID;
use windows::Win32::Foundation::{LocalFree, ERROR_SUCCESS, HLOCAL};
use windows::Win32::System::Power::{
    IsPwrHibernateAllowed, PowerGetActiveScheme, PowerReadACValueIndex, PowerReadDCValueIndex, PowerSetActiveScheme, PowerWriteACValueIndex, PowerWriteDCValueIndex, SetThreadExecutionState,
    ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Habit {
    Screen,
    Sleep,
    Lid,
}

const VIDEO: GUID = GUID::from_u128(0x7516b95f_f776_4464_8c53_06167f40cc99);
const SCREEN_OFF: GUID = GUID::from_u128(0x3c0bc021_c8a8_4e07_a973_6b14cbcb2b7e);
const SLEEP: GUID = GUID::from_u128(0x238c9fa8_0aad_41ed_83f4_97be242c8f20);
const SLEEP_AFTER: GUID = GUID::from_u128(0x29f6c1db_86da_48c5_9fdb_f2b67b1f44da);
const BUTTONS: GUID = GUID::from_u128(0x4f971e89_eebd_4455_a8de_9e59040e7347);
const LID_CLOSE: GUID = GUID::from_u128(0x5ca83367_6e45_459f_a27b_476b1d01c936);

const HIBERNATE: u32 = 2;

/// Keep the screen on and the computer awake, or leave both to Windows again. Holds as long as the calling thread lives.
pub fn stay_awake(on: bool) -> bool {
    let what = if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED } else { ES_CONTINUOUS };
    unsafe { SetThreadExecutionState(what).0 != 0 }
}

fn guids(h: Habit) -> (GUID, GUID) {
    match h {
        Habit::Screen => (VIDEO, SCREEN_OFF),
        Habit::Sleep => (SLEEP, SLEEP_AFTER),
        Habit::Lid => (BUTTONS, LID_CLOSE),
    }
}

fn active_scheme() -> Option<GUID> {
    let mut p = std::ptr::null_mut();
    let ok = unsafe { PowerGetActiveScheme(None, &mut p).is_ok() && !p.is_null() };
    if !ok {
        return None;
    }
    let g = unsafe { *p };
    unsafe {
        let _ = LocalFree(Some(HLOCAL(p as _)));
    }
    Some(g)
}

/// Read the active power plan value for `h` on AC (`plugged = true`) or battery.
/// Screen and Sleep are in seconds (`0` means never).
/// Lid is `0` do nothing, `1` sleep, `2` hibernate, `3` shut down.
pub fn read(h: Habit, plugged: bool) -> Option<u32> {
    let scheme = active_scheme()?;
    let (sub, setting) = guids(h);
    let mut value = 0u32;
    let ok = if plugged {
        unsafe { PowerReadACValueIndex(None, Some(&scheme), Some(&sub), Some(&setting), &mut value) == ERROR_SUCCESS }
    } else {
        unsafe { PowerReadDCValueIndex(None, Some(&scheme), Some(&sub), Some(&setting), &mut value) == 0 }
    };
    ok.then_some(value)
}

/// Write a new value for `h` in the active power plan and re-apply the plan so it takes effect at once.
pub fn write(h: Habit, plugged: bool, value: u32) -> bool {
    let Some(scheme) = active_scheme() else { return false };
    let (sub, setting) = guids(h);
    let ok = if plugged {
        unsafe { PowerWriteACValueIndex(None, &scheme, Some(&sub), Some(&setting), value) == ERROR_SUCCESS }
    } else {
        unsafe { PowerWriteDCValueIndex(None, &scheme, Some(&sub), Some(&setting), value) == 0 }
    };
    ok && unsafe { PowerSetActiveScheme(None, Some(&scheme)) == ERROR_SUCCESS }
}

/// Timeout choices in seconds: 1, 2, 3, 5, 10, 15, 20, 30, 45, 60, 120 minutes, then `0` for never.
pub const STEPS: [u32; 12] = [60, 120, 180, 300, 600, 900, 1200, 1800, 2700, 3600, 7200, 0];

/// Move `value` to the next entry in `STEPS` up or down, staying at the ends.
/// A value between two entries moves to the nearest one in that direction; `0` is the longest entry.
pub fn step(value: u32, up: bool) -> u32 {
    let timed = &STEPS[..STEPS.len() - 1];
    if up {
        if value == 0 {
            return 0;
        }
        timed.iter().copied().find(|&s| s > value).unwrap_or(0)
    } else {
        if value == 0 {
            return timed[timed.len() - 1];
        }
        timed.iter().copied().rev().find(|&s| s < value).unwrap_or(STEPS[0])
    }
}

/// The next or the previous thing closing the lid can do, staying at the ends.
pub fn lid(value: u32, up: bool) -> u32 {
    let next = |v: u32| if up { (v + 1).min(3) } else { v.saturating_sub(1) };
    let v = next(value.min(3));
    // Many computers cannot hibernate; Windows does not offer it there either.
    if v == HIBERNATE && !unsafe { IsPwrHibernateAllowed() } {
        next(v)
    } else {
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_lid_stays_at_the_ends() {
        assert_eq!((lid(3, true), lid(0, false), lid(0, true), lid(9, true)), (3, 0, 1, 3));
    }

    #[test]
    fn step_walks_in_order_and_stays_at_ends() {
        assert_eq!(step(60, false), 60);
        assert_eq!(step(60, true), 120);
        assert_eq!(step(120, false), 60);
        assert_eq!(step(7200, true), 0);
        assert_eq!(step(0, true), 0);
        assert_eq!(step(0, false), 7200);
    }

    #[test]
    fn step_snaps_between_entries() {
        assert_eq!(step(30, true), 60);
        assert_eq!(step(30, false), 60);
        assert_eq!(step(90, true), 120);
        assert_eq!(step(90, false), 60);
        assert_eq!(step(9000, true), 0);
        assert_eq!(step(9000, false), 7200);
    }
}
