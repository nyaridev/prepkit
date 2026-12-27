//! Keys: what works from the keyboard anywhere in the window. Tab, arrows and Enter are the controls' own.

// ── Imports ───────────────────────────────
use iro_ui::rune::{Key, KeyEvent, Tx};

use crate::app::App;
use crate::shell::leaving;
use crate::tools::{self, Tool};

/// Does what a key asks for; false for one that isn't the app's.
pub fn press(s: &mut App, event: &KeyEvent, tx: &mut Tx) -> bool {
    // A question needs its answer first, and AltGr types letters.
    if !event.mods.cmd || event.mods.alt || s.leaving != leaving::State::Staying {
        return false;
    }
    match (&event.key, event.mods.shift) {
        (Key::Enter, false) if !s.in_settings => tools::start(s),
        (Key::Command(key), shift) => match (key.to_ascii_lowercase(), shift) {
            ('o', false) if !s.in_settings => tools::pick_files(s, tx),
            ('o', true) if !s.in_settings => tools::pick_folders(s, tx),
            ('1', false) => tools::show(s, Tool::PixelFix),
            ('2', false) => tools::show(s, Tool::AudioConvert),
            (',', false) => s.in_settings = !s.in_settings,
            _ => return false,
        },
        _ => return false,
    }
    true
}
