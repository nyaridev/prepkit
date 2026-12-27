//! Confirm: a question that needs an answer before anything else, in iro-ui's AlertDialog look.
// shortcut: iro-ui's own AlertDialog runs long text out of its box; use it again once its text wraps.

// ── Imports ───────────────────────────────
use iro_ui::paint::{Looks, decorate};
use iro_ui::rune::{El, IntoPressHandler, col, el, row};
use iro_ui::style::Look;
use iro_ui::{Button, Node, Variant, headless};

use crate::theme::plain;

// ── Types ─────────────────────────────────
pub struct Confirm {
    pub key: &'static str,
    pub title: String,
    pub description: String,
    pub cancel: &'static str,
    pub confirm: &'static str,
    /// Working on the answer: the confirm button spins and takes no press.
    pub busy: bool,
}

// ── Public API ────────────────────────────
impl Confirm {
    /// Opens it over the window; `cancel` closes it and `confirm` acts.
    pub fn build<M1: 'static, M2: 'static>(
        self,
        look: &Look,
        layer: &mut Vec<El>,
        cancel: impl IntoPressHandler<M1> + 'static,
        confirm: impl IntoPressHandler<M2> + 'static,
    ) {
        let node = Node::new(&["div", "iro-dialog", "iro-alert-dialog"]).attr("data-size", Some("sm"));
        let l = Looks::of(look.root(), node);
        let words = |node: Node, s: &str| {
            let part = l.part(node);
            decorate(col(), &part).child(plain(&part.rest, s).wrap())
        };
        let actions = l.part(Node::new(&["footer", "iro-alert-dialog-actions"]));
        let no = Button::new(self.cancel).key(format!("{}-cancel", self.key)).on_press(cancel);
        let yes = Button::new(self.confirm)
            .key(format!("{}-confirm", self.key))
            .variant(Variant::Danger)
            .loading(self.busy)
            .on_press(confirm);
        let panel = decorate(col(), &l)
            .child(words(Node::new(&["h2", "iro-dialog-title", "iro-alert-dialog-title"]), &self.title))
            .child(words(Node::new(&["p", "iro-alert-dialog-description"]), &self.description))
            .child(decorate(row(), &actions).child(no.build(&actions.rest)).child(yes.build(&actions.rest)));
        let scrim = Looks::of(look.root(), Node::new(&["div", "iro-dialog-backdrop"]));
        headless::AlertDialog::new(self.key)
            .into_dialog()
            .open(true)
            .scrim(decorate(el(), &scrim))
            .content(panel)
            .label(self.title)
            .description(self.description)
            .build(layer);
    }
}
