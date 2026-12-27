//! Progress: a tool's button, and how its run goes: a bar, how many files are done, and a chip for each kind of outcome
//! that narrows the list to those files.

// ── Imports ───────────────────────────────
use iro_ui::rune::{El, col, row};
use iro_ui::style::Look;
use iro_ui::{Button, Chip, ChipSize, Panel, ProgressBar, ProgressTone, Size, Variant, tooltip};
use prepkit_core::batch::Status;

use super::run::{End, Run};
use super::{Tool, blocked, counted, list, start};
use crate::app::App;
use crate::motion;
use crate::theme::{px, unhovered, words};

// ── Private helpers ───────────────────────
fn verb(tool: Tool) -> &'static str {
    if tool == Tool::PixelFix { "Fix" } else { "Convert" }
}

/// How the run goes, in a few words.
fn standing(run: &Run, tool: Tool) -> String {
    match run.ended {
        None if run.is_stopping() => "Stopping after the files at hand…".into(),
        None => format!("{} of {}", run.done(), counted(run.total, tool)),
        Some(_) if run.total == 0 => "Nothing to do".into(),
        Some(End::Stopped) => format!("Stopped at {} of {}", run.done(), counted(run.total, tool)),
        Some(End::Done) => format!("Done with {}", counted(run.total, tool)),
    }
}

/// The outcomes so far, each pressable to see only its files.
fn outcomes(s: &App, look: &Look, tool: Tool) -> El {
    let bench = s.tools.bench(tool);
    let chips = list::OUTCOMES.iter().filter(|outcome| bench.run.count(outcome.status) > 0).map(|outcome| {
        let status = outcome.status;
        Chip::new(outcome.name)
            .key(format!("show-{}", outcome.name))
            .icon(outcome.icon)
            .count(bench.run.count(status))
            .size(ChipSize::Sm)
            .selected(bench.show == Some(status))
            .on_press(move |s: &mut App| s.tools.bench_mut(tool).show_only(status))
            .build(look)
            .key(outcome.name)
    });
    row().w_full().flex_wrap().gap(px(look, "--iro-space-1")).children(chips)
}

fn run_of(s: &App, look: &Look, tool: Tool) -> Option<El> {
    let run = &s.tools.bench(tool).run;
    if !run.is_running() && run.ended.is_none() {
        return None;
    }
    let share = if run.total == 0 { 1.0 } else { run.done() as f32 / run.total as f32 };
    let tone = match run.ended {
        Some(End::Done) if run.count(Status::Failed) > 0 => ProgressTone::Danger,
        Some(End::Done) => ProgressTone::Success,
        _ => ProgressTone::Accent,
    };
    let bar = ProgressBar::new(Some(share)).tone(tone).label(tool.name()).build(look).w_full();
    let standing = words(look, standing(run, tool), "--iro-text-sm", "--iro-fg-2").role("status");
    let inside = col()
        .w_full()
        .gap(px(look, "--iro-space-2"))
        .pb(px(look, "--iro-space-3"))
        .child(standing)
        .child(bar)
        .child(outcomes(s, look, tool));
    Some(inside)
}

fn button(s: &App, look: &Look, tool: Tool) -> El {
    let bench = s.tools.bench(tool);
    if bench.run.is_running() {
        let stop = Button::new("Cancel").key("cancel").size(Size::Lg).loading(bench.run.is_stopping());
        return stop.on_press(move |s: &mut App| s.tools.bench_mut(tool).run.stop()).build(look).w_full();
    }
    let label = match bench.count {
        0 => format!("{} {}", verb(tool), tool.kind().to_lowercase()),
        count => format!("{} {}", verb(tool), counted(count, tool)),
    };
    let why = blocked(s, tool);
    let go = Button::new(label).key("start").size(Size::Lg).variant(Variant::Primary).disabled(why.is_some());
    tooltip(go.on_press(|s: &mut App| start(s)).build(look), why.unwrap_or("Ctrl+Enter")).w_full()
}

// ── Public API ────────────────────────────
/// The card with the run and its button.
pub fn card(s: &App, look: &Look, tool: Tool) -> El {
    let run = motion::fold(look, "run-fold", run_of(s, look, tool));
    unhovered(Panel::new().build(look, |_| col().w_full().child(run).child(button(s, look, tool))).w_full())
}
