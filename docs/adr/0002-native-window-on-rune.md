# ADR-0002: A native window on Rune and iro-ui, apart from the core

**Status:** Accepted
**Date:** 2026-12-27
**Deciders:** nyaridev
**Replaces:** the window, settings and shipping parts of [ADR-0001](0001-architecture.md). Its core, CLI and ffmpeg
decisions still hold.

## Context

The Tauri window works, but it needs Node, pnpm and a browser engine to draw two tabs, and its dark ink look is its
own. The owner's other apps are moving to [Rune](https://github.com/anomalyco/rune), a GPU-drawn Rust framework, with
[iro-ui](https://github.com/nyaridev/iro-ui)'s components in the clean style. They also share desktop behavior PrepKit
doesn't have: a tray icon, one running copy, light and dark, an installer and updates.

Agents in other projects run the CLI through `prepkit.cmd`, which builds it from this repo. That has to stay as quick as
it is.

## Decision

- **Two workspaces.** The repo's root workspace is `prepkit-core` and `prepkit-cli`, as before. The window is `app/`, a
  workspace of its own with its own `Cargo.lock`. Cargo fetches every Git source of a workspace before it builds any of
  it, and Rune with iro-ui is about 400 MB: in one workspace, a first `prepkit.cmd` on another PC would download that to
  build a command line.
- **The core stays the only place that touches images, audio and ffmpeg,** thumbnails included. What only the window
  has (its settings, start entry and updates) lives in `app/`, so the CLI carries none of it.
- **Results show on the files.** A run's outcome used to be a second list beside the files. Each file now shows its own,
  with its message, and the counts beside the progress filter the list to one kind. It's one list to look through, and
  this Rune draws wrongly with two long ones in a window.
- **Closing keeps it in the tray,** unless that's turned off. While a tool runs, nothing ends the app without asking:
  not closing, not Quit, not an update.
- **Starting with Windows is off** until the user turns it on. PrepKit is opened for a job.
- **Windows only.** The app's edge, tray menu, installer and updates are written for Windows; the core and CLI still
  build anywhere.
- **Settings keep their file and its fields,** so what the Tauri version remembered carries over.
- **Installer and updates:** an NSIS wizard for one user, and releases signed with the owner's key. The app checks the
  signature before it offers an update, and the download's hash before it runs it. `prepkit-cli.exe` stays a file of its
  own in every release.

## Options considered

- **One workspace:** one lockfile and one build folder, at the cost of the 400 MB above for everyone who only wants the
  CLI.
- **Two lists, files and results, as before:** needs a change in Rune first, and the eye has to match names across them.
- **Settings and updates in the core:** the CLI would compile a second HTTPS client and a signature check it never uses.
- **Rune's own updater:** it needs Rune's installer, which can't ask about starting with Windows.

## Consequences

- **Easier:** one language, no Node to build it, and any state of the window renders to a picture without opening it.
- **Harder:** two lockfiles and two version numbers, which `scripts/check.py` compares. Rune has no releases yet, so a
  fix in it arrives only with an iro-ui update.
- **Losing the signing key** strands every installed copy.
