@AGENTS.md

## Claude Code notes

- To check UI changes, draw the scenes they touch to pictures in the scratchpad and look at them, in light and dark, at
  920x660 and at the smallest size (720x540).
- Test audio and images belong in the scratchpad: Pixel Fix overwrites what it's given. Generate audio with
  `ffmpeg -f lavfi -i "sine=frequency=440:duration=1"`.
- Never run `install-ffmpeg` without `--no-path` and a scratchpad `--dir`, unless the user asks: it edits their PATH.
- Finish with `python -B scripts/check.py`.
