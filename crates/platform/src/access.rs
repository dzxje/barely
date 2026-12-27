//! The accessibility aids of Windows, for quick settings.
//!
//! Sticky keys, contrast themes and animation effects have a documented interface. The four programs are started from
//! System32 and closed with the shortcut Windows itself has for each: they run above us, so we cannot close them
//! ourselves. Colour filters are written down the way Windows does it and `atbroker` is asked to apply them.
//! Mono audio is not offered: writing the value does not reach the running audio service without restarting it,
//! and the call that does is not published.
use crate::util::{self, reg_set_u32, reg_u32};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aid {
    Magnifier,
    Narrator,
    Keyboard,
    Captions,
    Filter,
    Contrast,
    Sticky,
    Mono,
    Animations,
}

const ALL: [Aid; 9] = [Aid::Magnifier, Aid::Narrator, Aid::Keyboard, Aid::Captions, Aid::Filter, Aid::Contrast, Aid::Sticky, Aid::Mono, Aid::Animations];
const FILTERS: &str = r"Software\Microsoft\ColorFiltering";
/// The mark `keys.rs` puts on its own input, so that its hook lets ours pass untouched.
const OURS: usize = 0x534d_4f4f;
/// How long a program gets to appear or to leave.
const PATIENCE: Duration = Duration::from_millis(1500);

/// An aid that is a program: its file in System32, and the keys that end it.
fn program(a: Aid) -> Option<(&'static str, &'static [VIRTUAL_KEY])> {
    match a {
        Aid::Magnifier => Some(("Magnify.exe", &[VK_LWIN, VK_ESCAPE])),
        Aid::Narrator => Some(("Narrator.exe", &[VK_LWIN, VK_CONTROL, VK_RETURN])),
        Aid::Keyboard => Some(("osk.exe", &[VK_LWIN, VK_CONTROL, VK_O])),
        Aid::Captions => Some(("LiveCaptions.exe", &[VK_LWIN, VK_CONTROL, VK_L])),
        _ => None,
    }
}

fn system32(file: &str) -> Option<PathBuf> {
    let mut b = [0u16; 260];
    let n = unsafe { GetSystemDirectoryW(Some(&mut b)) } as usize;
    (n > 0 && n < b.len()).then(|| PathBuf::from(util::text(&b)).join(file))
}

fn there(file: &str) -> bool {
    system32(file).is_some_and(|p| p.is_file())
}

fn session_of(pid: u32) -> Option<u32> {
    let mut s = 0;
    unsafe { ProcessIdToSessionId(pid, &mut s) }.ok().map(|()| s)
}

/// The names of the programs running for whoever is signed in here. `None` if Windows would not list them.
fn running() -> Option<Vec<String>> {
    let here = session_of(unsafe { GetCurrentProcessId() });
    let mut out = vec![];
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snap, &mut e).is_ok();
        while more {
            let name = util::text(&e.szExeFile);
            // Somebody else who is signed in may have the same programs open.
            if wanted(&name) && session_of(e.th32ProcessID) == here {
                out.push(name);
            }
            more = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    Some(out)
}

fn wanted(name: &str) -> bool {
    ALL.iter().filter_map(|a| program(*a)).any(|(file, _)| file.eq_ignore_ascii_case(name))
}

fn among(names: &[String], file: &str) -> bool {
    names.iter().any(|n| n.eq_ignore_ascii_case(file))
}

fn sticky() -> Option<STICKYKEYS> {
    let n = size_of::<STICKYKEYS>() as u32;
    let mut s = STICKYKEYS { cbSize: n, ..Default::default() };
    unsafe { SystemParametersInfoW(SPI_GETSTICKYKEYS, n, Some(&mut s as *mut _ as _), Default::default()) }.ok()?;
    Some(s)
}

/// The contrast setting and a copy of its scheme name, ending in a zero.
fn contrast() -> Option<(HIGHCONTRASTW, Vec<u16>)> {
    let n = size_of::<HIGHCONTRASTW>() as u32;
    let mut h = HIGHCONTRASTW { cbSize: n, ..Default::default() };
    unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, n, Some(&mut h as *mut _ as _), Default::default()) }.ok()?;
    let mut name = if h.lpszDefaultScheme.is_null() { vec![] } else { unsafe { h.lpszDefaultScheme.as_wide() }.to_vec() };
    name.push(0);
    Some((h, name))
}

fn animations() -> Option<bool> {
    let mut on = windows::core::BOOL(0);
    unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut _ as _), Default::default()) }.ok()?;
    Some(on.as_bool())
}

/// Never written down means never switched on.
fn filtering() -> bool {
    reg_u32(HKEY_CURRENT_USER, FILTERS, "Active").is_some_and(|v| v != 0)
}

