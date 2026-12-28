//! Everything written outside the data folder: starting with Windows, the installed copy, and
//! the connection to Claude Code. All of it belongs to the current user and can be undone.
use crate::win::{call, Call};
use smooth_core::i18n::tr;
use smooth_core::store::write_atomic;
use smooth_core::{APP, WAS};
use smooth_platform::{apps, taskbar, util};
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use windows::core::{Error, HSTRING};
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::Win32::UI::WindowsAndMessaging::*;

type Done = windows::core::Result<()>;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Task Manager's switch for it.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const PUBLISHER: &str = "dzxje";

/// Where an installed copy is. Its folder, its shortcut and its entry in *Installed apps* have the name of the program.
#[derive(Clone, Copy, PartialEq)]
struct Place(&'static str);
const HERE: Place = Place(APP);
/// Copies installed up to 0.6.0-vi.6. Updates leave them there; only `--install` moves them.
const BEFORE: Place = Place(WAS);
impl Place {
    fn home(self) -> PathBuf {
        folder("LOCALAPPDATA", "Programs").join(self.0)
    }
    fn program(self) -> PathBuf {
        self.home().join(self.0.to_lowercase() + ".exe")
    }
    fn shortcut(self) -> PathBuf {
        folder("APPDATA", r"Microsoft\Windows\Start Menu\Programs").join(format!("{}.lnk", self.0))
    }
    fn entry(self) -> String {
        format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{}", self.0)
    }
}

fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}
fn wrong(m: impl std::fmt::Display) -> Error {
    Error::new(E_FAIL, m.to_string())
}

/// Whoever switched it on under the earlier name still has it on.
pub fn autostart() -> bool {
    [APP, WAS].iter().any(|name| {
        let off = util::reg_bytes(HKEY_CURRENT_USER, APPROVED, name).is_some_and(|b| b.first().is_some_and(|b| b & 1 != 0));
        !off && util::reg_text(HKEY_CURRENT_USER, RUN, name).is_some()
    })
}
pub fn set_autostart(on: bool) -> Done {
    for name in [APP, WAS] {
        util::reg_delete(HKEY_CURRENT_USER, APPROVED, name);
        util::reg_delete(HKEY_CURRENT_USER, RUN, name);
    }
    if on {
        util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &format!("\"{}\"", exe().display()))
    } else {
        Ok(())
    }
}

fn folder(var: &str, rest: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(var).unwrap_or_default()).join(rest)
}

