# Getting started

Barely is a personal copy of [Smooth](https://github.com/fursonek/smooth), changed by [dzxje](https://github.com/dzxje). It needs
**Windows 11, 64-bit**, and no administrator rights.

## 1. Download

Get `barely.exe` from the [latest release](https://github.com/dzxje/smooth/releases/latest) and put it in a folder where it can stay, such
as `Documents\Barely`. It is one file, nothing else is needed.

The file is not signed, so Windows may say that it protected your PC. If you got the file from the page above and trust it, choose *More
info*, then *Run anyway*. The release page also shows its SHA-256, which you can compare with:

```powershell
Get-FileHash .\barely.exe
```

## 2. Try it safely

Open the folder in File Explorer, right-click an empty place, choose *Open in Terminal*, and run:

```powershell
.\barely.exe --try
```

Barely now runs beside the Windows taskbar. Nothing is hidden, and it takes only the Windows key. It starts in Vietnamese; to change that,
click the gear in the home panel, then *Chung* → *Ngôn ngữ*.

## 3. Quit

```powershell
.\barely.exe --quit
```

## 4. Use it for real

Without an option it takes the place of the Windows taskbar:

```powershell
.\barely.exe
```

If you like it, `.\barely.exe --install` copies it to your programs with a shortcut. *Settings → General* has a switch to start it with
Windows.

## If the taskbar is missing

Barely puts the Windows taskbar back when it quits, and also after a crash. If it is still missing:

1. Press <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Esc</kbd> to open Task Manager.
2. Choose *Run new task*, then *Browse*, and pick `barely.exe`.
3. Add ` --restore` after the path and press *OK*.

Restarting the computer helps too, unless Barely is set to start with Windows.

## Remove it

Quit it first. If you installed it, use *Installed apps* in Windows or run `.\barely.exe --uninstall`. If you never installed it, run
`.\barely.exe --uninstall` all the same: it also undoes starting with Windows and the link to Claude Code. Then delete `barely.exe`.
Your settings are in `%LOCALAPPDATA%\Barely`, or in `%LOCALAPPDATA%\Smooth` if you had it before it was called Barely; delete that folder
if you do not want to keep them.

## Good to know

- It has only run on one computer so far, so expect rough edges on others.
- From 0.5.0-vi.3 on, Barely updates itself while you are away. *Settings → About* turns that off.
- If `claude` or `agy` is on your computer, Barely asks them for your AI limits. Turn that off under *Settings → AI limits*.
