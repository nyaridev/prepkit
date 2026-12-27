//! The tools' pages, run without a window.

use iro_ui::rune::{Key, KeyEvent, Mods, Runtime};
use prepkit_core::audio::Mode;
use prepkit_core::batch::{FileResult, Status};
use prepkit_core::pixel_fix::Output;

use super::*;
use crate::fake::{self, window};
use crate::settings::FileView;

const COIN: &str = "C:/path/to/game/sprites/coin.png";

fn target(rt: &Runtime<App>) -> menu::Target {
    let bench = rt.state.tools.bench(Tool::PixelFix);
    let found = bench.groups[0].files.iter().find(|file| file.name == "coin.png").unwrap();
    menu::Target::File(found.path.clone())
}

#[test]
fn a_file_goes_by_its_button_and_a_folder_with_all_its_files() {
    let mut rt = window(fake::images());
    rt.click_by_role("button", "Take coin.png off the list");
    rt.frame(0.1);
    let bench = rt.state.tools.bench(Tool::PixelFix);
    assert_eq!(bench.count, 9);
    assert!(!bench.files().iter().any(|path| path.ends_with("coin.png")));
    rt.click_by_role("button", "Take sprites off the list");
    rt.frame(0.2);
    assert_eq!(rt.state.tools.bench(Tool::PixelFix).count, 1);
    rt.click_by_role("button", "Clear the list");
    rt.frame(0.3);
    assert!(rt.state.tools.bench(Tool::PixelFix).inputs.is_empty());
}

#[test]
fn nothing_leaves_the_list_while_its_running() {
    let mut rt = window(fake::running());
    let coin = target(&rt);
    rt.update(|s, _| {
        remove(s, Tool::PixelFix, &coin);
        clear(s, Tool::PixelFix);
    });
    assert_eq!(rt.state.tools.bench(Tool::PixelFix).count, 10);
    assert_eq!(rt.state.tools.running().unwrap(), "Pixel Fix has done 4 of 10 images.");
    rt.click("cancel");
    assert!(rt.state.tools.bench(Tool::PixelFix).run.is_stopping());
}

#[test]
fn a_right_click_on_a_file_offers_its_result_when_its_another_file() {
    let mut s = fake::running();
    let result =
        FileResult { output: Some("D:/fixed/coin.png".into()), ..FileResult::new(COIN.as_ref(), Status::Written, "") };
    s.tools.bench_mut(Tool::PixelFix).run.take(vec![result]);
    let mut rt = window(s);
    let coin = target(&rt);
    let (x, y) = rt.find(&menu::area(coin.path())).expect("the row");
    rt.secondary_down(x, y);
    rt.secondary_up(x, y);
    rt.frame(0.1);
    assert_eq!(rt.state.tools.menu.as_ref().map(|(target, _)| target), Some(&coin));
    rt.click_by_role("menuitem", "Show the result");
    rt.frame(0.2);
    assert!(rt.state.tools.menu.is_none() && rt.state.act.is_some());
}

#[test]
fn each_option_changes_what_a_run_would_do() {
    let mut rt = window(fake::images());
    rt.click_by_role("radio", "Folder");
    rt.frame(0.1);
    assert_eq!(rt.state.settings.pixel_fix.output, Output::Folder);
    // The folder's name unfolds first.
    rt.frame(1.0);
    rt.click("recursive");
    rt.frame(0.2);
    assert!(rt.state.settings.pixel_fix.recursive);
    rt.click_by_role("radio", "Grid");
    rt.frame(0.3);
    assert_eq!(rt.state.settings.view, FileView::Grid);
    rt.update(|s, _| {
        s.tools.fields.folder = iro_ui::rune::TextEdit::new("cl/ean?");
        options::poll(s);
    });
    assert_eq!(rt.state.settings.pixel_fix.folder, "clean");
    assert_eq!(rt.state.tools.fields.folder.text, "clean", "what Windows doesn't allow never shows");

    let mut rt = window(fake::sounds());
    rt.click_by_role("radio", "Peak");
    rt.frame(0.1);
    assert_eq!(rt.state.settings.audio.mode, Mode::Peak);
    rt.click("normalize");
    rt.frame(0.2);
    assert!(!rt.state.settings.audio.normalize);
    assert_eq!(blocked(&rt.state, Tool::AudioConvert), Some("Turn on Normalize or pick a format"));
    rt.update(|s, _| s.settings.audio.convert = Some("ogg".into()));
    assert_eq!(blocked(&rt.state, Tool::AudioConvert), None);
}

#[test]
fn an_outcome_narrows_the_list_to_its_files() {
    let mut s = fake::running();
    fake::finish(&mut s);
    let mut rt = window(s);
    rt.click("show-Failed");
    rt.frame(0.1);
    let bench = rt.state.tools.bench(Tool::PixelFix);
    assert_eq!((bench.show, bench.pieces.len()), (Some(Status::Failed), 2));
}

#[test]
fn keys_reach_the_tools() {
    let mut rt = window(fake::images());
    let press = |rt: &mut Runtime<App>, key| {
        let mods = Mods { cmd: true, ctrl: true, ..Mods::default() };
        rt.update(move |s, tx| assert!(crate::keys::press(s, &KeyEvent { key, mods }, tx)));
    };
    press(&mut rt, Key::Command('2'));
    assert_eq!(rt.state.settings.tool, Tool::AudioConvert);
    press(&mut rt, Key::Command('1'));
    press(&mut rt, Key::Enter);
    assert!(rt.state.tools.bench(Tool::PixelFix).run.is_running());
}

#[test]
fn ten_thousand_images_build_only_the_rows_in_view() {
    for view in [FileView::List, FileView::Grid] {
        let mut s = fake::many(10_000);
        s.settings.view = view;
        let rt = window(s);
        let files = &rt.state.tools.bench(Tool::PixelFix).groups[0].files;
        let built = |file: &files::File| rt.find(&menu::area(&file.path)).is_some();
        let count = files.iter().filter(|file| built(file)).count();
        assert!(built(&files[0]) && count < 100, "{count} are built");
    }
}
