//! Settings page: how the window looks, what starting and closing do, and About with the app's own updates. Each tool's
//! options are on its own page.

mod rows;

// ── Imports ───────────────────────────────
use std::rc::Rc;

use iro_ui::rune::{El, ScrollSpec, col, row};
use iro_ui::style::Look;
use iro_ui::{Button, Computed, ProgressBar, Segmented, SegmentedOption, SegmentedSize, Size, icons};

use crate::app::App;
use crate::preferences::{set, set_look, start_with_system};
use crate::settings::Theme;
use crate::theme::{px, unhovered, words};
use crate::update::{self, Step};
use rows::{card, setting, switch};

// ── Constants ─────────────────────────────
const THEMES: [(&str, Theme); 3] = [("System", Theme::System), ("Light", Theme::Light), ("Dark", Theme::Dark)];

// ── Cards ─────────────────────────────────
fn look_card(s: &App, look: &Look) -> El {
    let saved = &s.settings.look;
    let now = THEMES.iter().find(|(_, theme)| *theme == saved.theme).map_or("", |(name, _)| name);
    let theme = setting(true, "Theme", |c| {
        let options = THEMES.map(|(name, _)| SegmentedOption::new(name, name));
        let pick = |s: &mut App, picked: &str| {
            if let Some((_, theme)) = THEMES.iter().find(|(name, _)| *name == picked) {
                s.settings.look.theme = *theme;
            }
        };
        let switch = Segmented::new("theme", &options, now).size(SegmentedSize::Sm).label("Theme").on_pick(pick);
        let mut switch = switch.build(c);
        // Its tray, around the options.
        if let Some(tray) = switch.children.pop() {
            switch.children.push(unhovered(tray));
        }
        switch
    });
    let words = ("Use Windows' title bar", "Applies after a restart.");
    let frame = switch(look, false, words, saved.native_frame, |s| {
        set_look(s, |look| look.native_frame = !look.native_frame);
    });
    card(look, &icons::PALETTE, "Look", vec![theme.build(look), frame])
}

fn starting_card(s: &App, look: &Look) -> El {
    let now = &s.settings.preferences;
    let opens = if now.close_to_tray { "Opens in the tray." } else { "Opens minimized." };
    let start = switch(look, true, ("Start with Windows", opens), now.start_with_system, |s| {
        start_with_system(s, !s.settings.preferences.start_with_system);
    });
    let keeps = "Closing the window keeps PrepKit running. Quit from the tray icon's menu.";
    let close = switch(look, false, ("Close to tray", keeps), now.close_to_tray, |s| {
        set(s, |preferences| preferences.close_to_tray = !preferences.close_to_tray);
    });
    card(look, &icons::APP_WINDOW, "Starting and closing", vec![start, close])
}

fn about_card(s: &App, look: &Look) -> El {
    let state = &s.update;
    let gap = px(look, "--iro-space-2");
    let buttons = |c: &Rc<Computed>| {
        if !state.can_update {
            return row();
        }
        let check = Button::new("Check now")
            .key("check-update")
            .size(Size::Sm)
            .icon(&icons::REFRESH)
            .loading(state.step == Some(Step::Checking))
            .disabled(state.step.is_some())
            .on_press(update::check);
        let install = state.latest.is_some().then(|| update::install_button(s).icon(&icons::ARROW_UP_CIRCLE).build(c));
        row().gap(gap).child(check.build(c)).children(install)
    };
    let line = |_: &Rc<Computed>| {
        let failed = state.error.is_some() && state.step.is_none();
        let tone = if failed { "--iro-danger" } else { "--iro-fg-3" };
        let line = words(look, state.standing(), "--iro-text-xs", tone).wrap().selectable(true);
        let bar = match state.step {
            Some(Step::Downloading(done)) => Some(ProgressBar::new(done).label("Downloading the update").build(look)),
            _ => None,
        };
        col().gap(gap).child(line).children(bar.map(|bar| bar.w(px(look, "--iro-space-6") * 10.0)))
    };
    let about = setting(true, &format!("PrepKit {}", state.current), buttons).description_more(line).build(look);
    let words = ("Check for updates", "At start and every 6 hours.");
    let checks = switch(look, false, words, s.settings.preferences.check_for_updates, |s| {
        set(s, |preferences| preferences.check_for_updates = !preferences.check_for_updates);
    });
    card(look, &icons::INFO, "About", vec![about, checks])
}

// ── Public API ────────────────────────────
pub fn view(s: &App, look: &Look) -> El {
    let gap = px(look, "--iro-space-4");
    let cards = [look_card(s, look), starting_card(s, look), about_card(s, look)];
    let column = col().max_w(px(look, "--iro-space-6") * 26.0).grow(1.0).flex_basis(0.0).gap(gap).children(cards);
    let middle = row().w_full().justify_center().px(gap).pb(gap).child(column);
    // The page is what's keyed for its motion, so the scrolled part is inside it.
    let scrolled = col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).key("settings-page").child(middle);
    col().w_full().grow(1.0).min_h(0.0).child(scrolled)
}