/// Ask the running copy to leave, and wait until these files are free.
fn stop(files: &[PathBuf]) -> Done {
    if let Some(pid) = call(Call::Quit) {
        crate::guard::ended(pid, Duration::from_secs(6));
    }
    let free = |f: &PathBuf| !f.exists() || std::fs::OpenOptions::new().write(true).open(f).is_ok();
    for _ in 0..60 {
        if files.iter().all(free) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(wrong(tr("Barely is still running")))
}
/// Take the shortcut and the entry of an installed copy out of Windows.
fn sign_off(place: Place) {
    let _ = std::fs::remove_file(place.shortcut());
    if place == BEFORE && !HERE.program().exists() {
        // The one it got with the new name.
        let _ = std::fs::remove_file(HERE.shortcut());
    }
    crate::update::clean_beside(&place.program());
    util::reg_delete_tree(HKEY_CURRENT_USER, &place.entry());
}
/// The last thing to do, because it may be this very program.
fn delete(place: Place) -> Done {
    let to = place.program();
    if exe() == to {
        // A running program cannot delete itself, so a command does it a moment later, when the guard has ended too:
        // this one file, and its folder if nothing else is in it.
        let line = format!("/C ping -n 8 127.0.0.1 >nul & del /q \"{}\" & rmdir \"{}\"", to.display(), place.home().display());
        Command::new("cmd.exe").raw_arg(line).current_dir(std::env::temp_dir()).creation_flags(CREATE_NO_WINDOW.0).spawn().map_err(wrong)?;
    } else {
        let _ = std::fs::remove_file(&to);
        let _ = std::fs::remove_dir(place.home());
    }
    Ok(())
}

/// Copy this program to the user's programs, with a shortcut and an entry in Installed apps.
pub fn install() -> Done {
    // Shortcuts are written by a COM object.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let (from, to) = (exe(), HERE.program());
    if from != to {
        stop(&[HERE.program(), BEFORE.program()].into_iter().filter(|f| *f != from).collect::<Vec<_>>())?;
        std::fs::create_dir_all(HERE.home()).map_err(wrong)?;
        std::fs::copy(&from, &to).map_err(wrong)?;
    }
    let path = to.to_string_lossy();
    apps::write_link(&HERE.shortcut(), &path, "", tr("A shell for Windows 11"))?;
    let size = to.metadata().map(|m| m.len() / 1024).unwrap_or(0) as u32;
    for (k, v) in [
        ("DisplayName", APP),
        ("DisplayVersion", env!("CARGO_PKG_VERSION")),
        ("Publisher", PUBLISHER),
        ("DisplayIcon", &path),
        ("InstallLocation", &HERE.home().to_string_lossy()),
        ("UninstallString", &format!("\"{path}\" --uninstall")),
    ] {
        util::reg_set_text(HKEY_CURRENT_USER, &HERE.entry(), k, v)?;
    }
    for (k, v) in [("EstimatedSize", size), ("NoModify", 1), ("NoRepair", 1)] {
        util::reg_set_u32(HKEY_CURRENT_USER, &HERE.entry(), k, v)?;
    }
    if from != to {
        // From now on Windows starts the installed copy, not the downloaded one or the one from before the new name.
        if autostart() || util::reg_text(HKEY_CURRENT_USER, RUN, APP).is_some() {
            util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &format!("\"{path}\""))?;
        }
        for key in [RUN, APPROVED] {
            util::reg_delete(HKEY_CURRENT_USER, key, WAS);
        }
        // The hooks of Claude Code follow by themselves when the new copy starts, its status line does not.
        let _ = claude_moved(&BEFORE.program(), &to);
        sign_off(BEFORE);
        delete(BEFORE)?;
        Command::new(&to).spawn().map_err(wrong)?;
    }
    Ok(())
}

/// After an update: *Installed apps* in Windows should show the version that is there now.
pub fn refresh() {
    let to = exe();
    let Some(place) = [HERE, BEFORE].into_iter().find(|p| p.program() == to) else { return };
    if util::reg_text(HKEY_CURRENT_USER, &place.entry(), "DisplayVersion").is_none() {
        return;
    }
    let size = to.metadata().map(|m| m.len() / 1024).unwrap_or(0) as u32;
    let _ = util::reg_set_text(HKEY_CURRENT_USER, &place.entry(), "DisplayVersion", env!("CARGO_PKG_VERSION"));
    let _ = util::reg_set_u32(HKEY_CURRENT_USER, &place.entry(), "EstimatedSize", size);
}
/// A copy installed before the new name shows it in Windows too. Only once the update has held: the copy before it, which takes over
/// again if not, would no longer find its own.
pub fn take_name() {
    let entry = BEFORE.entry();
    if exe() != BEFORE.program() || util::reg_text(HKEY_CURRENT_USER, &entry, "DisplayName").is_none_or(|n| n == APP) {
        return;
    }
    let _ = util::reg_set_text(HKEY_CURRENT_USER, &entry, "DisplayName", APP);
    let _ = util::reg_set_text(HKEY_CURRENT_USER, &entry, "Publisher", PUBLISHER);
    let _ = std::fs::rename(BEFORE.shortcut(), HERE.shortcut());
}