/// Whether one aid is on, given the programs that are running. `None`: this Windows has not got it, or it cannot be read.
fn state(a: Aid, names: Option<&[String]>) -> Option<bool> {
    if let Some((file, _)) = program(a) {
        return there(file).then(|| names.map(|n| among(n, file))).flatten();
    }
    match a {
        Aid::Filter => there("atbroker.exe").then(filtering),
        Aid::Contrast => contrast().map(|(h, _)| h.dwFlags.0 & HCF_HIGHCONTRASTON.0 != 0),
        Aid::Sticky => sticky().map(|s| s.dwFlags.0 & SKF_STICKYKEYSON.0 != 0),
        Aid::Animations => animations(),
        _ => None,
    }
}

/// The aids this Windows has and that can be read, in the order of [`Aid`], and whether each is on.
pub fn look() -> Vec<(Aid, bool)> {
    let names = running();
    ALL.iter().filter_map(|a| state(*a, names.as_deref()).map(|on| (*a, on))).collect()
}

/// Switches an aid; may take up to two seconds. True when it is as asked afterwards.
pub fn switch(a: Aid, on: bool) -> bool {
    // Most of the shortcuts turn things over, so two switches at once would undo each other.
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let names = running();
    match state(a, names.as_deref()) {
        None => false,
        Some(now) if now == on => true,
        Some(_) => match a {
            Aid::Filter => set_filter(on),
            Aid::Contrast => set_contrast(on),
            Aid::Sticky => set_sticky(on),
            Aid::Animations => set_animations(on),
            _ => program(a).is_some_and(|(file, end)| set_program(file, end, on)),
        },
    }
}

/// Waits until `done`, or gives up.
fn until(patience: Duration, mut done: impl FnMut() -> bool) -> bool {
    let start = Instant::now();
    loop {
        if done() {
            return true;
        }
        if start.elapsed() >= patience {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn set_program(file: &str, end: &[VIRTUAL_KEY], on: bool) -> bool {
    if on {
        // Through the shell: these ask for rights that only it can hand out.
        let started = system32(file).is_some_and(|p| util::open(&p.to_string_lossy()));
        if !started {
            return false;
        }
    } else {
        // A key still held from the click would make another shortcut of ours.
        if !until(Duration::from_millis(500), || !crate::keys::busy()) || !chord(end) {
            return false;
        }
    }
    // Windows says nothing when it drops input, for example because an administrator's window is in front.
    until(PATIENCE, || running().is_some_and(|n| among(&n, file) == on))
}

fn key(v: VIRTUAL_KEY, up: bool) -> INPUT {
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if v == VK_LWIN {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: v, dwFlags: flags, dwExtraInfo: OURS, ..Default::default() } } }
}

/// The order of a shortcut: all down, then up the other way round. True stands for a release.
fn strokes(keys: &[VIRTUAL_KEY]) -> Vec<(VIRTUAL_KEY, bool)> {
    keys.iter().map(|k| (*k, false)).chain(keys.iter().rev().map(|k| (*k, true))).collect()
}

fn chord(keys: &[VIRTUAL_KEY]) -> bool {
    let input: Vec<INPUT> = strokes(keys).into_iter().map(|(v, up)| key(v, up)).collect();
    unsafe { SendInput(&input, size_of::<INPUT>() as i32) as usize == input.len() }
}

/// Runs `apply` until what is written down is what was asked for. `atbroker` answers the colour filter shortcut, and it
/// is not known for certain whether it applies the value or turns it over; twice covers both.
fn settle(want: bool, mut apply: impl FnMut() -> bool, read: impl Fn() -> bool) -> bool {
    for _ in 0..2 {
        if !apply() {
            return false;
        }
        if read() == want {
            return true;
        }
    }
    false
}

fn atbroker() -> bool {
    let Some(path) = system32("atbroker.exe") else { return false };
    let Ok(mut child) = std::process::Command::new(path).args(["/colorfiltershortcut", "/resettransferkeys"]).spawn() else { return false };
    let ended = until(Duration::from_millis(600), || !matches!(child.try_wait(), Ok(None)));
    // What it asks Windows for arrives a little after it has gone.
    std::thread::sleep(Duration::from_millis(250));
    ended
}

fn set_filter(on: bool) -> bool {
    let write = |v: bool| reg_set_u32(HKEY_CURRENT_USER, FILTERS, "Active", v.into()).is_ok();
    let done = write(on) && settle(on, atbroker, filtering);
    if !done {
        // Or it would look switched without being so, and could not be tried again.
        write(!on);
    }
    done
}

fn with_bit(flags: u32, bit: u32, on: bool) -> u32 {
    if on {
        flags | bit
    } else {
        flags & !bit
    }
}

/// Keep the change after signing out, and tell every program.
const KEEP: SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS = SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(SPIF_UPDATEINIFILE.0 | SPIF_SENDCHANGE.0);

fn set_sticky(on: bool) -> bool {
    let Some(mut s) = sticky() else { return false };
    s.dwFlags = STICKYKEYS_FLAGS(with_bit(s.dwFlags.0, SKF_STICKYKEYSON.0, on));
    unsafe { SystemParametersInfoW(SPI_SETSTICKYKEYS, s.cbSize, Some(&mut s as *mut _ as _), KEEP) }.is_ok()
}

/// The scheme name that belongs to the contrast theme used last; black where that says nothing.
fn scheme(theme: &str) -> &'static str {
    let theme = theme.to_ascii_lowercase();
    match theme.rsplit('\\').next() {
        Some("hc1.theme") => "High Contrast #1",
        Some("hc2.theme") => "High Contrast #2",
        Some("hcwhite.theme") => "High Contrast White",
        _ => "High Contrast Black",
    }
}

