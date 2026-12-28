//! Shell: the whole window. The header, under it the notices, then the open tool or Settings.

mod confirm;
pub mod curtain;
mod header;
pub mod leaving;
mod notice;
pub mod text_menu;

// ── Imports ───────────────────────────────
use std::time::Duration;

use iro_ui::rune::{Cx, El, WakeKey, col, el, row};
use iro_ui::style::Look;
use iro_ui::{BannerTone, Button, ProgressBar, Size, Toaster, Variant, WindowDrop};

pub use header::HEIGHT;
pub use notice::Notice;

use crate::app::App;
use crate::theme::{self, color, plain, px, words};
use crate::update::{Step, install_button};
use crate::{motion, settings_page, tools};

// ── Constants ─────────────────────────────
/// The look at whether Windows snapped the window. One wait, moved on by each step of a resize.
const SNAPPED: WakeKey = WakeKey::new(0);

// ── Private helpers ───────────────────────
/// The newer version, its download or its error, and what to do about it; nothing until one is out, or once put off.
fn update(s: &App, look: &Look) -> Option<El> {
    let state = &s.update;
    let latest = state.offered()?;
    // The line and the error after it, or the download's bar under it.
    let notice = Notice::with(BannerTone::Accent, |c| {
        let line = plain(c, state.line(latest)).wrap();
        if let Some(Step::Downloading(done)) = state.step {
            let bar = ProgressBar::new(done).label("Downloading the update").build(c);
            return col().child(line).child(bar.w(px(c, "--iro-space-6") * 6.0));
        }
        let gaps = (px(c, "--iro-space-1"), px(c, "--iro-space-3"));
        let error = state.error.as_ref();
        let error = error.map(|e| words(c, e, "--iro-text-sm", "--iro-danger").wrap().selectable(true));
        row().flex_wrap().gaps(gaps.0, gaps.1).items_center().child(line).children(error)
    });
    let mut actions = vec![install_button(s)];
    if !state.busy() {
        let later = Button::new("Later").key("later").size(Size::Sm).variant(Variant::Ghost);
        actions.push(later.on_press(|s: &mut App| s.update.put_off = s.update.latest.clone()));
    }
    Some(notice.actions(actions).build(look).key("update"))
}

/// The window with the look's own round corners and a hairline along them, over the transparent one Windows gives it:
/// Windows draws no edge there (`system::edge`). Without a `radius` it's what it is.
fn corners(look: &Look, window: El, radius: f32) -> El {
    let line = el().radius(radius).border(1.0, color(look, "--iro-line-strong")).inert();
    let line = line.pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).key("hairline");
    let window = window.clip_rounded(radius).key("rounded");
    let edge = (radius > 0.0).then_some(line);
    el().w_full().h_full().child(window).children(edge)
}

// ── Public API ────────────────────────────
/// The window's view. Reading `cx.window_size()` runs it again at every step of a resize, which takes longer than laying
/// out what's there: so it's read only while something is open over the window, which can be as wide as that.
pub fn view(s: &App, cx: &mut Cx<App>) -> El {
    if s.follows_size.get() {
        let (width, height) = cx.window_size();
        iro_ui::set_viewport(width, height);
    }
    let look = theme::look(s.settings.look.theme, cx);
    let mut layer = Vec::new();

    let header = header::header(s, &look, cx.is_maximized(), &mut layer);
    let page = if s.in_settings {
        motion::page(&look, "settings-view", settings_page::view(s, &look))
    } else {
        let tool = s.settings.tool;
        motion::page(&look, tool.name(), tools::view(s, &look, tool, &mut layer))
    };
    let mut window = col()
        .w_full()
        .h_full()
        .child(header)
        .child(motion::fold(&look, "update-fold", update(s, &look)))
        .child(motion::fold(&look, "ffmpeg-fold", tools::ffmpeg::notice(s, &look)))
        .child(page);

    tools::menu::view(s, &look, &mut layer);
    leaving::dialog(s, &look, &mut layer);
    window = window.children(text_menu::view(s, &look, &mut layer));
    window = WindowDrop::new(&s.drop)
        .title(format!("Drop to add to {}", s.settings.tool.name()))
        .hint(s.settings.tool.extensions().join(" · "))
        .on_files(|s: &mut App| &mut s.drop, tools::drop)
        .build(&*look, window, &mut layer);
    Toaster::new("toasts", &s.toasts).on_change(|s: &mut App| &mut s.toasts, |_, _, _| {}).build(&*look, &mut layer);
    let open = !layer.is_empty();
    if open && !s.follows_size.get() {
        cx.window_size();
    }
    s.follows_size.set(open);
    let window = window.key("window").on_layout_any(move |[_, _, width, height], tx| {
        iro_ui::set_viewport(width, height);
        tx.live_only();
        // Windows says whether it snapped the window only once that's done.
        tx.wake_after_key(SNAPPED, Duration::from_millis(100));
    });
    let rounded = s.own_frame && !s.snapped && !cx.is_maximized();
    let radius = if rounded { px(&*look, "--iro-radius-2xl") } else { 0.0 };
    let window = corners(&look, iro_ui::root(&look, window, layer), radius);
    curtain::draw(s, &look, cx, radius, window)
}

#[cfg(test)]
mod tests;
