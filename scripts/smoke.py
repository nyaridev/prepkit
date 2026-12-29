"""Smoke test: runs the real app and checks what unit tests can't: a tool fixes real files, the window opens, a second
start brings back the running copy, closing keeps it in the tray or ends it as the settings say, a running tool is asked
about first, and starting at sign-in stays out of the way. It runs on a hidden desktop with settings and files of its own.
Windows only.

Usage: python -B scripts/smoke.py [path to prepkit.exe]   (default: the window's debug build)
"""

import json
import os
import shutil
import struct
import sys
import tempfile
import time
import wave
import zlib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

if sys.platform != "win32":
    sys.exit("The smoke test runs on Windows only.")

import hidden
from hidden import USER32, Run, press, until

ROOT = Path(__file__).resolve().parent.parent


# ── Made-up settings and files ────────────
def settings(folder, tool="pixel-fix", **preferences):
    """A data folder with its settings."""
    data = folder / "data"
    data.mkdir()
    preferences = {"checkForUpdates": False, "startWithSystem": False, "closeToTray": True, **preferences}
    (data / "settings.json").write_text(json.dumps({"lastTab": tool, "preferences": preferences}), encoding="utf-8")
    return data


def image(path, side=32):
    """A red square with see-through black around it."""
    def pixel(x, y):
        inside = side // 4 <= x < side * 3 // 4 and side // 4 <= y < side * 3 // 4
        return b"\xff\0\0\xff" if inside else b"\0\0\0\0"

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    rows = b"".join(b"\0" + b"".join(pixel(x, y) for x in range(side)) for y in range(side))
    head = struct.pack(">IIBBBBB", side, side, 8, 6, 0, 0, 0)
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


