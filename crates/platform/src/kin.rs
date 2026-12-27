//! Which window a program without one belongs to: that of whoever started it.
use crate::util::{hwnd, id};
use crate::wins::{is_shell, root_owner, Lister, Win};
use std::collections::HashMap;
use windows::Win32::Foundation::{CloseHandle, FILETIME};
use windows::Win32::System::Console::{AttachConsole, FreeConsole, GetConsoleWindow, ATTACH_PARENT_PROCESS};
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Threading::{GetCurrentProcessId, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

/// Every process and the one that started it.
fn parents() -> HashMap<u32, u32> {
    let mut out = HashMap::new();
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(s, &mut e).is_ok();
        while more {
            out.insert(e.th32ProcessID, e.th32ParentProcessID);
            more = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
    }
    out
}
/// When a process began.
fn born(pid: u32) -> Option<u64> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut t = [FILETIME::default(); 4];
        let [a, b, c, d] = &mut t;
        let ok = GetProcessTimes(p, a, b, c, d);
        let _ = CloseHandle(p);
        ok.ok()?;
        Some((t[0].dwHighDateTime as u64) << 32 | t[0].dwLowDateTime as u64)
    }
}
/// Up from `pid`, itself left out. A number is given again once its process is gone, so a parent has to be the older one.
fn line(pid: u32, parents: &HashMap<u32, u32>, born: impl Fn(u32) -> Option<u64>) -> Vec<u32> {
    let mut out = vec![];
    let (mut at, mut age) = (pid, born(pid));
    while let Some(&up) = parents.get(&at).filter(|p| **p != 0 && **p != pid && !out.contains(*p)) {
        let older = born(up);
        if matches!((older, age), (Some(o), Some(a)) if o > a) {
            break;
        }
        out.push(up);
        (at, age) = (up, older.or(age));
    }
    out
}
/// The window of the nearest one that has any; of several the one that names the project, or else the one on top.
/// Also whether that was a guess.
fn nearest(line: &[u32], wins: &[Win], project: &str) -> Option<(isize, bool)> {
    let of: Vec<&Win> = line.iter().map(|p| wins.iter().filter(|w| w.pid == *p).collect::<Vec<_>>()).find(|v| !v.is_empty())?;
    let named: Vec<_> = of.iter().filter(|w| !project.is_empty() && w.title.contains(project)).collect();
    Some((named.first().map_or(of[0], |w| w).hwnd, of.len() > 1 && named.len() != 1))
}

/// The window this process was started from, or 0, and whether that is a guess.
pub fn window(project: &str) -> (isize, bool) {
    let wins: Vec<Win> = Lister::default().list().into_iter().filter(|w| !is_shell(w.pid)).collect();
    if let Some(found) = nearest(&line(unsafe { GetCurrentProcessId() }, &parents(), born), &wins, project) {
        return found;
    }
    // A terminal that was handed the console is nobody's parent, but it owns the window of the console.
    unsafe {
        if AttachConsole(ATTACH_PARENT_PROCESS).is_err() {
            return (0, false);
        }
        let h = root_owner(id(GetConsoleWindow()));
        let _ = FreeConsole();
        if wins.iter().any(|w| hwnd(w.hwnd) == hwnd(h)) {
            (h, false)
        } else {
            (0, false)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn win(hwnd: isize, pid: u32) -> Win {
        Win { hwnd, title: "x".into(), aumid: String::new(), exe: String::new(), pid, minimized: false, monitor: 0 }
    }
    #[test]
    fn the_nearest_window_up_the_line() {
        let p = HashMap::from([(9, 8), (8, 7), (7, 3), (3, 0)]);
        let l = line(9, &p, |n| Some(n as u64));
        assert_eq!(l, [8, 7, 3]);
        let two = [win(30, 3), win(70, 7), Win { title: "smooth - Code".into(), ..win(71, 7) }, win(90, 9)];
        assert_eq!(nearest(&l, &two, "other"), Some((70, true)));
        assert_eq!(nearest(&l, &two, "smooth"), Some((71, false)));
        assert_eq!(nearest(&l, &two[..2], ""), Some((70, false)));
        assert_eq!(nearest(&l, &[win(50, 5)], ""), None);
    }
    #[test]
    fn a_number_used_again_is_no_parent() {
        let p = HashMap::from([(5, 8), (8, 1)]);
        assert!(line(5, &p, |n| Some(n as u64)).is_empty());
        // One that goes in circles.
        assert_eq!(line(5, &HashMap::from([(5, 4), (4, 5)]), |_| None), [4]);
    }
}
