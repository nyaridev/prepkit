<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/banner-dark.png" />
    <img src="assets/brand/banner-light.png" width="100%" alt="PrepKit: get game assets ready in one drop" />
  </picture>
</p>

<p align="center">
  <a href="https://github.com/nyaridev/prepkit/releases/latest"><b>Download</b></a> ·
  <a href="#install">Install</a> ·
  <a href="#use">Use</a> ·
  <a href="#command-line">Command line</a> ·
  <a href="#develop">Develop</a>
</p>

- PrepKit is a desktop app for Windows 10 and 11 that gets images and sounds ready for a game.
- **Pixel Fix** removes the light or dark edges sprites get when a game scales them.
- **Audio Convert** makes sounds equally loud and can change their format.
- A command line does the same for scripts and AI agents.

For example, drop a folder with `coin.png` on **Pixel Fix** and press **Fix 1 image**. The see-through pixels around the coin
take the color of its edge and stay see-through, so the coin has no pale outline in the game.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/app-dark.png" />
    <img src="docs/assets/app-light.png" width="100%" alt="Pixel Fix with ten images ready, and where to save them" />
  </picture>
</p>

## Install

1. Download `PrepKit-<version>-setup.exe` from the [latest release](https://github.com/nyaridev/prepkit/releases/latest).
2. Run it. It installs for you only, without asking for an administrator. It isn't signed by Microsoft, so Windows may warn:
   choose **More info**, then **Run anyway**.

PrepKit looks for updates at start and every six hours, unless you turn that off, and installs one only when you click.

## Use

1. Choose **Pixel Fix** or **Audio Convert** at the top.
2. Drop files or folders on the window.
3. Choose where the results go.
4. Press the button. Each file then says what was done to it.

| | Pixel Fix | Audio Convert |
| --- | --- | --- |
| **Takes** | PNG, WebP, TIFF, BMP, GIF | WAV, OGG, MP3, FLAC, M4A, AAC, Opus, AIFF, WMA |
| **Saves to** | The same file, a `fixed` folder, or a new name starting with `fixed_` | A `normalized` folder. Your files stay as they are |
| **Also needs** | Nothing | [FFmpeg](https://ffmpeg.org), which PrepKit can download |

**Pixel Fix replaces your files** unless you choose **Folder** or **Prefix**, so use it on exported images and not on your
sources.

PrepKit stays in the tray when you close it, so it's quick to open again. You can turn that off in Settings.

## Command line

The installer puts `prepkit-cli.exe` in `%LOCALAPPDATA%\Programs\PrepKit`:

```bash
prepkit-cli pixel-fix sprites --recursive --output folder
prepkit-cli audio-convert sounds --convert ogg
prepkit-cli --help
```

`--json` prints one summary, and exit code `1` means something failed. AI agents can run `prepkit.cmd` in this folder, which
finds, builds or downloads the command line by itself ([AGENTS.md](AGENTS.md)).

## Develop

1. Install [Rust](https://rustup.rs).
2. Run `start-dev.bat` to build and open the app.

| Command | What |
| --- | --- |
| `python -B scripts/check.py` | Lint and every test. Also needs Python and Node 22 |
| `build.bat` | The installer and the command line, in `release\`. Needs [NSIS](https://nsis.sourceforge.io) |

More is in [AGENTS.md](AGENTS.md) and the [decisions](docs/adr).

## License

[MIT](LICENSE). Audio is converted by [FFmpeg](https://ffmpeg.org), which PrepKit runs but doesn't include.
