"""Check: everything that must pass before a task is done. Prints only what fails, then one line. The core with the CLI and
the window are two Cargo workspaces, checked at the same time.

Usage: python -B scripts/check.py          (GitHub adds --locked, which refuses a changed Cargo.lock)
"""

import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
APP = ROOT / "app"
# A source file longer than this has to be split.
LONGEST = 1000
CARGO = sys.argv[1:]


def run(name, folder, *command):
    """A command's failure as text, or nothing."""
    done = subprocess.run(command, cwd=folder, capture_output=True, text=True, encoding="utf-8", errors="replace")
    return f"── {name}\n{(done.stdout + done.stderr).strip()}" if done.returncode else None


def rust(name, folder, *steps):
    """One after the other: Cargo runs one build of a workspace at a time."""
    failures = (run(f"{name}: {step}", folder, "cargo", *command) for step, *command in steps)
    return "\n".join(filter(None, failures)) or None


def core():
    return rust("core and CLI", ROOT,
                ("format", "fmt", "--all", "--check"),
                ("lint", "clippy", "--workspace", "--all-targets", *CARGO, "--", "-D", "warnings"),
                ("tests", "test", "--workspace", "--quiet", *CARGO))


def window():
    return rust("window", APP,
                ("format", "fmt", "--check"),
                ("lint", "clippy", "--all-targets", *CARGO, "--", "-D", "warnings"),
                ("installed build", "clippy", "--features", "installed", *CARGO, "--", "-D", "warnings"),
                ("tests", "test", "--quiet", *CARGO))


def sources():
    """Files that are too long, and a version that isn't the same in both workspaces."""
    wrong = []
    for path in sorted([*ROOT.glob("crates/**/*.rs"), *APP.glob("src/**/*.rs")]):
        lines = len(path.read_text(encoding="utf-8").splitlines())
        if lines > LONGEST:
            wrong.append(f"{path.relative_to(ROOT).as_posix()}: {lines} lines (max {LONGEST}), split it")
    versions = {next(line for line in path.read_text(encoding="utf-8").splitlines() if line.startswith("version = "))
                for path in (ROOT / "Cargo.toml", APP / "Cargo.toml")}
    if len(versions) > 1:
        wrong.append(f"Cargo.toml and app/Cargo.toml have different versions: {', '.join(sorted(versions))}")
    return "── sources\n" + "\n".join(wrong) if wrong else None


def signing():
    return run("signing", ROOT, "node", "--test", "scripts/test-sign-release.mjs")


# Compilers print characters the Windows console's own encoding lacks.
sys.stdout.reconfigure(encoding="utf-8", errors="replace")
start = time.monotonic()
JOBS = [sources, core, window, signing]
with ThreadPoolExecutor(len(JOBS)) as pool:
    failures = [failure for failure in pool.map(lambda job: job(), JOBS) if failure]
for failure in failures:
    print(failure, end="\n\n")
print(f"check: {'failed' if failures else 'passed'} in {time.monotonic() - start:.0f} s")
sys.exit(1 if failures else 0)