/// Undo all of it. Settings and lists are deleted only when the user says so.
pub fn uninstall() -> Done {
    let ask = |text: &str, kind| unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(APP), kind | MB_SETFOREGROUND) };
    if ask(tr("Remove Barely from this computer?"), MB_YESNO | MB_ICONQUESTION) != IDYES {
        return Ok(());
    }
    // One from before the new name, unless it is the original, whose versions have no `vi`.
    let ours = || util::reg_text(HKEY_CURRENT_USER, &BEFORE.entry(), "DisplayVersion").is_some_and(|v| v.contains("-vi."));
    let place = if exe() == BEFORE.program() || !HERE.program().exists() && ours() { BEFORE } else { HERE };
    call(Call::Quit);
    std::thread::sleep(Duration::from_millis(1500));
    taskbar::restore();
    let (line, hooks) = (claude_undo(), claude_hooks(false));
    if line.is_ok() && hooks.is_ok() {
        // Both were only there to give back what the settings of Claude Code were.
        for f in [earlier_line(), before_us(&claude_settings())] {
            let _ = std::fs::remove_file(f);
        }
    }
    set_autostart(false)?;
    sign_off(place);
    // A folder chosen by a variable may hold more than our files.
    let ours = util::var("HOME").is_none() && util::data_dir().exists();
    if ours && ask(tr("Delete your settings, notes and lists too?"), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) == IDYES {
        let _ = std::fs::remove_dir_all(util::data_dir());
    } else if ours {
        smooth_core::store::forget(&util::data_dir());
    }
    ask(tr("Barely has been removed."), MB_OK | MB_ICONINFORMATION);
    delete(place)
}

pub fn failed(e: &Error) {
    if util::var("TEST").is_some() {
        return eprintln!("{e}");
    }
    unsafe {
        MessageBoxW(None, &HSTRING::from(e.message()), &HSTRING::from(APP), MB_OK | MB_ICONERROR);
    }
}

// Claude Code tells its status line command how much of the limits is used. Being that command
// is the documented way to know, and needs no access to the user's account.

const FLAG: &str = "--claude-statusline";