fn set_contrast(on: bool) -> bool {
    let Some((mut h, mut name)) = contrast() else { return false };
    if on && name.len() == 1 {
        // Never used here: Windows has to be told which one.
        let last = util::reg_text(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Themes", "LastHighContrastTheme").unwrap_or_default();
        name = scheme(&last).encode_utf16().chain([0]).collect();
    }
    h.dwFlags = HIGHCONTRASTW_FLAGS(with_bit(h.dwFlags.0, HCF_HIGHCONTRASTON.0, on));
    h.lpszDefaultScheme = windows::core::PWSTR(name.as_mut_ptr());
    unsafe { SystemParametersInfoW(SPI_SETHIGHCONTRAST, h.cbSize, Some(&mut h as *mut _ as _), KEEP) }.is_ok()
}

fn set_animations(on: bool) -> bool {
    // Here the value itself goes where a pointer usually does.
    let value = on.then_some(std::ptr::without_provenance_mut(1));
    unsafe { SystemParametersInfoW(SPI_SETCLIENTAREAANIMATION, 0, value, KEEP) }.is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn our_mark_is_the_one_the_hook_knows() {
        assert!(include_str!("keys.rs").contains("const OURS: usize = 0x534d_4f4f;"));
        assert_eq!(OURS, 0x534d_4f4f);
    }
    #[test]
    fn shortcuts_are_let_go_in_reverse() {
        assert_eq!(strokes(&[VK_LWIN, VK_ESCAPE]), [(VK_LWIN, false), (VK_ESCAPE, false), (VK_ESCAPE, true), (VK_LWIN, true)]);
    }
    #[test]
    fn programs_are_known_by_name_in_any_case() {
        assert!(wanted("magnify.EXE") && wanted("Osk.exe") && !wanted("atbroker.exe"));
        assert!(among(&["NARRATOR.EXE".into()], "Narrator.exe"));
        assert!(!among(&[], "Narrator.exe"));
    }
    #[test]
    fn one_bit_changes_and_the_rest_stay() {
        assert_eq!(with_bit(510, 1, true), 511);
        assert_eq!(with_bit(511, 1, false), 510);
        assert_eq!(with_bit(126, 1, false), 126);
    }
    #[test]
    fn the_scheme_follows_the_last_theme() {
        assert_eq!(scheme(r"%SystemRoot%\resources\Ease of Access Themes\hcblack.theme"), "High Contrast Black");
        assert_eq!(scheme(r"C:\Windows\resources\Ease of Access Themes\HCWhite.theme"), "High Contrast White");
        assert_eq!(scheme(r"x\hc2.theme"), "High Contrast #2");
        assert_eq!(scheme(""), "High Contrast Black");
    }
    #[test]
    fn filters_settle_whether_they_are_applied_or_turned_over() {
        use std::cell::Cell;
        for turns_over in [false, true] {
            for want in [false, true] {
                let (value, runs) = (Cell::new(want), Cell::new(0));
                let apply = || {
                    value.set(value.get() != turns_over);
                    runs.set(runs.get() + 1);
                    true
                };
                assert!(settle(want, apply, || value.get()));
                assert_eq!(runs.get(), if turns_over { 2 } else { 1 });
            }
        }
        assert!(!settle(true, || false, || true), "nothing was run");
        assert!(!settle(true, || true, || false), "it never took");
    }
    /// Reads only.
    #[test]
    fn what_is_listed_is_in_order() {
        let seen: Vec<usize> = look().iter().map(|(a, _)| *a as usize).collect();
        assert!(seen.windows(2).all(|w| w[0] < w[1]));
        assert!(!look().iter().any(|(a, _)| *a == Aid::Mono));
    }
}
