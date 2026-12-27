//! Options: what the two tools' option cards share: the card, a line of it, and the fields' typing.

// ── Imports ───────────────────────────────
use iro_ui::headless::{NumberFieldState, SelectState};
use iro_ui::rune::{El, Icon, TextEdit, col, row};
use iro_ui::style::Look;
use iro_ui::{DropState, Glyph, Panel, TextField, icons, tooltip};

use crate::app::App;
use crate::settings::{Settings, clean_name};
use crate::theme::{color, face, px, unhovered, words};

// ── State ─────────────────────────────────
/// The fields as they're being typed in.
pub struct Fields {
    pub folder: TextEdit,
    pub prefix: TextEdit,
    pub suffix: TextEdit,
    pub target: NumberFieldState,
    pub format: SelectState,
    pub zone: DropState,
}

impl Fields {
    pub fn new(settings: &Settings) -> Fields {
        Fields {
            folder: TextEdit::new(&settings.pixel_fix.folder),
            prefix: TextEdit::new(&settings.pixel_fix.prefix),
            suffix: TextEdit::new(&settings.audio.suffix),
            target: NumberFieldState::default(),
            format: SelectState::default(),
            zone: DropState::default(),
        }
    }
}

/// Takes what's typed into the options, without what Windows doesn't allow in a name.
pub fn poll(s: &mut App) {
    let (fields, settings) = (&mut s.tools.fields, &mut s.settings);
    for (typed, option) in [
        (&mut fields.folder, &mut settings.pixel_fix.folder),
        (&mut fields.prefix, &mut settings.pixel_fix.prefix),
        (&mut fields.suffix, &mut settings.audio.suffix),
    ] {
        if typed.text == *option {
            continue;
        }
        let clean = clean_name(&typed.text);
        if clean != typed.text {
            *typed = TextEdit::new(&clean);
        }
        *option = clean;
    }
}

// ── Public API ────────────────────────────
/// A card with its title, what's at the title's end, and its content.
pub fn card(look: &Look, icon: &'static Icon, title: &str, end: Option<El>, inside: El) -> El {
    let font = face(look, &[("font-size", "var(--iro-text-base)"), ("font-weight", "var(--iro-weight-strong)")]);
    let name = row()
        .gap(px(look, "--iro-space-2"))
        .items_center()
        .role("heading")
        .child(Glyph::new(icon).size(px(look, "--iro-control-icon-md")).build(look))
        .child(iro_ui::rune::text(title.to_string()).font(font).color(color(look, "--iro-fg")));
    let head = row()
        .w_full()
        .min_h(px(look, "--iro-control-sm"))
        .items_center()
        .justify_between()
        .gap(px(look, "--iro-space-2"))
        .child(name)
        .children(end);
    let all = col().w_full().gap(px(look, "--iro-space-3")).child(head).child(inside);
    unhovered(Panel::new().build(look, |_| all).w_full())
}

/// One option on a line: its name, with what it does as a tooltip, and its control at the end.
pub fn line(look: &Look, label: &str, help: &str, control: El) -> El {
    let name = words(look, label, "--iro-text-sm", "--iro-fg-2");
    let name = if help.is_empty() { name } else { tooltip(name, help) };
    row()
        .w_full()
        .min_h(px(look, "--iro-control-md") + px(look, "--iro-space-2"))
        .items_center()
        .justify_between()
        .gap(px(look, "--iro-space-3"))
        .child(name)
        .child(control)
}

/// How wide a field is beside its name.
pub fn field_width(look: &Look) -> f32 {
    px(look, "--iro-space-6") * 5.0
}

/// A field for a part of a file name.
pub fn name_field(look: &Look, key: &str, label: &str, typed: &TextEdit, of: fn(&mut Fields) -> &mut TextEdit) -> El {
    let field = TextField::new(key, typed).label(label).on_edit(move |s: &mut App| of(&mut s.tools.fields));
    row().w(field_width(look)).child(field.build(look).w_full())
}

/// A quiet line at the card's end that shows what the options come to.
pub fn example(look: &Look, before: &str, after: Option<&str>) -> El {
    let word = |s: &str| words(look, s, "--iro-text-xs", "--iro-fg-4");
    let arrow = || Glyph::new(&icons::ARROW_RIGHT).size(12.0).build(look).color(color(look, "--iro-fg-4"));
    row()
        .w_full()
        .gap(px(look, "--iro-space-1"))
        .items_center()
        .child(word(before))
        .children(after.map(|_| arrow().a11y_hidden()))
        .children(after.map(|after| word(after).truncate()))
}
