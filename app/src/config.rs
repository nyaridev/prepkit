//! Config: where the app keeps its settings, whether this is an installed build, and which arguments are its own.

// ── Imports ───────────────────────────────
use std::env;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;

use crate::system::{pick, start};

// ── Constants ─────────────────────────────
/// The app's id, which also names its settings folder. The Tauri version used the same one, so its settings carry over. A
/// build for trying the installer takes another, to stay apart from the user's own copy.
pub const ID: &str = match option_env!("PREPKIT_TEST_ID") {
    Some(id) => id,
    None => "com.nyaridev.prepkit",
};
/// A build made for the installer (the `installed` feature). Any other never updates or touches what starts with Windows.
pub const INSTALLED: bool = cfg!(feature = "installed");
/// Keeps the settings in another folder, for tests: `--data-dir C:/path/to/folder`.
const DATA_DIR: &str = "--data-dir";
/// Adds a file or folder to the open tool, for tests, which can't use a file dialog: `--add C:/path/to/folder`.
const ADD: &str = "--add";

// ── Private helpers ───────────────────────
fn after(name: &str) -> Option<PathBuf> {
    env::args_os().skip_while(|arg| arg != name).nth(1).map(PathBuf::from)
}

// ── Public API ────────────────────────────
/// The folder with `settings.json`.
pub fn dir() -> PathBuf {
    // Without the variable there's nowhere of the user's own to save; the folder of this run at least works.
    let usual = || env::var_os("APPDATA").map_or_else(|| PathBuf::from(ID), |data| PathBuf::from(data).join(ID));
    after(DATA_DIR).unwrap_or_else(usual)
}

/// What a test put on the open tool's list.
pub fn added() -> Option<PathBuf> {
    after(ADD)
}

/// Names the one copy that may run at a time: one for each data folder, so a test runs beside the user's own.
pub fn instance() -> String {
    let Some(folder) = after(DATA_DIR) else { return ID.into() };
    let mut hash = DefaultHasher::new();
    folder.hash(&mut hash);
    format!("{ID}.t{:x}", hash.finish())
}

/// The arguments meant for Rune (`--scene`, `--snap`…): all but the app's own.
pub fn others() -> Vec<String> {
    let mut args = env::args().skip(1);
    let mut others = Vec::new();
    while let Some(arg) = args.next() {
        if arg == DATA_DIR || arg == ADD {
            args.next();
        } else if arg != start::HIDDEN && !pick::is_pick(&arg) {
            others.push(arg);
        }
    }
    others
}
