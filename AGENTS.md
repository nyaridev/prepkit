# AGENTS.md — PrepKit

Guide for AI agents (Claude Code, Cursor, Codex…). There are two ways to use this file:
- **Using PrepKit from another project** to prepare assets: read the first section only.
- **Working on PrepKit itself:** read the rest.

## Using PrepKit from another project

Run the launcher in this folder from anywhere. It finds or builds the CLI, or downloads it, on its own.

```bash
<prepkit folder>\prepkit.cmd pixel-fix <image file or folder> [--recursive] [--output replace|folder|prefix] --json
<prepkit folder>\prepkit.cmd audio-convert <audio file or folder> [--convert ogg] [--mode rms|peak] [--target -14] --json
```

- **Without this folder,** an installed PrepKit has the same commands in
  `%LOCALAPPDATA%\Programs\PrepKit\prepkit-cli.exe`.
- **Pixel Fix overwrites images by default** (`--output replace`). Run it on exported, game-ready images (PNG with
  transparency), not on source files, or keep the originals with `--output folder` (writes `fixed/<name>`) or
  `--output prefix` (writes `fixed_<name>`). Animated images are skipped rather than overwritten, as only their first
  frame can be fixed.
- **Audio Convert never touches the originals.** It normalizes to RMS −14 dBFS by default (peaks capped at −1).
  Outputs go to a `normalized/` folder next to each input, named `<name>_n.<ext>`. Existing outputs are skipped unless
  you pass `--overwrite`. When two files would get the same output name, the first is written and the other fails.
  (`audio-normalize` still works as an old name.)
- **Results:** `--json` prints one object, `{ tool, ok, summary: { total, written, skipped, failed, results[] } }`,
  where each result has `path`, `output`, `status`, `message`. The exit code is `1` if anything failed or nothing
  matched.
- **ffmpeg:** audio needs it. If the CLI says ffmpeg is missing, **ask the user** before running
  `prepkit.cmd install-ffmpeg`, because it downloads ffmpeg and adds it to their PATH.
- `prepkit.cmd --help` and `prepkit.cmd <command> --help` list every option.

## What this is

PrepKit is a Windows toolkit for preparing game assets. It's public (github.com/nyaridev/prepkit, MIT). One Rust core
does the work; the desktop app (Rune with iro-ui) and the CLI are thin front ends over it. Why it's built this way:
`docs/adr/`.

## Layout

| Path | What |
|---|---|
| `crates/prepkit-core/` | All tool logic, one module per tool, with ffmpeg, thumbnails and the shared batch runner |
| `crates/prepkit-cli/` | `prepkit-cli`: commands and their output |
| `app/` | The window, a Cargo workspace of its own. In `src/`: `tools/` (the two pages), `settings_page/`, `shell/` (header, menus, dialogs, open and close effect), `system/` (tray, taskbar, start with Windows, window edge), `fake.rs` (made-up data) |
| `app/build/` | Icons and the installer |
| `scripts/` | The check, the smoke test and the release's signature |
| `assets/brand/` | The Pip mark (`icon.svg`), UI icons, README banners; `propositions/` holds the explorations |
| `prepkit.cmd` | Launcher for scripts and agents |

## Commands

| Command | What |
|---|---|
| `python -B scripts/check.py` | Format, lint and every test of both workspaces; must pass before a task is done |
| `cargo run` in `app/` | The real app. It shares its settings with an installed PrepKit and only one runs at a time: quit that one first (`start-dev.bat` does), or add `-- --data-dir <folder>` |
| `cargo build` in `app/`, then `python -B scripts/smoke.py` | Starts, uses, closes and restarts the real app on a hidden desktop. Run it after a change to `main.rs`, `system/`, how a run works or how the window opens and closes |
| `cargo run -- --scene <name> --size 920x660 --settle --snap <file>.png` in `app/` | A picture of the window on made-up data; the names are in `src/fake.rs` |
| `build.bat` | The installer and the CLI in `release\` |

Run Cargo for the window from `app/`: its `rust-toolchain.toml` picks a newer Rust than the core needs. Windows opened by
a test must not show on the user's screen: use pictures, or `smoke.py`'s hidden desktop. `docs/manual-check.md` covers
what the tests can't.

## Rules

1. **Logic lives in `prepkit-core`,** free of window code. The app and the CLI only parse input, call the core and show
   results. Never read or write images, audio or folders' contents anywhere else.
2. **The CLI's defaults equal the app's defaults:** both take the core's (`Default` of each tool's options). The CLI
   never reads the app's saved settings, and its commands, options, `--json` shape and exit codes stay as they are:
   other projects' scripts depend on them.
3. **The two workspaces stay apart.** Nothing in `crates/` may depend on Rune or iro-ui, or `prepkit.cmd` would download
   them on every new PC.
4. **Nothing slow on the window's thread.** Disk, processes and network go through `Jobs` in `app.rs`, which made-up
   windows don't have, so pictures and tests never touch the disk.
5. **iro-ui's clean style, light and dark.** Every color and size comes from its tokens (`theme.rs`), every control from
   its components. A part it lacks is drawn from its nodes, with a `shortcut:` comment that says what would replace it.
   The brand mark is Pip (`assets/brand/`): black or white by the theme, on no background. Its files are built outside
   this repo: replace them together, never redraw one here.
6. **A running tool is never lost.** Whatever ends the app or replaces it asks or waits first (`shell/leaving.rs`,
   `update.rs`).
7. **Settings never contain folders or files.** `settings.rs` repairs anything missing or wrong, and still reads the
   first version's file.
8. **One long list per window.** This Rune draws wrongly with two virtual lists in one.
9. **ffmpeg is never bundled.** PrepKit uses the system ffmpeg, or installs it on the user's request. Spawn it through
   `ffmpeg::command()` (no console windows).
10. **Rune's revision is the one iro-ui names.** Change both together in `app/Cargo.toml`, so there's one copy of it.
11. Each tool gets its own core module, CLI subcommand and page.

## Adding a tool

1. A module in `crates/prepkit-core/src/<tool>/` with an options struct (`Default` = the defaults), `discover`, and
   `run(paths, options, cancel, on_result) -> Summary` built on `batch::run_parallel`. Add tests.
2. A subcommand in `crates/prepkit-cli/src/main.rs`.
3. In `app/src/tools/`: a `Tool` with its name, icon and files, an options card, and its call in `run.rs`. Its settings
   go in `settings.rs` with a test, its scenes in `fake.rs`, its pick in `system/pick.rs`.
4. Document it in `README.md` and in the first section of this file.

## Releasing

A `v*` tag builds a draft release with the installer, its signature and `prepkit-cli.exe`, which keeps that exact name:
`prepkit.cmd` downloads it. Both `Cargo.toml` files carry the version. The first release needs the owner's key:

1. The owner runs `node scripts/sign-release.mjs new-key <file outside this repo>`, keeps that file safe, and puts the
   line it prints in `app/src/release.rs` in place of `None => None,`.
2. The file's text becomes the repo's `SIGNING_KEY` secret on GitHub.

Losing the key strands every installed copy. Agents never make, read or upload it.
