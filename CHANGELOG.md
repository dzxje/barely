# Changes

What is under a version here becomes the text of its release, and what the program shows before it updates. So it is written for
those who use Barely: what they will notice, in plain words.

## 0.6.0-vi.7

### Smooth is now called Barely

- The new name is everywhere you look: in the program, in Installed apps, in the Start menu and on the web page. Nothing else about it changes.
- If you had it as Smooth, it updates itself as always and keeps your settings, lists, calendars and shortcuts. They stay in their folder,
  `%LOCALAPPDATA%\Smooth`, and starting with Windows stays as you left it.
- The file to download is now `barely.exe`. The release also has `smooth.exe`. It is the same program, only there so that older copies find
  their update.
- Barely is still made from [Smooth by fursonek](https://github.com/fursonek/smooth), under the same licence. The new name keeps the two apart.

## 0.6.0-vi.6

### New

- The GitHub panel shows your projects kept with Git: the branch, how many files changed, and how many commits wait to be pushed or pulled. A
  click opens the folder, and the button next to it opens a terminal there. Smooth looks into the usual folders and where Claude Code worked;
  add others under Settings → Weather and accounts. It only looks, and only while the panel is open. How far the server is, is what Git knew the
  last time it was asked. Of a project whose own settings could start programs, only the name is shown.
- The same panel lists your open pull requests and those that wait for your review, with their checks. The GitHub island shows how many need
  you. This is off until you switch it on, and needs [GitHub CLI](https://cli.github.com), signed in. Smooth never sees your password or token.

## 0.6.0-vi.5

This version brings everything new in Smooth 0.6.0 by [fursonek](https://github.com/fursonek/smooth) and more than fifty contributors. Everything
this copy had before is still here.

### New

- Smooth speaks 16 languages. This copy still starts in Vietnamese; the choice is under Settings → General. Texts only this copy has are in
  English in the other new languages.
- A button in the corner shows the desktop, and a second click brings your windows back. Turn on "Show desktop" under Settings → Bar →
  Islands.
- Win and Alt+Tab can open Smooth in full-screen games too. They follow what you chose under Settings → Shortcuts.
- Win+N opens the notifications, Win+Ctrl+V the volume of each app, and Ctrl+Esc opens Start.
- The clipboard list has a button that clears everything you did not keep, and buttons to copy, keep and delete on the chosen row.
- The limits of Claude can come from the Claude app, without Claude Code.
- A click on the cover or the title of a song opens its player.
- Alt+Tab shows a picture of minimized windows.
- The list of Wi-Fi networks has a button to look again.
- Every download comes with a checksum and a proof that it was built from the public code.

### Better

- Notifications are read only while something shows them, and only when there are new ones.
- The bars of the player follow the music, also when it is quiet or plays on another output.
- Live wallpapers keep moving while a panel is open.
- Panels leave the disks and the power settings alone until something shows them, so they open faster.
- Search finds names with more accents without typing them.
- Removing Smooth leaves nothing behind that it added elsewhere.

### Fixed

- The Start menu of Windows should no longer open together with ours, which happened with some games and next to PowerToys.
- Start opens only when Win was pressed alone, not after a longer shortcut.
- The taskbar of Windows hides also when Smooth starts before it, and icons in the background come back after Explorer has restarted.
- The bar stays while the menu of an icon in the background is open.
- Notifications of Windows make their sound again.
- Smooth joins WPA3 and older WPA networks, and keeps a saved network when joining fails.
- The brightness of a laptop screen is right on battery, and quick settings notice the charger and waking up.
- Previews of windows come back after the graphics driver was reset.
- Cleared notifications stay cleared.
- Events that repeat once a quarter, every two weeks or on extra dates show on the right days.
- The calculator reads 5,000 as five thousand, and a price is no longer taken for a time.

The whole list, with the names of everyone who helped, is in the
[release of the original](https://github.com/fursonek/smooth/releases/tag/v0.6.0).

## 0.5.0-vi.4

### New

- The calendar in the home panel shows the Vietnamese lunar date below every day, and marks the first and the fifteenth of a lunar month. It is
  worked out on your computer, so it needs no network. In other languages than Vietnamese it is off; the switch is "Lunar calendar" under
  Settings → General.

### Fixed

- Login codes from notifications are no longer written to the disk, unless you pin one, also when you copy the code from the message yourself.
  Those that older versions kept there are removed at the first start.

## 0.5.0-vi.3

### New

- Smooth updates itself. It asks GitHub a few times a day, checks what it downloads, and puts it in place once you have been away from the
  computer for five minutes. If the new version does not start, the old one takes its place again. Both can be switched off under
  Settings → About.

If you have 0.5.0-vi.1 or 0.5.0-vi.2, download this one by hand. It is the last time you need to.

## 0.5.0-vi.2

### Better

- Smooth gives back the memory a panel needed soon after it closes, and keeps doing so. On the computer it was measured on, with two
  screens, that is 39 MB instead of 62 MB.

## 0.5.0-vi.1

The first release of this personal copy, made from Smooth 0.5.0 by [fursonek](https://github.com/fursonek/smooth). It is not an official
build.

**To start:** download `smooth.exe`, open a terminal in that folder and run `.\smooth.exe --try`. It then runs beside your taskbar and hides
nothing. `.\smooth.exe --quit` ends it, and `.\smooth.exe --restore` brings the Windows taskbar back should it ever be missing. More in
[Getting started](https://github.com/dzxje/barely/blob/main/docs/GETTING-STARTED.md).

Needs Windows 11, 64-bit. The source is this repository at the tag `v0.5.0-vi.1`, under the GNU GPL, version 3.

### New

- The interface speaks Vietnamese.
- Shortcuts of your own for 25 functions, under Settings → Shortcuts.
- One button mutes every microphone, and the bar shows which app is recording.
- The computer can be kept awake for a while.
- Panels for casting, pairing Bluetooth devices, night light, accessibility and power.
- Events from Notion, and reminders before an event.
- Limits of Antigravity, and limits of Claude Code that update themselves.
- An alert when a Claude Code session waits for you or is done.
- The settings can be moved and minimised.

### Better

- Islands are smaller, and their height, spacing and roundness can be set.
- Processor, memory and disks share one island and one panel.
- Search takes less room, and Alt+Tab moves more smoothly.
- The clipboard list has a tab for pictures.

### Known

- This copy does not look for updates.
- It has only run on one computer so far.

## 0.5.0

### New

- Icons of programs in the background can be pinned to the bar. Choose "Pin icons" in quick settings, or go to Settings → Bar → Tray
  icons.
- With a bar on every screen, each can show only the apps that have a window there. It is "Open apps" under Settings → Bar.
- Panels can float beside the bar, so nothing on it moves when they open. Turn on "Floating panels" under Settings → Bar.
- The preview of a player has buttons for previous, pause and next, and they reach that player and no other.
- The volume of each app is one click away: the arrow next to the volume in quick settings.
- The size of the app icons on the bar can be chosen, from 16 to 32 pixels.
- A middle click can close an app instead of opening a new window. There is a switch for it under Settings → Bar.
- The disk island can show how busy the disk is instead of the free space.
- The accent can be the one of Windows. That also follows programs with moving wallpapers when they set it.
- The brightness of a screen that shows HDR can be changed.

### Better

- Search finds files on all disks when Windows is set to index them.
- New programs show up in Start within seconds, and uninstalled ones leave it.
- A click on a notification opens what it is about when the program says where that is.
- The bar steps aside for more games, not only those from Steam.
- Another tab or another page of the settings changes only what is new, and the rest no longer blinks. Changing a colour or a size no
  longer takes you back to the top of the page.
- Icons in the notification area are sharp.
- A picture of the wallpaper stands in for the glass on Windows 10, and the icons there are no longer empty boxes. Smooth is still made
  for Windows 11.

### Fixed

- SourceTree and other programs that show their progress on the taskbar no longer crash at their start.
- Menus of icons in the background stay open, and the bar no longer covers their last entries.
- Pinned profiles of Chrome and Brave have their own icon, open, and keep their windows to themselves.
- The bar comes back over maximized windows that draw their own title bar.
- Programs that dim the screen or draw on it no longer make the bar go away.
- Alt+Tab goes to the previous window even when the pointer lies over another one.
- Turning off the bar on other screens no longer crashes Smooth when the settings are open on one of them.
- A laptop beside a bigger screen has its brightness back, and a screen that cannot be dimmed no longer dims another one.
- Events made in other time zones show at the right time. Events on weekdays stay away from the weekend, and those that give their length
  have one.
- "timer 1.5h" runs for an hour and a half, not for fifteen hours.
- A screenshot flies into the pill once, not twice.
- The preview of a colour stays in sight while you pick it.

Most of this was made by people who joined in since the last version. Thank you @yanexx01, @W4L0KI, @marotherwise, @ardakrt, @till-tus,
@AetherLapse, @usopp-sama, @VitorAf0nso, @desmonub, @juminai, @MihCWats, @samu-el, @Kukzze, @yrCodem, @uqruu8, @arex6240,
@Jnyananjan, @dlndaii, @n3vzery, @electr0x0 and everyone who wrote down what went wrong!

## 0.4.1

### Fixed

- Maximized windows end where the bar begins. The space for the bar was not kept before, so it covered their edge.
- Pinned programs like Steam and Proton VPN have their icon back, and open with a click.
- Icons of programs in the background stay in the list. Some of them, Proton VPN for one, were gone after a moment.
- Windows of programs that run as administrator come back when you click them on the bar.
- Pins keep the order they have on the Windows taskbar, also when some of the programs are open already.
- Smooth no longer closes right after its start on some versions of Windows when there are a few notifications.
- The bar no longer waits for the Windows taskbar to answer. That could make it hang, most of all on older versions of Windows 11.
- Events that repeat every month show all their dates, and "the second Tuesday" or "the last working day" are understood.

### Better

- Win+B goes to the icons of programs in the background. The arrow keys move between them, and Shift+F10 or the menu key opens their
  menu.

Most of this comes from people who found the cause or sent the fix. Thank you @sakazux, @sh-ayu, @pyrosensei, @pabloescobar-reborn,
@sivasaiboggu and @MortezaFp!

## 0.4.0

### New

- Win+V opens what you copied: texts, links, colours, files, and pictures large enough to see. Type to search, and Enter puts it
  right where you were typing. What you need often can be kept for good.
- A screenshot flies into the pill and waits there for a few seconds. Drag it into a chat or a folder, or point at it for a closer
  look and draw on it. It goes away by itself and stays in the list. If you would rather not see it, there is a switch under
  *Settings → Notifications*.
- Everything in the list can be dragged out into any program.

### Better

- The bar no longer comes out over a game or a video in full screen when the pointer gets to the edge of the screen.

## 0.3.1

### Better

- A program started from Start, from search or from the bar has the keyboard at once. Before, you often had to click into it first,
  most of all with browsers.

## 0.3.0

### New

- The menu of an app in Start and in search opens the location of its file, and uninstalls it after a question. Apps from the Store
  also have a way to their settings there.
- The menu of an app on the bar opens the location of its file too.

### Better

- Menus over a panel are frosted, so that the text under them no longer shines through.

## 0.2.0

The first version to download, and the first that can replace itself with the next one.

### New

- Smooth looks for new versions. The pill says when there is one, a click shows what is new, and one more click brings it. If the
  new version does not start, the old one takes its place again.
- Windows can be moved by dragging their preview out of the bar, also to another screen.
- The agents of T3 Code can speak up in the pill when they need an answer. It is off until you switch it on under Notifications.
- Apps found by searching can be pinned to Start.

### Better

- Alt+Tab lays windows out wider than tall, so two or three of them are next to each other.
- A bar that hides comes back faster, and spreads out from where the pointer is.
- AI limits take less room: small rings on the bar, everything else after a click.
