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
fn adding_nothing_a_tool_can_use_says_so_and_leaves_the_list_empty() {
    let mut rt = window(fake::app());
    rt.update(|s, tx| {
        add(s, Tool::PixelFix, vec!["D:/notes.txt".into()]);
        listed(s, Tool::PixelFix, Ok(Vec::new()), tx);
    });
    rt.frame(0.1);
    assert!(rt.state.tools.bench(Tool::PixelFix).inputs.is_empty());
    assert!(rt.find("first").is_some(), "files can be dropped again");
}

#[test]
fn a_crash_leaves_nothing_reading_or_running() {
    let mut rt = window(fake::app());
    rt.update(|s, tx| {
        add(s, Tool::PixelFix, vec!["D:/sprites".into()]);
        s.tools.bench_mut(Tool::PixelFix).listing = true;
        listed(s, Tool::PixelFix, Err("It crashed.".into()), tx);
    });
    rt.frame(0.1);
    assert!(!rt.state.tools.bench(Tool::PixelFix).listing);
    assert!(rt.find("first").is_some(), "files can be dropped again");

    let mut rt = window(fake::running());
    rt.update(|s, tx| run::ended(s, Tool::PixelFix, Err("It crashed.".into()), tx));
    rt.frame(0.1);
    let bench = rt.state.tools.bench(Tool::PixelFix);
    assert_eq!((rt.state.tools.running(), bench.run.ended), (None, Some(run::End::Stopped)));
    assert_eq!((bench.run.done(), bench.count), (4, 10), "what it did stays");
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

/// Clicks the folder of sprites and draws half a second: where the line under it is in each frame.
fn fold_sprites(rt: &mut Runtime<App>, below: &str) -> Vec<f32> {
    let y = |rt: &Runtime<App>, path: &str| rt.find(&menu::area(path.as_ref())).map(|(_, y)| y);
    let mut at = vec![y(rt, below).expect("the line under the folder")];
    rt.click("group-sprites");
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
        at.extend(y(rt, below));
    }
    at
}

#[test]
fn a_folder_eases_open_and_shut() {
    for view in [FileView::List, FileView::Grid] {
        let mut s = fake::images();
        s.settings.view = view;
        let mut rt = window(s);
        rt.poll = Some(crate::app::poll);
        rt.frame(0.1);
        let shut = fold_sprites(&mut rt, "C:/path/to/game/fonts");
        let open = fold_sprites(&mut rt, "C:/path/to/game/fonts");
        let far = shut[0] - shut[30];
        assert!(far > 100.0, "{view:?}: what's under the folder moves by {far}");
        assert!((open[30] - shut[0]).abs() < 0.5, "{view:?}: it opens to {}, not {}", open[30], shut[0]);
        for (what, at) in [("shut", &shut), ("open", &open)] {
            let steps: Vec<f32> = at.windows(2).map(|two| (two[1] - two[0]) / far).collect();
            assert!(steps.iter().all(|step| step.abs() < 0.4), "{view:?}: it jumps {what}: {at:?}");
            let back = |step: &f32| if what == "shut" { *step > 0.001 } else { *step < -0.001 };
            assert!(!steps.iter().any(back), "{view:?}: it turns back on its way {what}: {at:?}");
        }
    }
}

#[test]
fn a_folder_of_thousands_turns_back_halfway() {
    for view in [FileView::List, FileView::Grid] {
        let mut s = fake::many(10_000);
        s.settings.view = view;
        let mut rt = window(s);
        rt.poll = Some(crate::app::poll);
        let high = |rt: &Runtime<App>| {
            let line = ["folding-0", "under-folding-0"].into_iter().find_map(|key| rt.presented(key));
            line.map(|([_, _, _, high], _)| high)
        };
        let draw = |rt: &mut Runtime<App>, frames| -> Vec<f32> {
            let step = |_| {
                rt.frame(1.0 / 240.0);
                high(rt)
            };
            (0..frames).filter_map(step).collect()
        };
        // As a click does, without the moment one takes here.
        let turn = |rt: &mut Runtime<App>| {
            rt.update(|s, tx| {
                fold(s, Tool::PixelFix, "C:/path/to/game/sprites".as_ref());
                tx.animated();
            });
        };
        draw(&mut rt, 5);
        turn(&mut rt);
        let mut at = draw(&mut rt, 24);
        let (whole, least) = (at[0], at[at.len() - 1]);
        assert!(whole < 2000.0, "{view:?}: only what fits moves, not {whole} points");
        assert!(least < whole * 0.7, "{view:?}: it's on its way: {at:?}");
        turn(&mut rt);
        at.extend(draw(&mut rt, 160));
        let jumps = at.windows(2).any(|two| (two[1] - two[0]).abs() > whole * 0.12);
        assert!(!jumps, "{view:?}: it jumps: {at:?}");
        assert!((at[at.len() - 1] - whole).abs() < 0.5, "{view:?}: it's open again: {at:?}");
        assert_eq!(high(&rt), None, "{view:?}: the files' own lines are back");
        assert_eq!(rt.state.tools.bench(Tool::PixelFix).pieces.len(), 10_001);
    }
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

/// Times frames without a window: `cargo test --release -- --ignored how_long --nocapture`. A 144 Hz screen shows one
/// every 6.9 ms, and the graphics card's part comes on top.
#[test]
#[ignore = "a benchmark"]
fn how_long_frames_take() {
    let show = |what: &str, mut times: Vec<f64>| {
        times.sort_by(f64::total_cmp);
        let at = |share: f64| times[(times.len() as f64 * share) as usize] * 1e3;
        println!("{what:28} median {:.2} ms, 99th in 100 {:.2} ms, longest {:.2} ms", at(0.5), at(0.99), at(0.9999));
    };
    let time = |rt: &mut Runtime<App>| {
        let began = std::time::Instant::now();
        rt.frame(1.0 / 144.0);
        began.elapsed().as_secs_f64()
    };
    for (name, view) in [("list", FileView::List), ("grid", FileView::Grid)] {
        let mut s = fake::many(10_000);
        s.settings.view = view;
        let mut rt = window(s);
        rt.poll = Some(crate::app::poll);
        (0..50).for_each(|_| _ = time(&mut rt));
        let scrolled = (0..1500).map(|_| {
            rt.wheel(300.0, 400.0, -60.0);
            time(&mut rt)
        });
        show(&format!("scrolling the {name}"), scrolled.collect());
        let resized = (0..600).map(|i| {
            let step = if i < 300 { i } else { 600 - i } as f32;
            rt.set_viewport((800.0 + step, 600.0 + step / 2.0), 1.0);
            time(&mut rt)
        });
        show(&format!("resizing the {name}"), resized.collect());
    }
    let mut s = fake::many(10_000);
    let files = s.tools.bench(Tool::PixelFix).files();
    s.tools.bench_mut(Tool::PixelFix).run.begin(files.len());
    let mut rt = window(s);
    let running = files.chunks(20).map(|some| {
        let results = some.iter().map(|path| FileResult::new(path, Status::Written, "Fixed")).collect();
        rt.update(|s, _| s.tools.bench_mut(Tool::PixelFix).run.take(results));
        time(&mut rt)
    });
    show("results of 10,000 images", running.collect());
}
