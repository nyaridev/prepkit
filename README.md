<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/banner-dark.svg" />
    <img src="assets/brand/banner-light.svg" width="100%" alt="PrepKit — get game assets ready in one drop" />
  </picture>
</p>

<p align="center">
  <a href="https://github.com/nyaridev/prepkit/releases/latest"><b>Download</b></a> ·
  <a href="https://github.com/nyaridev/prepkit/releases">Releases</a> ·
  <a href="#cli">CLI</a> ·
  <a href="AGENTS.md">Agents</a> ·
  <a href="LICENSE">MIT</a>
</p>

Drop files or folders, press one button. For Windows 10 and 11.

- **Pixel Fix** fills transparent pixels with the nearest edge color, so sprites don't fringe when scaled. Overwrites
  by default, or writes to `fixed/` or `fixed_<name>`.
- **Audio Convert** normalizes loudness (RMS −14 dBFS or a peak target) into `normalized/` and can convert the format.
  Needs [FFmpeg](https://ffmpeg.org), which PrepKit can download for you.

For example, drop a folder with `coin.png` on Pixel Fix and press **Fix 1 image**. The see-through pixels around the coin
take the color of its edge, and stay see-through.

## Install

Download `PrepKit-<version>-setup.exe` from the [latest release](https://github.com/nyaridev/prepkit/releases/latest) and
run it. It installs for you only, without asking for an administrator. The installer isn't signed with a Windows
certificate, so SmartScreen may warn: **More info**, then **Run anyway**.

PrepKit stays in the tray when you close it, so it's quick to open again; Settings turns that off. It looks for a new
version at start and every six hours, unless you turn that off too, and installs one only when you click.

## CLI

The installer puts `prepkit-cli.exe` next to the app, in `%LOCALAPPDATA%\Programs\PrepKit`. It's also on the same page
on its own, and needs no install. AI agents can run `prepkit.cmd` from this folder instead; it finds, builds or downloads
the CLI ([AGENTS.md](AGENTS.md)).

```bash
prepkit-cli pixel-fix <path> --recursive --output folder
prepkit-cli audio-convert <path> --convert ogg
prepkit-cli --help
```

`--json` prints one summary. Exit code `1` means something failed.

## Build

Needs [Rust](https://rustup.rs). `start-dev.bat` runs the app. `build.bat` makes the installer and the CLI in `release\`,
and also needs [NSIS](https://nsis.sourceforge.io). `python -B scripts/check.py` tests it all, with Python and Node 22.

<sub>Audio by [FFmpeg](https://ffmpeg.org), run but not shipped.</sub>
