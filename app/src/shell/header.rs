//! Header: the mark and the name at the left, the tools in the window's middle, Settings and the window buttons at the
//! right. It has no fill or line, and it's the title bar: its empty parts move the window, and a right click there opens
//! the window's menu in the app's own look.

// ── Imports ───────────────────────────────
use iro_ui::rune::{El, Icon, Tx, icon, row, text};
use iro_ui::style::Look;
use iro_ui::{ContextMenu, IconButton, MenuAction, MenuEntry, Tab, Tabs, TabsVariant, icons};

use super::{curtain, leaving};
use crate::app::App;
use crate::theme::{color, face, px};
use crate::tools::{self, Tool};

// ── Constants ─────────────────────────────
/// The header's height in points: a button and the room above and below it.
pub const HEIGHT: f32 = 48.0;
const QUIT: &str = "Quit PrepKit";

/// Pip, the brand mark, drawn in the color it's given.
static MARK: Icon = Icon::svg("pip", include_str!("../../../assets/brand/icon.svg"));

/// The window buttons' drawings, which iro-ui's set doesn't have.
macro_rules! glyph {
    ($name:literal, $path:literal) => {
        Icon {
            name: $name,
            view: 24.0,
            body: concat!(
                "<path fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" ",
                "stroke-linejoin=\"round\" d=\"",
                $path,
                "\"/>"
            ),
        }
    };
}
static MINIMIZE: Icon = glyph!("window-minimize", "M6 12h12");
static MAXIMIZE: Icon =
    glyph!("window-maximize", "M8 6h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2Z");
static RESTORE: Icon = glyph!(
    "window-restore",
    "M7 9h6a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2v-6a2 2 0 0 1 2-2ZM9 9V7a2 2 0 0 1 2-2h6a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2h-2"
);

// ── Private helpers ───────────────────────
fn brand(look: &Look) -> El {
    let font = face(
        look,
        &[("font-family", "var(--iro-font-display)"), ("font-size", "var(--iro-text-lg)"), ("font-weight", "600")],
    );
    row()
        .gap(px(look, "--iro-space-2"))
        .items_center()
        .child(icon(&MARK, px(look, "--iro-space-4")).color(color(look, "--iro-fg")).a11y_hidden())
        .child(text("PrepKit").font(font).color(color(look, "--iro-fg")))
        .key("brand")
}

/// The tools to switch between; none of them is picked in Settings.
fn switcher(s: &App, look: &Look, layer: &mut Vec<El>) -> El {
    let tabs = Tool::ALL.map(|tool| Tab::new(tool.name(), tool.name()).icon(tool.icon()));
    let now = if s.in_settings { "" } else { s.settings.tool.name() };
    let pick = |s: &mut App, picked: &str| {
        if let Some(tool) = Tool::ALL.into_iter().find(|tool| tool.name() == picked) {
            tools::show(s, tool);
        }
    };
    Tabs::new("tools", &tabs, now).variant(TabsVariant::Nav).label("Tool").on_pick(pick).build(look, layer)
}

/// What's left or right of the tools. Both take the same width, whatever is in them, so the tools stay in the middle:
/// padding goes on what's inside, as a side's own would make it wider.
fn side() -> El {
    row().grow(1.0).flex_basis(0.0).min_w(0.0).items_center()
}

fn window_button(look: &Look, glyph: &'static Icon, label: &str, act: fn(&mut App, &mut Tx)) -> El {
    IconButton::new(glyph, label).key(format!("window-{}", label.to_lowercase())).on_press(act).build(look)
}

/// `bar` with the window's menu on a right click.
fn with_menu(s: &App, look: &Look, maximized: bool, bar: El, layer: &mut Vec<El>) -> El {
    let action = |label: &str, icon| MenuEntry::Action(MenuAction::new(label).icon(icon));
    let resize = if maximized { action("Restore down", &RESTORE) } else { action("Maximize", &MAXIMIZE) };
    let mut entries = vec![resize, action("Minimize", &MINIMIZE), MenuEntry::Separator];
    let elsewhere = Tool::ALL.into_iter().filter(|tool| s.in_settings || *tool != s.settings.tool);
    entries.extend(elsewhere.map(|tool| action(tool.name(), tool.icon())));
    if !s.in_settings {
        entries.push(action("Settings", &icons::SETTINGS));
    }
    entries.push(MenuEntry::Separator);
    entries.push(MenuEntry::Action(MenuAction::new("Close").icon(&icons::CLOSE).shortcut("Alt F4")));
    // Closing only hides the window then.
    if s.settings.preferences.close_to_tray {
        entries.push(action(QUIT, &icons::POWER));
    }
    let choose = |s: &mut App, picked: &str| match picked {
        "Settings" => s.in_settings = true,
        "Minimize" => s.act = Some(Box::new(curtain::minimize)),
        "Close" => s.act = Some(Box::new(curtain::close)),
        QUIT => s.act = Some(Box::new(leaving::quit)),
        "Maximize" | "Restore down" => s.act = Some(Box::new(|_, tx| tx.toggle_maximized())),
        _ => {
            if let Some(tool) = Tool::ALL.into_iter().find(|tool| tool.name() == picked) {
                tools::show(s, tool);
            }
        }
    };
    ContextMenu::new("header", &entries, s.window_menu, bar)
        .on_choose(|s: &mut App, at| s.window_menu = at, choose)
        .build(look, layer)
        // Tab goes past it to its buttons.
        .focusable(false)
}

// ── Public API ────────────────────────────
/// The bar across the top of the window.
pub fn header(s: &App, look: &Look, maximized: bool, layer: &mut Vec<El>) -> El {
    let mut end = row().gap(px(look, "--iro-space-1")).items_center().child(
        IconButton::new(&icons::SETTINGS, "Settings")
            .key("settings")
            .active(s.in_settings)
            // A second click goes back to the tool.
            .on_press(|s: &mut App| s.in_settings = !s.in_settings)
            .build(look),
    );
    if s.own_frame {
        end = end
            .child(window_button(look, &MINIMIZE, "Minimize", curtain::minimize))
            .child(if maximized {
                window_button(look, &RESTORE, "Restore down", |_, tx| tx.toggle_maximized())
            } else {
                window_button(look, &MAXIMIZE, "Maximize", |_, tx| tx.toggle_maximized())
            })
            .child(window_button(look, &icons::CLOSE, "Close", curtain::close));
    }
    let bar = row()
        .w_full()
        .h(HEIGHT)
        .items_center()
        .gap(px(look, "--iro-space-4"))
        .child(side().child(brand(look).pl(px(look, "--iro-space-4"))))
        .child(switcher(s, look, layer))
        // The buttons sit as far from the window's right edge as from its top.
        .child(side().justify_end().child(end.pr(px(look, "--iro-space-2"))));
    // Windows' own title bar has Windows' menu.
    if s.own_frame { with_menu(s, look, maximized, bar.window_drag(), layer) } else { bar }
}