fn claude_settings() -> PathBuf {
    std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(|| folder("USERPROFILE", ".claude")).join("settings.json")
}
/// How the settings of Claude Code were before Barely first changed them.
fn before_us(settings: &Path) -> PathBuf {
    // One made under the earlier name is from before that.
    let was = settings.with_extension("json.before-smooth");
    if was.exists() {
        was
    } else {
        settings.with_extension("json.before-barely")
    }
}
/// The status line the user had before, which keeps working.
fn earlier_line() -> PathBuf {
    util::data_dir().join("claude-line.txt")
}
fn read_settings() -> Result<serde_json::Map<String, serde_json::Value>, String> {
    let p = claude_settings();
    match std::fs::read_to_string(&p) {
        Ok(t) if t.trim().is_empty() => Ok(Default::default()),
        Ok(t) => match serde_json::from_str(t.trim_start_matches('\u{feff}')) {
            Ok(serde_json::Value::Object(m)) => Ok(m),
            // Better not to touch a file we do not understand.
            _ => Err(format!("{}: {}", tr("This file cannot be read"), p.display())),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
        Err(e) => Err(e.to_string()),
    }
}
fn write_settings(m: serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
    let text = serde_json::to_string_pretty(&serde_json::Value::Object(m)).map_err(|e| e.to_string())?;
    write_atomic(&claude_settings(), (text + "\n").as_bytes()).map_err(|e| e.to_string())
}
fn line_of(m: &serde_json::Map<String, serde_json::Value>) -> Option<&str> {
    m.get("statusLine")?.get("command")?.as_str()
}
/// Connected, and to a copy of Barely that is still there: whoever moves or deletes it can connect again.
pub fn claude_ready() -> bool {
    read_settings().is_ok_and(|m| line_of(&m).is_some_and(|l| l.contains(FLAG) && copy(l).is_none_or(|p| p.is_file())))
}
/// Which copy of Barely a status line runs. `None` if that is not plain to see: whoever has put a command of their own around it knows better.
fn copy(line: &str) -> Option<&Path> {
    let before = line.split_once(FLAG)?.0.trim();
    let p = before.strip_prefix('"').and_then(|p| p.strip_suffix('"')).unwrap_or(before);
    (Path::new(p).is_absolute() && !p.contains('"') && p.matches(':').count() == 1).then_some(Path::new(p))
}
/// The settings as they were before the first change.
fn keep_copy() -> Result<(), String> {
    let p = claude_settings();
    let copy = before_us(&p);
    if p.exists() && !copy.exists() {
        std::fs::copy(&p, &copy).map_err(|e| e.to_string())?;
    }
    Ok(())
}
/// This program, for whatever shell Claude Code uses.
fn own_path() -> String {
    shell_path(&exe())
}
/// Forward slashes work in all of them.
fn shell_path(p: &Path) -> String {
    let path = util::short_path(p).replace('\\', "/");
    if path.contains(' ') {
        format!("\"{path}\"")
    } else {
        path
    }
}
/// Called only when the user asks for it.
pub fn claude_setup() -> Result<(), String> {
    let mut m = read_settings()?;
    let p = claude_settings();
    if !p.parent().is_some_and(|d| d.is_dir()) {
        return Err(tr("Claude Code was not found on this computer").into());
    }
    match line_of(&m) {
        Some(c) if c.contains(FLAG) => {}
        Some(c) => write_atomic(&earlier_line(), c.as_bytes()).map_err(|e| e.to_string())?,
        None => {
            let _ = std::fs::remove_file(earlier_line());
        }
    }
    keep_copy()?;
    let path = own_path();
    let mut line = m.get("statusLine").and_then(|l| l.as_object()).cloned().unwrap_or_default();
    line.insert("type".into(), "command".into());
    line.insert("command".into(), format!("{path} {FLAG}").into());
    m.insert("statusLine".into(), line.into());
    write_settings(m)
}
/// A status line that ran this copy runs that one from now on.
fn claude_moved(from: &Path, to: &Path) -> Result<(), String> {
    let mut m = read_settings()?;
    let from = shell_path(from);
    let Some(line) = line_of(&m).filter(|l| l.contains(FLAG) && l.contains(&from)).map(|l| l.replace(&from, &shell_path(to))) else { return Ok(()) };
    m["statusLine"]["command"] = line.into();
    write_settings(m)
}
/// Give the user their own status line back, and forget what Claude Code told.
pub fn claude_undo() -> Result<(), String> {
    let _ = std::fs::remove_file(crate::jobs::claude_file());
    let mut m = read_settings()?;
    if !line_of(&m).is_some_and(|c| c.contains(FLAG)) {
        return Ok(());
    }
    match std::fs::read_to_string(earlier_line()) {
        Ok(c) => m["statusLine"]["command"] = c.into(),
        Err(_) => {
            m.shift_remove("statusLine");
        }
    }
    write_settings(m)
}

/// Let Claude Code tell what its sessions do, or no longer. Called only when the user asks for it.
pub fn claude_hooks(on: bool) -> Result<(), String> {
    use smooth_core::claude::{attach, attached, detach, FLAG};
    let mut m = read_settings()?;
    let was = m.clone();
    if on {
        if !claude_settings().parent().is_some_and(|d| d.is_dir()) {
            return Err(tr("Claude Code was not found on this computer").into());
        }
        if !attach(&mut m, &format!("{} {FLAG}", own_path())) {
            return Err(format!("{}: {}", tr("This file cannot be read"), claude_settings().display()));
        }
        if m == was {
            return Ok(());
        }
        keep_copy()?;
    } else if attached(&m) {
        detach(&mut m);
    } else {
        return Ok(());
    }
    write_settings(m)
}
/// The hook itself: pass on what matters, and never say a word, which would be taken for an answer.
pub fn claude_hook() {
    let mut json = String::new();
    let _ = std::io::stdin().read_to_string(&mut json);
    if let Some(mut t) = smooth_core::claude::hear(&json) {
        (t.window, t.unsure) = smooth_platform::kin::window(&t.project);
        crate::win::tell(&t);
    }
}

/// Windows would look in its own folder first and find the `bash` of its Linux subsystem there.
fn git_bash() -> Option<PathBuf> {
    let windows = std::env::var("SystemRoot").unwrap_or("C:\\Windows".into()).to_lowercase();
    let path = std::env::var_os("PATH")?;
    let told = std::env::var_os("CLAUDE_CODE_GIT_BASH_PATH").map(PathBuf::from);
    let found = std::env::split_paths(&path).filter(|d| {
        let d = d.to_string_lossy().to_lowercase();
        !d.starts_with(&windows) && !d.contains("windowsapps")
    });
    told.into_iter().chain(found.map(|d| d.join("bash.exe"))).find(|p| p.is_file())
}

/// The status line itself: remember the limits, then print what the user's own line prints.
pub fn claude_line() {
    let mut json = String::new();
    let _ = std::io::stdin().read_to_string(&mut json);
    let plan = smooth_core::usage::claude(&json, util::now());
    if plan.is_some() {
        let _ = write_atomic(&crate::jobs::claude_file(), json.as_bytes());
    }
    if let Ok(line) = std::fs::read_to_string(earlier_line()) {
        let bash = (std::env::var_os("MSYSTEM").is_some() || std::env::var_os("SHELL").is_some()).then(git_bash).flatten();
        let args = if bash.is_some() { &["-c"][..] } else { &["-NoProfile", "-Command"][..] };
        let mut c = Command::new(bash.unwrap_or("powershell.exe".into()));
        c.args(args).arg(line).stdin(Stdio::piped()).creation_flags(CREATE_NO_WINDOW.0);
        if let Ok(mut p) = c.spawn() {
            if let Some(mut i) = p.stdin.take() {
                let _ = i.write_all(json.as_bytes());
            }
            let _ = p.wait();
            return;
        }
    }
    let v: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
    let ai = smooth_core::config::Config::load(&crate::app::file("config.toml")).ai;
    let left = if ai.count == smooth_core::config::Count::Left { " left" } else { "" };
    let mut out = v.pointer("/model/display_name").and_then(|m| m.as_str()).unwrap_or("Claude").to_string();
    for w in plan.iter().flat_map(|p| &p.windows) {
        out += &format!(" · {} {:.0}%{left}", if w.length < 86400 { "5h" } else { "7d" }, ai.shown(w.used / 100.0) * 100.0);
    }
    println!("{out}");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hooks_come_and_go_and_leave_the_rest_alone() {
        let dir = std::env::temp_dir().join(format!("smooth-claude-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("CLAUDE_CONFIG_DIR", &dir);
        let file = dir.join("settings.json");
        let before = r#"{"model":"opus","hooks":{"Stop":[{"hooks":[{"type":"command","command":"echo hi"}]}]}}"#;
        std::fs::write(&file, before).unwrap();
        let read = |p: &Path| serde_json::from_str::<serde_json::Value>(&std::fs::read_to_string(p).unwrap()).unwrap();
        claude_hooks(true).unwrap();
        assert_eq!(read(&file)["hooks"]["Stop"].as_array().unwrap().len(), 2);
        assert!(read(&file)["hooks"]["PermissionRequest"][0]["hooks"][0]["command"].as_str().unwrap().ends_with(smooth_core::claude::FLAG));
        claude_hooks(false).unwrap();
        let first: serde_json::Value = serde_json::from_str(before).unwrap();
        assert_eq!((read(&file), read(&dir.join("settings.json.before-barely"))), (first.clone(), first));
        // A copy that moves takes a status line along that ran it, and leaves any other alone.
        let line = |c: &str| std::fs::write(&file, serde_json::json!({ "statusLine": { "type": "command", "command": c } }).to_string()).unwrap();
        let (old, new) = (Path::new(r"C:\P\Smooth\smooth.exe"), Path::new(r"C:\P\Barely\barely.exe"));
        for (was, now) in [("C:/P/Smooth/smooth.exe --claude-statusline", "C:/P/Barely/barely.exe --claude-statusline"), ("ccusage statusline", "ccusage statusline")] {
            line(was);
            claude_moved(old, new).unwrap();
            assert_eq!(read(&file)["statusLine"]["command"], now);
        }
        // A file nobody can read stays as it is.
        std::fs::write(&file, "{ nonsense").unwrap();
        assert!(claude_hooks(true).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "{ nonsense");
        std::env::remove_var("CLAUDE_CONFIG_DIR");
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn knows_which_copy_a_status_line_runs() {
        assert_eq!(copy("C:/Apps/barely.exe --claude-statusline"), Some(Path::new("C:/Apps/barely.exe")));
        assert_eq!(copy("\"C:/My Apps/barely.exe\" --claude-statusline"), Some(Path::new("C:/My Apps/barely.exe")));
        for own in [
            "bash -c 'C:/Apps/barely.exe --claude-statusline | head -1'",
            "& \"C:/Apps/barely.exe\" --claude-statusline",
            "C:/wrap.exe C:/Apps/barely.exe --claude-statusline",
            "~/barely.exe --claude-statusline",
            "ccusage statusline",
        ] {
            assert_eq!(copy(own), None, "{own}");
        }
    }
}
