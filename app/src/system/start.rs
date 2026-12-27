//! Start: opening PrepKit, hidden, when the user signs in. The setting wins: saving it turns Windows' entry on or off, and
//! an installed build puts back an entry that got lost. A development run leaves Windows alone, so the entry never points
//! at it. The installer leaves its own box in a file the app takes once.

// ── Imports ───────────────────────────────
use std::fs;
use std::path::Path;

use iro_ui::rune::login_item::{LoginItemOptions, LoginItemStatus, set_enabled_with};

use crate::config::INSTALLED;

// ── Constants ─────────────────────────────
/// The argument Windows starts PrepKit with: open in the tray.
pub const HIDDEN: &str = "--hidden";
/// The entry's name, which the installer reads and removes too.
const ENTRY: &str = match option_env!("PREPKIT_TEST_ID") {
    Some(id) => id,
    None => "PrepKit",
};
/// Where the installer leaves its "Start PrepKit with Windows" box: `1` or `0`.
const CHOICE_FILE: &str = "start-with-system";

// ── Public API ────────────────────────────
/// Whether Windows started this run at sign-in.
pub fn at_sign_in() -> bool {
    std::env::args().any(|arg| arg == HIDDEN)
}

/// Makes Windows' start entry match `on`.
pub fn sync(on: bool) -> Result<(), String> {
    if !INSTALLED {
        return Ok(());
    }
    let entry = LoginItemOptions::new().app_id(ENTRY).display_name("PrepKit").arg(HIDDEN);
    match set_enabled_with(on, &entry) {
        // Turned off in Windows' own settings, which only the user can take back.
        Ok(LoginItemStatus::RequiresApproval) if on => {
            Err("Couldn't change Start with Windows: it's turned off for PrepKit in Windows' startup apps.".into())
        }
        Ok(_) => Ok(()),
        Err(error) => Err(format!("Couldn't change Start with Windows: {error}")),
    }
}

/// The installer's choice, if an install left one since the last start: read once, then removed.
pub fn take_installer_choice(dir: &Path) -> Option<bool> {
    let file = dir.join(CHOICE_FILE);
    let choice = fs::read_to_string(&file).ok()?;
    fs::remove_file(&file).ok()?;
    match choice.trim() {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_installers_choice_is_taken_once() {
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(take_installer_choice(folder.path()), None);
        for (text, choice) in [("1", Some(true)), ("0\r\n", Some(false)), ("maybe", None)] {
            fs::write(folder.path().join(CHOICE_FILE), text).unwrap();
            assert_eq!(take_installer_choice(folder.path()), choice, "{text}");
            assert_eq!(take_installer_choice(folder.path()), None, "it's gone after that");
        }
    }
}
