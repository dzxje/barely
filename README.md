<h1 align="center">Barely</h1>
<p align="center">A calmer, better-looking replacement for the Windows 11 taskbar, with everything you reach for all day in one place.</p>
<p align="center">
  <a href="https://github.com/dzxje/smooth/releases/latest"><b>Download</b></a> ·
  <a href="https://dzxje.github.io/smooth/"><b>Try it on the web</b></a> ·
  <a href="docs/GETTING-STARTED.md"><b>Getting started</b></a> ·
  <a href="#what-it-can-do"><b>What it can do</b></a> ·
  <a href="#questions"><b>Questions</b></a>
</p>

![The home panel, quick settings, AI limits and the bar of Barely](docs/images/overview.png)

<p align="center"><sub>Taken on a real computer. App icons, the song, the clipboard and device names are covered.</sub></p>

> [!NOTE]
> Barely is a personal, modified copy of [Smooth by fursonek](https://github.com/fursonek/smooth), based on version 0.6.0. It is not an
> official build. The idea and most of the code are the original author's: see [Sources and credits](#sources-and-credits).
> Up to 0.6.0-vi.6 this copy was called Smooth too. [What that means if you have it](#questions).

## Why it exists

The Windows taskbar gets the job done, but it takes a strip of the screen for a row of icons, and nearly everything else sits behind another
window: sound in one place, Bluetooth in another, the calendar in a third. Barely was made for four reasons:

- **The taskbar is in the way.** Barely puts a few small islands of glass in its place and leaves the rest of the screen alone.
- **Everything should be one click away.** Music, calendar, to-dos, clipboard, microphone and wireless displays, without opening five windows.
- **AI has limits.** If you work with Claude, or with Gemini in Antigravity, you see how much is left before it runs out, and Barely
  can tell you when Claude Code needs you.
- **It should speak Vietnamese first.** Everything in this copy is in Vietnamese, with the lunar calendar and dates typed the Vietnamese way.

## Is it for you?

| It fits if you… | Better not if you… |
|---|---|
| want a cleaner desktop and like to arrange it your way | need something finished and supported by a company |
| often change sound, Wi-Fi, Bluetooth or the microphone | use Windows 10, or a PC with an ARM processor |
| use Claude Code or Antigravity and keep an eye on limits | expect it to save memory: the Windows taskbar keeps running, hidden |
| want your taskbar and its panels in Vietnamese | need software signed by a known publisher at work |

## What it can do

### One bar instead of the taskbar

Your apps, the time, music and signs for Wi-Fi, sound and battery, each in an island of its own. Drag them into the order you like, set their
height, spacing and roundness, and choose whether the bar is on every screen and whether it hides by itself.

*What you gain:* the same things as before, in less space.

### A pill that tells you what matters now

The pill in the middle shows the song that is playing, a running timer, the next event, a new message or a login code to copy. A click turns
it into the **home panel**: player, timer and focus mode, the last things you copied, to-dos, notifications and calendar, with the lunar date
below every day.

*What you gain:* one look instead of four apps.

### Quick settings that go further

Wi-Fi, Bluetooth, sound, a volume for each app, brightness of every screen, and buttons for the rest:

| Button | What it does for you |
|---|---|
| **Mute mic** | Turns off every microphone at once, and the bar shows which app is recording |
| **Keep awake** | The computer does not fall asleep for 30 minutes, 1 hour or 2 hours or, while plugged in, until you say so |
| **Cast** | Finds wireless displays and connects to them |
| **Night light** | Warmer colours in the evening, with a slider for how warm |
| **Focus** and **Quiet** | A timer for work, and silence from notifications |
| **Accessibility** | Magnifier, captions, contrast and more, without searching the settings of Windows |

![Keep awake, accessibility and power, each in a panel of its own](docs/images/panels.png)

### Search that stays out of the way

Press <kbd>Win</kbd> and type: apps, files, settings, sums or the web. Only a small box opens, not half the screen.

### Everything you copied

<kbd>Win</kbd>+<kbd>V</kbd> lists texts, links, files and pictures, with pictures you can actually see. Type to find one,
<kbd>Enter</kbd> to paste it.

### Your calendars, and a reminder

Google Calendar and others through their iCal address, or a Notion database. The home panel shows the day, and the pill reminds you before
something starts.

### AI limits at a glance

How much of your Claude, Codex and Antigravity plans (which include Gemini) is left, when it starts over, and whether it will last. If you
use Claude Code, switch on its alerts under *Settings → Notifications*: Barely then tells you when a session waits for your answer or is
done, and a click brings you to its window. This adds a few lines to the settings of Claude Code, which switching it off removes.

### Your projects and pull requests

The GitHub panel lists the projects on this PC that are kept with Git: the branch, what changed, what waits to be pushed or pulled. With
[GitHub CLI](https://cli.github.com) it also lists your pull requests and those that wait for your review, and the bar counts the ones that
need you. A click opens the folder or the page. Barely only looks; it never commits, pushes or pulls.

### Shortcuts of your own

Give 25 functions the keys you like, for example <kbd>Ctrl</kbd>+<kbd>M</kbd> to mute the microphone from any window.

![Settings for the islands and for shortcuts](docs/images/settings.png)

## Get it in two minutes

You need **Windows 11, 64-bit**. No installation and no administrator rights.

1. Download `barely.exe` from the [latest release](https://github.com/dzxje/smooth/releases/latest).
2. Open a terminal in its folder and try it **beside** your taskbar. Nothing is hidden, and only the Windows key is taken:

   ```powershell
   .\barely.exe --try
   ```

3. Not for you? `.\barely.exe --quit` ends it. Like it? `.\barely.exe --install` copies it to your programs, adds it to the Start menu, and
   starts it for real, in place of the Windows taskbar.

It starts in Vietnamese; the language, one of 16, is under *Settings → General*. [Getting started](docs/GETTING-STARTED.md) shows every step, also
what to do when Windows warns about the file.

| Command | What it does |
|---|---|
| `barely.exe` | Runs for real, in place of the Windows taskbar |
| `barely.exe --try` | Runs beside the taskbar |
| `barely.exe --quit` | Quits |
| `barely.exe --restore` | Brings the Windows taskbar back |
| `barely.exe --install` | Copies it to your programs, with a shortcut |
| `barely.exe --uninstall` | Removes that copy |

## Shortcuts

| Keys | What they do |
|---|---|
| <kbd>Win</kbd>, <kbd>Ctrl</kbd>+<kbd>Esc</kbd>, <kbd>Win</kbd>+<kbd>S</kbd>, <kbd>Win</kbd>+<kbd>Q</kbd> | Start and search |
| <kbd>Win</kbd>+<kbd>1</kbd>…<kbd>9</kbd> | That app on the bar; with <kbd>Shift</kbd> a new window |
| <kbd>Win</kbd>+<kbd>A</kbd> | Quick settings |
| <kbd>Win</kbd>+<kbd>N</kbd> | Notifications |
| <kbd>Win</kbd>+<kbd>Ctrl</kbd>+<kbd>V</kbd> | Volume of each app, and where the sound goes |
| <kbd>Win</kbd>+<kbd>B</kbd> | Apps in the background |
| <kbd>Win</kbd>+<kbd>V</kbd> | What you copied |
| <kbd>Alt</kbd>+<kbd>Tab</kbd> | Switch windows; type to filter |

Under **Settings → Shortcuts** you can hand these back to Windows, or add your own: hold Ctrl, Alt, Shift or Windows together with
another key. Combinations that nearly every app needs, such as <kbd>Ctrl</kbd>+<kbd>C</kbd>, are refused.

## Questions

**Can I lose my taskbar?** It is only hidden. When Barely quits or crashes, a second, tiny program brings it back. If it is ever still
missing, run `barely.exe --restore`.

**Does it slow the computer down?** On a laptop with two screens it used about 39 MB of memory a minute after its panels were closed, and
about 3 % of one processor core. That comes on top of the Windows taskbar, which keeps running.

**Why does Windows warn me?** The program is not signed, as a certificate costs money. The source is all here, and each release shows the
SHA-256 of its file and, from 0.6.0-vi.5 on, proves that GitHub built it from this code (`gh attestation verify barely.exe -R dzxje/smooth`).

**Does it update itself?** Yes, from 0.5.0-vi.3 on. It asks GitHub a few times a day, checks what it downloads, and puts it in place while you
are away from the computer. If the new version does not start, the old one comes back. You can switch this off under *Settings → About*.
Older copies have to be replaced by hand once.

**I have it as Smooth. What now?** Nothing. It updates itself to Barely and keeps your settings, lists, shortcuts and calendars. They stay in
`%LOCALAPPDATA%\Smooth`, and an installed copy stays in its folder; only the name you see changes. If you want the folder of the program to have
the new name too, download `barely.exe` once and run `.\barely.exe --install`: it takes the place of the old copy.

**How do I remove it?** Under *Installed apps* in Windows, or with `barely.exe --uninstall`. If you never installed it, run
`.\barely.exe --uninstall` all the same, which also undoes starting with Windows and the link to Claude Code, then delete the file.

## Calendars and AI limits

**Calendars** (Settings → Calendars): paste the iCal address of a calendar (in Google Calendar, the *secret address in iCal format*),
or enter a Notion integration token.

**AI limits** (Settings → AI limits): Barely asks the `claude` and `agy` programs on your computer, and reads the numbers the Claude
app, Codex and T3 Code leave there. You can also add a JSON file or an `https://` address of your own:

```json
{
  "name": "Budget",
  "windows": [{ "label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200 }]
}
```

`used` is a percentage unless there is an `of`. `resets_at` is a date or Unix seconds, and `minutes` is how long the limit runs; both
may be left out.

## Privacy

Barely has no account and sends no usage statistics. These parts use the network:

| Part | What is sent, and where |
|---|---|
| Weather | The place you search for and its coordinates, to Open-Meteo |
| GitHub activity | The user name you enter, to GitHub |
| Pull requests | A question about yours, sent to GitHub by `gh` with your own sign-in |
| Calendars | A request to each iCal address you add |
| Notion | Your token, to Notion; on your computer it is kept encrypted |
| AI limits | `claude` and `agy` ask Anthropic and Google themselves, with their own sign-in, which Barely never reads. **This is on by default** if you have those programs; turn it off under Settings → AI limits |
| Limits of your own | A request to each `https://` address you add |

To notice when you reach a limit, Barely also reads the end of the session logs of Claude Code and Codex, and their beginning to find the
folders of your projects (Claude Code only). That stays on your computer, as do the clipboard list, your to-dos and your screen time.

Login codes from notifications are never written to the disk unless you pin one, and are gone when Barely closes. A code you copy that no
notification brought is kept like any other text, if Barely remembers what you copy.

Calendar addresses and the clipboard list are kept on your computer without encryption, in `%LOCALAPPDATA%\Barely`, or in
`%LOCALAPPDATA%\Smooth` if you had it under that name. Do not share that folder: a secret calendar address lets anyone who has it read the
calendar.

## Known limits

- So far it has run on one computer, with Windows 11 build 26300.
- Not tried: touch screens, input method editors (IME), ARM64, and games in exclusive full screen, including shortcuts in games.
- While a program that runs as administrator is in front, Windows handles the Windows key and Alt+Tab as usual.
- Night light and casting rely on parts of Windows that are not fully documented, so a Windows update may break them.
- The way Claude Code is asked for its limits is not in its official documentation, so it may stop working too.
- Virtual desktops and Win+Tab stay with Windows.

## What differs from the original

Already in the original: the bar of islands, the pill, Start, Alt+Tab with live windows, quick settings, the clipboard list, the player, iCal
calendars, AI limits read from Claude, Codex and T3 Code, 16 languages, the glass and the movement.

Changed or added here: the name; Vietnamese first, with events typed in Vietnamese; the Vietnamese lunar calendar; smaller islands with their own height, spacing and roundness, and one island for processor, memory and
disks; a more compact search; Notion calendars and reminders; panels for casting, Bluetooth pairing, night light and accessibility; screen,
sleep and lid settings in the power panel; the microphone switch; keep awake; shortcuts of your own; limits of Antigravity and self-updating ones of Claude Code, with alerts; settings that
can be moved and minimised; less memory after panels close; a new logo; updates that install themselves.

## For developers

Written in Rust, drawn by the compositor of Windows itself, with no browser engine inside. To build it, install
[Rust](https://rustup.rs) and the Visual Studio C++ build tools (*Desktop development with C++*), then run `cargo build --release`. Settings
and data live in `%LOCALAPPDATA%\Barely` (or `Smooth`, for whoever had it before), and `config.toml` there can be edited by hand.

| Folder | What is in it |
|---|---|
| [`crates/motion`](crates/motion) | Springs for the movement |
| [`crates/shapes`](crates/shapes) | Colours and rectangles |
| [`crates/compose`](crates/compose) | Glass, shadows and text on the Windows compositor |
| [`crates/core`](crates/core) | Logic that never calls Windows, with unit tests |
| [`crates/platform`](crates/platform) | Sound, windows, network, notifications, taskbar |
| [`crates/shell`](crates/shell) | The program and its interface |

The libraries keep the names of the original, such as `smooth-core`, so that its changes can still be merged.
[docs/DESIGN.md](docs/DESIGN.md) explains how it works, and [CONTRIBUTING.md](CONTRIBUTING.md) how to change it. Both come from the
original, with additions for this copy.

## Sources and credits

Barely is made from **Smooth**, which was created by **[fursonek](https://github.com/fursonek)** and is developed with its contributors. The
idea, the design and most of the code here are theirs. If you like Barely, please star and support
[the original project](https://github.com/fursonek/smooth).

| | |
|---|---|
| Original project | <https://github.com/fursonek/smooth> |
| Based on | Version 0.6.0, commit [`f8599a8`](https://github.com/fursonek/smooth/commit/f8599a83c7216d11eca02cb884f4af203839281f) (26 December 2026) |
| Original licence | GNU GPL, version 3 |
| Modified by | [dzxje](https://github.com/dzxje), since 26 December 2026 |
| What was changed | [What differs from the original](#what-differs-from-the-original); every line is in the git history |

The git history of the original is kept, so each change still carries the name of its author. These people had contributed code to the
original up to that commit, by their names in git:

> fursonek, 23xjzjdfqif123175, 9050nasser, \_0xCAFEBABE\_, Aaditya Singh, aakashmutum, Abirbhav Rajkhowa, ADITYA SINHA, Akash Saladi,
> Alex, Arda Karataş, Arth, Benoit ZELSMANN, bilal\_dev, BlackSoul1337, CJ, CosmologicalButter, cremedebacuri, D666, Daksh Rawat, Damian
> Owczarek, Danielxpj, David Dimitriev, DeadforKen, demacrook, desmonub, Diza Dezire, dlndaii, electr0, Francisco Sobral, Gaurav-Rajawat,
> giorno3247, Gleb, Hasher95, Istiak Ahamed, jeezy, Ji Kunjie, Jnyananjan Sarkar, juminai, KST\_Ghost, ltwpzhg3794-cmyk, luh3o, lunar-me,
> Max, miguepaintball, MihCWats, MMETehrani, nazunamoe, nevzery, NikolaJyun, Omar A., p4c1f1cu5, pavelsiller, Rudy Mizrahi Celekli,
> Sakazux, Samuel M, Shizhuo Liu, SIVASAI, Swetank Pritam, SYED AAMAIR SHAREEF AHMED, tilltus, ulquiorra., uqruu8, vijay, Vinayak Raj,
> VitorAf0nso, Vladimir D., W4L0KI, webtools-dotcom, X1nDi, Xiasts, yanexx01, Yash Rawalkar, Yogesh, Yuvraj Sarvaiya, Zelenák Sándor
> János, Ángel Quiroz, 紗Y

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

Barely is not affiliated with or endorsed by Microsoft. Windows is a trademark of Microsoft.
