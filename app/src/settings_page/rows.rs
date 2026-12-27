//! Rows: a settings card, and one setting on one line of it: its name and what it does, then its control at the end.

// ── Imports ───────────────────────────────
use std::rc::Rc;

use iro_ui::rune::{El, Icon, col};
use iro_ui::style::Look;
use iro_ui::{Computed, ListItem, Panel, SectionTitle, Switch};

use crate::app::App;
use crate::theme::{px, unhovered};

/// A card with its title and its rows.
pub fn card(look: &Look, icon: &'static Icon, title: &str, rows: Vec<El>) -> El {
    let space = px(look, "--iro-space-3");
    // Wider by the rows' own inset, so names start with the title's icon and controls end where the card does.
    let list = col().mx(-space).mb(-space).children(rows);
    let title = SectionTitle::new(title).icon(icon).build(look);
    let inside = col().w_full().gap(px(look, "--iro-space-1")).items_stretch().child(title).child(list);
    unhovered(Panel::new().build(look, |_| inside).w_full())
}

/// A setting with any control; the control carries its own name.
pub fn setting<'a>(first: bool, label: &str, control: impl FnOnce(&Rc<Computed>) -> El + 'a) -> ListItem<'a> {
    let row = ListItem::new(label).actions(control);
    if first { row } else { row.follows(false) }
}

/// A setting that's on or off.
pub fn switch(look: &Look, first: bool, (label, hint): (&str, &str), on: bool, flip: fn(&mut App)) -> El {
    let name = label.to_string();
    let control = move |c: &Rc<Computed>| Switch::new(on).key(name.clone()).aria_label(name).on_toggle(flip).build(c);
    setting(first, label, control).description(hint).build(look)
}
