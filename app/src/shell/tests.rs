//! The window's own behavior, run without a window.

use iro_ui::rune::{Key, KeyEvent, Mods, Runtime, TitlebarAction};

use super::*;
use crate::fake::{self, window};
use crate::settings::Theme;
use crate::tools::Tool;

#[test]
fn the_header_switches_tools_and_settings_goes_back_to_the_same_one() {
    let mut rt = window(fake::app());
    rt.click_by_role("tab", "Audio Convert");
    assert_eq!(rt.state.settings.tool, Tool::AudioConvert);
    rt.frame(0.1);
    rt.click_by_role("button", "Settings");
    assert!(rt.state.in_settings);
    rt.frame(0.2);
    rt.click_by_role("button", "Settings");
    assert!(!rt.state.in_settings);
    assert_eq!(rt.state.settings.tool, Tool::AudioConvert);
}

#[test]
fn the_empty_header_moves_the_window_unless_windows_has_its_own_title_bar() {
    // Left and right of the tools.
    for (own_frame, x) in [(true, 250.0), (true, 600.0), (false, 250.0), (false, 600.0)] {
        let mut rt = window(App { own_frame, ..fake::app() });
        rt.pointer_move(x, 24.0);
        rt.pointer_down(x, 24.0);
        rt.pointer_move(x + 20.0, 24.0);
        assert_eq!(matches!(rt.take_titlebar_action(), Some(TitlebarAction::Drag)), own_frame, "at {x}");
    }
}

/// Where a part of the header is, from its left to its right edge.
fn across(rt: &Runtime<App>, key: &str) -> (f32, f32) {
    let ([x, _, width, _], _) = rt.presented(key).unwrap_or_else(|| panic!("no {key}"));
    (x, x + width)
}

#[test]
fn the_tools_stay_in_the_windows_middle() {
    for own_frame in [true, false] {
        let mut rt = window(App { own_frame, ..fake::app() });
        for width in [crate::MIN_SIZE.0, 1200.0, 2560.0] {
            rt.set_viewport((width, 800.0), 1.0);
            (0..3).for_each(|_| _ = rt.frame(0.1));
            let (left, right) = (across(&rt, "tools-Pixel Fix").0, across(&rt, "tools-Audio Convert").1);
            assert!(((left + right) / 2.0 - width / 2.0).abs() < 0.6, "{width}: from {left} to {right}");
            assert!(across(&rt, "brand").1 < left && right < across(&rt, "settings").0, "{width}: they overlap");
        }
    }
}

#[test]
fn a_drag_on_a_tool_leaves_the_tools_and_the_window_where_they_are() {
    let mut rt = window(fake::app());
    let before = across(&rt, "tools-Audio Convert");
    let x = (before.0 + before.1) / 2.0;
    rt.pointer_move(x, 24.0);
    rt.pointer_down(x, 24.0);
    for step in 1..10u8 {
        rt.pointer_move(x - 10.0 * f32::from(step), 24.0);
        rt.frame(0.02);
    }
    assert_eq!(across(&rt, "tools-Audio Convert"), before);
    assert!(rt.take_titlebar_action().is_none());
}

#[test]
fn the_tools_switch_by_the_arrow_keys() {
    let mut rt = window(fake::app());
    let press = |rt: &mut Runtime<App>, key| {
        rt.key(KeyEvent { key, mods: Mods::default() });
        rt.frame(0.1);
    };
    let focused = |rt: &Runtime<App>| rt.presented_focus_key().map(String::from);
    press(&mut rt, Key::Tab);
    assert_eq!(focused(&rt).as_deref(), Some("tools-Pixel Fix"));
    press(&mut rt, Key::Right);
    assert_eq!(rt.state.settings.tool, Tool::AudioConvert);
    assert_eq!(focused(&rt).as_deref(), Some("tools-Audio Convert"));
    press(&mut rt, Key::Left);
    assert_eq!(rt.state.settings.tool, Tool::PixelFix);
    // Past the tools to Settings, and back to them from there.
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Enter);
    assert!(rt.state.in_settings);
    rt.focus_by_role("tab", "Pixel Fix");
    press(&mut rt, Key::Enter);
    assert!(!rt.state.in_settings);
}

#[test]
fn a_right_click_on_the_header_opens_the_apps_own_menu() {
    let mut rt = window(fake::app());
    let open = |rt: &mut Runtime<App>| {
        rt.secondary_down(600.0, 24.0);
        rt.secondary_up(600.0, 24.0);
        rt.frame(0.1);
    };
    open(&mut rt);
    assert_eq!(rt.state.window_menu, Some((600.0, 24.0)));
    assert_eq!(rt.take_window_menu(), None, "Windows' own menu stays away");
    rt.click_by_role("menuitem", "Settings");
    rt.frame(0.1);
    assert!(rt.state.in_settings && rt.state.window_menu.is_none());
    open(&mut rt);
    rt.click_by_role("menuitem", "Minimize");
    assert!(rt.state.act.is_some());
}

#[test]
fn a_resize_draws_the_view_again_only_under_something_open() {
    let mut rt = window(fake::images());
    let resize = |rt: &mut Runtime<App>, width: f32| {
        let before = rt.stats.rebuilds;
        rt.set_viewport((width, 700.0), 1.0);
        rt.frame(0.01);
        let after = rt.stats.rebuilds;
        // While something fades out Rune draws the view at every step.
        (0..40).for_each(|i| _ = rt.frame(f64::from(i) / 40.0));
        after - before
    };
    // The first one after the window opened draws it once more.
    resize(&mut rt, 910.0);
    assert_eq!(resize(&mut rt, 860.0), 0);
    assert_eq!(resize(&mut rt, 760.0), 0);
    rt.update(|s, _| s.window_menu = Some((300.0, 24.0)));
    rt.frame(0.1);
    assert!(resize(&mut rt, 740.0) > 0);
}

#[test]
fn a_long_resize_leaves_no_more_waits_than_a_short_one() {
    let mut rt = window(fake::images());
    (0..40).for_each(|_| _ = rt.frame(0.025));
    for step in 0..30u8 {
        rt.set_viewport((900.0 - f32::from(step), 700.0), 1.0);
        rt.frame(0.003);
    }
    let mut waits = 0;
    while let Some(due) = rt.wake_deadline() {
        waits += 1;
        assert!(waits <= 30);
        // Just past it, as the clock rounds.
        rt.frame((due - rt.clock()).max(0.0) + 1e-6);
    }
    // The last step's, and one for the layout that follows it.
    assert!(waits <= 2, "{waits} waits");
}

#[test]
fn a_change_in_settings_shows_at_once_and_is_saved_once_it_settled() {
    let mut rt = window(App { in_settings: true, ..fake::app() });
    rt.poll = Some(crate::app::poll);
    rt.click("Close to tray");
    rt.frame(0.1);
    assert!(!rt.state.settings.preferences.close_to_tray);
    rt.click_by_role("radio", "Dark");
    rt.frame(0.1);
    assert_eq!(rt.state.settings.look.theme, Theme::Dark);
    assert!(crate::preferences::unsaved(&rt.state).is_some(), "more may change yet");
    rt.frame(1.0);
    assert!(crate::preferences::unsaved(&rt.state).is_none());
}

#[test]
fn later_hides_the_update() {
    let mut s = fake::app();
    (s.update.can_update, s.update.latest) = (true, Some("9.1.0".into()));
    let mut rt = window(s);
    rt.click_by_role("button", "Later");
    assert_eq!(rt.state.update.offered(), None);
}
