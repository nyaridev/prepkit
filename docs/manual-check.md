# Manual check

What `scripts/check.py` and `scripts/smoke.py` can't cover: how the window feels, Windows' own dialogs, the taskbar, and
the installer. Run it before a release, and after a change to the part it covers. Use the installer `build.bat` puts in
`release\`, and copies of images and sounds: Pixel Fix overwrites.

## The window

- [ ] It spreads out from its middle as it opens and draws back into it as it closes or minimizes, with nothing left
      standing around it. Opened again from the tray while it's closing, it stays.
- [ ] Dragging each edge and corner resizes it smoothly, with no shaking and no stale strip, over a long list too.
- [ ] The header drags it; dragged to the top edge it maximizes, to a side it snaps, both with square corners and no gap.
      A double click on the header maximizes and restores.
- [ ] A right click on the header, a file, a folder, a field and selected text each opens the app's own menu.
- [ ] Theme: System follows Windows when its color mode changes. No flash of the other theme at start.
- [ ] "Use Windows' title bar", then a restart: Windows' frame is there. Off and a restart: the app's own.

## Files

- [ ] Files and folders dropped on the window go to the open tool, also from a second screen with another scale.
- [ ] Folders and Files open Windows' dialogs, and take several at once.
- [ ] Open, Show in Explorer, Open the result and Show the result in the menus reach the right file.
- [ ] Scrolling a folder with thousands of images is smooth, in the list and the grid, while they load.

## Tray and taskbar

- [ ] The tray icon and the window's taskbar icon are sharp on a light and a dark taskbar, and change with it.
- [ ] A click on the tray icon opens the window, a right click the menu.
- [ ] A right click on the taskbar button offers the tools, Settings and Quit, and each works.
- [ ] Quit during a run opens the window and asks. "Stop and quit" ends the app within moments, in the
      middle of a long recording too.

## Installer

- [ ] It installs without asking for an administrator. "Start PrepKit with Windows" is off, and the app's setting is what
      was ticked. After signing in again with it on, PrepKit is in the tray without a window.
- [ ] `%LOCALAPPDATA%\Programs\PrepKit\prepkit-cli.exe --version` answers with the app's version.
- [ ] Over a running copy it asks to quit that one first.
- [ ] Uninstalled from Windows' settings, the app, its shortcut and its start entry are gone, and its settings stay.

## Updates

Needs a published release newer than the installed one.

- [ ] A notice says so within seconds of the start. Later hides it until the next start.
- [ ] Update and restart downloads it, closes the app, and opens the new version by itself. During a run it waits.