def sound(path, seconds=1):
    with wave.open(str(path), "wb") as file:
        file.setparams((1, 2, 8000, 0, "NONE", ""))
        file.writeframes(b"".join(struct.pack("<h", 3000 if i // 10 % 2 else -3000) for i in range(8000 * seconds)))


def minimized(window):
    """Clicks Minimize, in the header, until it works: the window takes no clicks until its opening effect is over."""
    if USER32.IsIconic(window):
        return True
    press(window, -96, 24)
    time.sleep(1)
    return False


def start_run(run, started):
    """Clicks the button that starts the open tool, the lowest thing in the right column: tries upward from the window's
    bottom and stops as soon as `started` says so, as the same button would cancel."""
    window = until("window", run.window)

    def tried():
        for y in range(-30, -int(hidden.client(window)[1]) + 200, -24):
            press(window, -170, y)
            time.sleep(0.25)
            if started():
                return True
        return False

    until("started run", tried)


# ── Checks ────────────────────────────────
def check_images(exe, folder):
    data, images = settings(folder), folder / "images"
    images.mkdir()
    files = [images / f"{i}.png" for i in range(20)]
    for file in files:
        image(file)
    before = files[0].read_bytes()
    run = Run(exe, "--data-dir", data, "--add", images)
    try:
        start_run(run, lambda: any(file.read_bytes() != before for file in files))
        until("fixed images", lambda: all(file.read_bytes() != before for file in files))
    finally:
        run.end()


def check_sounds(exe, folder):
    if not shutil.which("ffmpeg"):
        return print("check_sounds: skipped, there's no ffmpeg here")
    data, sounds = settings(folder, tool="audio-convert"), folder / "sounds"
    sounds.mkdir()
    for i in range(3):
        sound(sounds / f"{i}.wav")
    run = Run(exe, "--data-dir", data, "--add", sounds)
    try:
        start_run(run, (sounds / "normalized").exists)
        until("converted sounds", lambda: len(list((sounds / "normalized").glob("*_n.wav"))) == 3)
    finally:
        run.end()


def check_window_and_copies(exe, folder):
    data = settings(folder)
    first = Run(exe, "--data-dir", data)
    try:
        window = until("window", first.window)
        until("minimized window", lambda: minimized(window))
        assert Run(exe, "--data-dir", data).exited(60), "a second start keeps running"
        until("restored window", lambda: not USER32.IsIconic(window))
        # What a click on its taskbar button sends.
        USER32.PostMessageW(window, hidden.WM_SYSCOMMAND, hidden.SC_MINIMIZE, 0)
        until("window minimized from the taskbar", lambda: USER32.IsIconic(window))
        assert Run(exe, "--data-dir", data).exited(60)
        until("window restored again", lambda: not USER32.IsIconic(window))
        # Closing keeps it running, and a second start brings the window back.
        USER32.PostMessageW(window, hidden.WM_CLOSE, 0, 0)
        until("closed window", lambda: not first.window())
        assert not first.exited(1), "closing ended the app, though it closes to the tray"
        assert Run(exe, "--data-dir", data).exited(60)
        until("window after a second start", first.window)
    finally:
        first.end()


def check_close_ends(exe, folder):
    run = Run(exe, "--data-dir", settings(folder, closeToTray=False))
    try:
        USER32.PostMessageW(until("window", run.window), hidden.WM_CLOSE, 0, 0)
        assert run.exited(60), "closing leaves the app running, though it doesn't close to the tray"
    finally:
        run.end()


def check_closing_never_loses_a_job(exe, folder):
    """Without the tray, closing while a tool runs asks first; the run goes on meanwhile."""
    data, images = settings(folder, closeToTray=False), folder / "images"
    images.mkdir()
    image(images / "0.png", 1024)
    for i in range(1, 300):
        shutil.copy(images / "0.png", images / f"{i}.png")
    size = (images / "0.png").stat().st_size
    run = Run(exe, "--data-dir", data, "--add", images)

    def done():
        return sum(file.stat().st_size != size for file in images.glob("*.png"))

    try:
        start_run(run, done)
        window = run.window()
        USER32.PostMessageW(window, hidden.WM_CLOSE, 0, 0)
        assert done() < 300, "the images are too few for this check"
        assert not run.exited(1), "closing ended the app while a tool was running"
        until("finished run", lambda: done() == 300, 60)
    finally:
        run.end()


def check_sign_in(exe, folder):
    data = settings(folder)
    run = Run(exe, "--data-dir", data, "--hidden")
    try:
        assert not run.exited(3), "the app ended when it started at sign-in"
        # Windows of a desktop without a taskbar can't hold a tray icon, so it may wait minimized there.
        window = run.window()
        assert window is None or USER32.IsIconic(window), "starting at sign-in opened the window"
        assert Run(exe, "--data-dir", data).exited(60)
        window = until("window after a second start", run.window)
        until("restored window", lambda: not USER32.IsIconic(window))
    finally:
        run.end()


def check_taskbar_picks(exe, folder):
    """Each entry of the taskbar button's menu starts the app again with what was picked."""
    data = settings(folder)
    assert Run(exe, "--data-dir", data, "--pick=quit").exited(60), "Quit started the app when none was running"
    run = Run(exe, "--data-dir", data, "--pick=audio-convert")
    try:
        window = until("window", run.window)
        saved = data / "settings.json"
        until("the picked tool", lambda: json.loads(saved.read_text(encoding="utf-8"))["lastTab"] == "audio-convert")
        USER32.PostMessageW(window, hidden.WM_CLOSE, 0, 0)
        until("closed window", lambda: not run.window())
        assert Run(exe, "--data-dir", data, "--pick=settings").exited(60)
        until("window after picking Settings", run.window)
        # Rune starts the app again for a pick it's still handling when the app quits, so let that one finish.
        time.sleep(2)
        assert Run(exe, "--data-dir", data, "--pick=quit").exited(60)
        assert run.exited(60), "Quit left the app running"
        # With none running, this start is the one that stays; a copy that came back would take it and let it end.
        after = Run(exe, "--data-dir", data)
        back = after.exited(3)
        after.end()
        assert not back, "the app came back after Quit"
    finally:
        run.end()


def check_tray_menu(exe, folder):
    """A right click on the tray icon opens the app's own menu; Esc or losing the focus closes it, and its last row
    quits."""
    run = Run(exe, "--data-dir", settings(folder))

    def menu():
        return run.window("tray-menu")

    try:
        USER32.PostMessageW(until("window", run.window), hidden.WM_CLOSE, 0, 0)
        until("closed window", lambda: not run.window())
        run.right_click_tray()
        USER32.PostMessageW(until("tray menu", menu), hidden.WM_KEYDOWN, hidden.VK_ESCAPE, 0)
        until("tray menu closed by Esc", lambda: not menu())
        assert not run.window(), "opening the tray menu opened the window"
        run.right_click_tray()
        window = until("tray menu again", menu)
        # What a click elsewhere sends; windows on a hidden desktop never get the focus themselves.
        for message, on in ((hidden.WM_NCACTIVATE, 1), (hidden.WM_SETFOCUS, 0), (hidden.WM_NCACTIVATE, 0),
                            (hidden.WM_KILLFOCUS, 0)):
            USER32.PostMessageW(window, message, on, 0)
        until("tray menu closed by losing the focus", lambda: not menu())
        run.right_click_tray()
        window = until("tray menu a third time", menu)
        time.sleep(0.3)
        # Quit is the last row: its middle is this far above the shadow's room.
        press(window, hidden.client(window)[0] / 2, -44)
        assert run.exited(60), "Quit in the tray menu left the app running"
    finally:
        run.end()


# ── Main ──────────────────────────────────
def attempt(check):
    """Runs one check; what's wrong, or nothing."""
    try:
        with tempfile.TemporaryDirectory(prefix="prepkit-smoke-", ignore_cleanup_errors=True) as folder:
            check(program, Path(folder))
    except AssertionError as error:
        return f"{check.__name__}: {error}"


program = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else ROOT / "app/target/debug/prepkit.exe"
if not program.exists():
    sys.exit(f"{program} isn't there: run `cargo build` in app/ first.")
CHECKS = [check_images, check_sounds, check_window_and_copies, check_close_ends, check_closing_never_loses_a_job,
          check_sign_in, check_taskbar_picks, check_tray_menu]
start = time.monotonic()
# Each has a data folder and so a copy of its own, which lets a few run side by side.
with ThreadPoolExecutor(max(2, (os.cpu_count() or 4) // 4)) as pool:
    failures = [failure for failure in pool.map(attempt, CHECKS) if failure]
print(*failures, sep="\n", end="\n" if failures else "")
print(f"smoke: {len(CHECKS) - len(failures)} of {len(CHECKS)} checks passed in {time.monotonic() - start:.0f} s")
sys.exit(1 if failures else 0)
