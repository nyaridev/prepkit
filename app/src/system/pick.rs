//! Pick: what a right click on PrepKit's taskbar button offers: each tool, Settings and Quit. Windows draws that menu, and
//! starts the app again with an argument for what's picked; that start hands it to the running copy. The tray's menu picks
//! the same things.

// ── Imports ───────────────────────────────
use iro_ui::rune::{JumpItem, JumpList, set_jump_list};

use crate::config::INSTALLED;
use crate::tools::Tool;

// ── Constants ─────────────────────────────
/// What every argument here starts with, so nothing else takes it for its own.
const PICK: &str = "--pick=";
/// Each pick, its argument and its words.
const PICKS: [(Pick, &str, &str); 4] = [
    (Pick::Tool(Tool::PixelFix), "pixel-fix", "Pixel Fix"),
    (Pick::Tool(Tool::AudioConvert), "audio-convert", "Audio Convert"),
    (Pick::Settings, "settings", "Settings"),
    (Pick::Quit, "quit", "Quit PrepKit"),
];

// ── Types ─────────────────────────────────
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Tool(Tool),
    Settings,
    Quit,
}

// ── Public API ────────────────────────────
/// Whether an argument is one of the menu's.
pub fn is_pick(arg: &str) -> bool {
    arg.starts_with(PICK)
}

/// What a start with these arguments was for, when it came from the menu.
pub fn picked(args: impl IntoIterator<Item = String>) -> Option<Pick> {
    args.into_iter().find_map(|arg| {
        let asked = arg.strip_prefix(PICK)?;
        PICKS.iter().find(|(_, name, _)| *name == asked).map(|(pick, ..)| *pick)
    })
}

/// Fills the taskbar button's menu. A development run leaves it alone: its entries would start that build from the
/// installed app's button.
pub fn offer() {
    if !INSTALLED {
        return;
    }
    // Tasks, not a category of their own: Windows shows no categories while its "recently opened items" setting is off.
    let tasks = PICKS.iter().map(|(_, name, label)| JumpItem::new(*label, format!("{PICK}{name}")));
    set_jump_list(tasks.fold(JumpList::new(), JumpList::task));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_start_from_the_menu_says_what_was_picked() {
        let picked = |args: &[&str]| picked(args.iter().map(ToString::to_string));
        assert_eq!(picked(&["--hidden"]), None);
        assert_eq!(picked(&["--pick=audio-convert"]), Some(Pick::Tool(Tool::AudioConvert)));
        assert_eq!(picked(&["--hidden", "--pick=quit"]), Some(Pick::Quit));
        assert_eq!(picked(&["--pick=nonsense"]), None);
    }
}
