<h1 align="center">Smooth, dzxje's edition</h1>
<p align="center">The taskbar, Start menu, Alt+Tab and quick settings of Windows 11, as a few islands of glass.</p>

![The home panel, quick settings, the system panel and the bar](docs/images/overview.png)

> [!IMPORTANT]
> This is a **personal, modified copy** of [fursonek/smooth](https://github.com/fursonek/smooth), based on version 0.5.0.
> It is not an official build, and the original author is not responsible for what was changed here.
> For the original, go to [the author's releases](https://github.com/fursonek/smooth/releases/latest). See [Sources and credits](#sources-and-credits).

- [What is different here](#what-is-different-here)
- [Install and run](#install-and-run)
- [Shortcuts](#shortcuts)
- [Calendars and AI limits](#calendars-and-ai-limits)
- [Privacy](#privacy)
- [Known limits](#known-limits)
- [The code](#the-code)
- [Sources and credits](#sources-and-credits)
- [Licence](#licence)

## What is different here

The foundation is the original: the bar of islands, the Start menu, Alt+Tab with live windows, quick settings, the stash, the music
player, iCal calendars, AI limits of Claude Code, Codex and T3 Code, the glass and the movement. This copy changes and adds:

| | |
|---|---|
| **Vietnamese** | The whole interface, next to English and Polish |
| **Islands** | Smaller, with a height, spacing and roundness you can set; processor, memory and disks share one island and one panel |
| **Search** | A more compact box after pressing the Windows key |
| **Calendars** | Also reads Notion databases, and reminds you before an event |
| **Casting** | A panel of its own to find and connect wireless displays |
| **Bluetooth** | Reconnect and pair devices right in the panel |
| **Microphone** | Mute every microphone with one button, and see which app is recording |
| **Keep awake** | No sleep for 30 minutes, 1 hour, 2 hours, or until you turn it off |
| **Night light, accessibility, power** | Set in panels of their own instead of Windows Settings |
| **Custom shortcuts** | Your own keys for 25 functions |
| **Claude Code and Antigravity** | Numbers that update themselves by asking Claude Code directly, limits of Antigravity as well, and an alert when a Claude Code session waits for you or is done |
| **Settings window** | Can be moved and minimised, and stays open when you click elsewhere |
| **Memory** | Gives back what panels needed about 15 seconds after they close: 39 MB instead of 62 MB afterwards, measured on two screens |
| **More** | Smoother Alt+Tab, a pictures tab in the clipboard list, a new logo, no automatic updates |

![Settings for the islands and for shortcuts](docs/images/settings.png)

## Install and run

You need **Windows 11, 64-bit (x64)**. Download `smooth.exe` from the [latest release](https://github.com/dzxje/smooth/releases/latest).
It is one file, and this tries it beside the Windows taskbar, taking only the Windows key and hiding nothing:

```powershell
.\smooth.exe --try
```

New to it? [Getting started](docs/GETTING-STARTED.md) goes through it step by step, including how to get your taskbar back.

| Command | What it does |
|---|---|
| `smooth.exe` | Runs for real, in place of the Windows taskbar |
| `smooth.exe --try` | Runs beside the taskbar |
| `smooth.exe --quit` | Quits |
| `smooth.exe --restore` | Brings the Windows taskbar back |
| `smooth.exe --install` | Copies it to your programs, with a shortcut |
| `smooth.exe --uninstall` | Removes that copy |

When Smooth quits or crashes, a tiny second process puts the Windows taskbar back. If it is still missing, run
`smooth.exe --restore`.

**To build it yourself**, install [Rust](https://rustup.rs) and the Visual Studio C++ build tools (*Desktop development with C++*), then
run `cargo build --release`. The program is then in `target\release`.

Settings and data live in `%LOCALAPPDATA%\Smooth`. You can edit `config.toml` there by hand.

## Shortcuts

| Keys | What they do |
|---|---|
| <kbd>Win</kbd>, <kbd>Win</kbd>+<kbd>S</kbd>, <kbd>Win</kbd>+<kbd>Q</kbd> | Start and search |
| <kbd>Win</kbd>+<kbd>1</kbd>…<kbd>9</kbd> | That app on the bar; with <kbd>Shift</kbd> a new window |
| <kbd>Win</kbd>+<kbd>A</kbd> | Quick settings |
| <kbd>Win</kbd>+<kbd>B</kbd> | Apps in the background |
| <kbd>Win</kbd>+<kbd>V</kbd> | What you copied |
| <kbd>Alt</kbd>+<kbd>Tab</kbd> | Switch windows; type to filter |

Under **Settings → Shortcuts** you can hand these back to Windows, or add your own: hold Ctrl, Alt, Shift or Windows together with
another key. Combinations that nearly every app needs, such as <kbd>Ctrl</kbd>+<kbd>C</kbd>, are refused.

## Calendars and AI limits

**Calendars** (Settings → Calendars): paste the iCal address of a calendar (in Google Calendar, the *secret address in iCal format*),
or enter a Notion integration token.

**AI limits** (Settings → AI limits): Smooth asks the `claude` and `agy` programs on your computer, and reads the numbers Codex and
T3 Code leave there. You can also add a JSON file or an `https://` address of your own:

```json
{
  "name": "Budget",
  "windows": [{ "label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200 }]
}
```

`used` is a percentage unless there is an `of`. `resets_at` is a date or Unix seconds, and `minutes` is how long the limit runs; both
may be left out.

## Privacy

Smooth has no account and sends no usage statistics. These parts use the network:

| Part | What is sent, and where |
|---|---|
| Weather | The place you search for and its coordinates, to Open-Meteo |
| GitHub activity | The user name you enter, to GitHub |
| Calendars | A request to each iCal address you add |
| Notion | Your token, to Notion; on your computer it is kept encrypted |
| AI limits | `claude` and `agy` ask Anthropic and Google themselves, with their own sign-in, which Smooth never reads. **This is on by default** if you have those programs; turn it off under Settings → AI limits |
| Limits of your own | A request to each `https://` address you add |

To notice when you reach a limit, Smooth also reads the end of the session logs of Claude Code and Codex. That stays on your computer,
as do the clipboard list, your to-dos and your screen time.

## Known limits

- So far it has run on one computer, with Windows 11 build 26300.
- Not tried: touch screens, input method editors (IME), ARM64, and games in exclusive full screen, including shortcuts in games.
- While a program that runs as administrator is in front, Windows handles the Windows key and Alt+Tab as usual.
- Night light and casting rely on parts of Windows that are not fully documented, so a Windows update may break them.
- The way Claude Code is asked for its limits is not in its official documentation, so it may stop working too.
- Virtual desktops and Win+Tab stay with Windows.

## The code

| Folder | What is in it |
|---|---|
| [`crates/motion`](crates/motion) | Springs for the movement |
| [`crates/shapes`](crates/shapes) | Colours and rectangles |
| [`crates/compose`](crates/compose) | Glass, shadows and text on the Windows compositor |
| [`crates/core`](crates/core) | Logic that never calls Windows, with unit tests |
| [`crates/platform`](crates/platform) | Sound, windows, network, notifications, taskbar |
| [`crates/shell`](crates/shell) | The program and its interface |

[docs/DESIGN.md](docs/DESIGN.md) explains how it works, and [CONTRIBUTING.md](CONTRIBUTING.md) how to change it. Both come from the
original, with additions for this copy.

## Sources and credits

**Smooth** was created by **[fursonek](https://github.com/fursonek)** and is developed with its contributors. The idea, the design and
most of the code here are theirs. If you like Smooth, please star and support [the original project](https://github.com/fursonek/smooth).

| | |
|---|---|
| Original project | <https://github.com/fursonek/smooth> |
| Based on | Version 0.5.0, commit [`54532c4`](https://github.com/fursonek/smooth/commit/54532c464760170e32c128003fa35e560bff170e) (25 December 2026) |
| Original licence | GNU GPL, version 3 |
| Modified by | [dzxje](https://github.com/dzxje), since 26 December 2026 |
| What was changed | [What is different here](#what-is-different-here); every line is in the git history |

The git history of the original is kept, so each change still carries the name of its author. These people had contributed code to the
original up to that commit, by their names in git:

> fursonek, Aaditya Singh, Abirbhav Rajkhowa, Arda Karataş, Daksh Rawat, desmonub, dlndaii, electr0, Jnyananjan Sarkar, juminai,
> MihCWats, nevzery, Omar A., Sakazux, Samuel M, SIVASAI, Swetank Pritam, tilltus, ulquiorra., uqruu8, Vinayak Raj, VitorAf0nso,
> W4L0KI, yanexx01, Yash Rawalkar, Yogesh, \_0xCAFEBABE\_, 紗Y

The current list: [Contributors](https://github.com/fursonek/smooth/graphs/contributors).

**Libraries:** [windows-rs](https://github.com/microsoft/windows-rs), [serde](https://github.com/serde-rs/serde),
[serde_json](https://github.com/serde-rs/json), [toml](https://github.com/toml-rs/toml) and
[winresource](https://github.com/BenjaminRi/winresource), all available under MIT, most of them also under Apache 2.0.

**Data:** weather by [Open-Meteo](https://open-meteo.com), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

**Tools:** the changes in this copy were written with Claude Code (Anthropic) and Antigravity (Google).

## Licence

This program is free software under the [GNU GPL, version 3](LICENSE), like the original, and comes without any warranty. You may use,
change and share it. If you share it, include the source, keep the credits, say what you changed, and keep this licence.

The original author also offers `motion`, `shapes` and `compose` under MIT or Apache 2.0, whichever you prefer; the texts are in their
folders.

Smooth is not affiliated with or endorsed by Microsoft. Windows is a trademark of Microsoft.
