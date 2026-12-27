//! Fake: the window on made-up data, for pictures (`--scene`) and tests. Nothing here reads or writes the disk.

// ── Imports ───────────────────────────────
use std::path::{Path, PathBuf};

use iro_ui::rune::Pixels;
use prepkit_core::batch::{FileResult, Status};
use prepkit_core::ffmpeg::{FfmpegInfo, InstallProgress, Stage};
use prepkit_core::pixel_fix::Output;

use crate::app::{App, Jobs, Scene};
use crate::settings::{FileView, Settings, Theme};
use crate::shell::{curtain, leaving};
use crate::tools::files::{File, Group};
use crate::tools::menu::Target;
use crate::tools::run::End;
use crate::tools::{Tool, ffmpeg};
use crate::update::Step;

// ── Constants ─────────────────────────────
const SPRITES: &str = "C:/path/to/game/sprites";
const SOUNDS: &str = "C:/path/to/game/sounds";

pub const SCENES: &[Scene] = &[
    ("empty", |s| *s = app()),
    ("empty-dark", |s| *s = dark(app())),
    ("images", |s| *s = images()),
    ("images-dark", |s| *s = dark(images())),
    ("grid", |s| *s = grid()),
    ("grid-dark", |s| *s = dark(grid())),
    ("folder-options", |s| {
        *s = images();
        s.settings.pixel_fix.output = Output::Folder;
    }),
    ("reading", |s| {
        *s = app();
        let bench = s.tools.bench_mut(Tool::PixelFix);
        bench.add(vec![SPRITES.into()]);
        bench.listing = true;
    }),
    ("running", |s| *s = running()),
    ("running-dark", |s| *s = dark(running())),
    ("stopping", |s| {
        *s = running();
        s.tools.stop();
    }),
    ("done", |s| *s = done()),
    ("done-dark", |s| *s = dark(done())),
    ("done-grid", |s| {
        *s = done();
        s.settings.view = FileView::Grid;
    }),
    ("failed-only", |s| {
        *s = done();
        s.tools.bench_mut(Tool::PixelFix).show_only(Status::Failed);
    }),
    ("sounds", |s| *s = sounds()),
    ("sounds-dark", |s| *s = dark(sounds())),
    ("no-ffmpeg", |s| *s = without_ffmpeg(ffmpeg::State::Missing(None))),
    ("no-ffmpeg-dark", |s| *s = dark(without_ffmpeg(ffmpeg::State::Missing(None)))),
    ("ffmpeg-failed", |s| {
        *s =
            without_ffmpeg(ffmpeg::State::Missing(Some("Couldn't download ffmpeg: no answer from the server.".into())));
    }),
    ("ffmpeg-installing", |s| {
        let at = InstallProgress { stage: Stage::Downloading, downloaded: 84 << 20, total: Some(205 << 20) };
        *s = without_ffmpeg(ffmpeg::State::Installing(Some(at)));
    }),
    ("file-menu", |s| *s = with_menu(done(), Target::File(Path::new(SPRITES).join("coin.png").into()))),
    ("file-menu-dark", |s| *s = dark(with_menu(done(), Target::File(Path::new(SPRITES).join("coin.png").into())))),
    ("folder-menu", |s| *s = with_menu(images(), Target::Folder(SPRITES.into()))),
    ("window-menu", |s| {
        *s = images();
        s.window_menu = Some((520.0, 24.0));
    }),
    ("window-menu-dark", |s| {
        *s = dark(images());
        s.window_menu = Some((520.0, 24.0));
    }),
    ("settings", |s| *s = in_settings()),
    ("settings-dark", |s| *s = dark(in_settings())),
    ("update", |s| *s = updating(None)),
    ("update-downloading", |s| *s = dark(updating(Some(Step::Downloading(Some(0.4)))))),
    ("leaving", |s| {
        *s = running();
        leaving::asks(s);
    }),
    ("leaving-dark", |s| {
        *s = dark(running());
        leaving::asks(s);
    }),
    ("native", |s| {
        *s = images();
        s.own_frame = false;
    }),
    // The window on its way open, and on its way out.
    ("opening", |s| {
        *s = dark(images());
        s.curtain = curtain::State::away();
    }),
    ("closing", |s| {
        *s = dark(images());
        s.act = Some(Box::new(curtain::close));
    }),
    ("many", |s| *s = many(10_000)),
    ("many-grid", |s| {
        *s = many(10_000);
        s.settings.view = FileView::Grid;
    }),
];

// ── Private helpers ───────────────────────
fn dark(mut s: App) -> App {
    s.settings.look.theme = Theme::Dark;
    s
}

/// A round sprite in a hue of its own, soft at its edge, on nothing.
fn sprite(i: usize) -> Pixels {
    const SIDE: usize = 64;
    let hue = i as f32 * 0.9;
    let tone = |shift: f32| (((hue + shift).sin() * 0.35 + 0.6) * 255.0) as u8;
    let (r, g, b) = (tone(0.0), tone(2.1), tone(4.2));
    let rgba = (0..SIDE * SIDE).flat_map(|at| {
        let (x, y) = ((at % SIDE) as f32 - 31.5, (at / SIDE) as f32 - 31.5);
        let edge = 26.0 - (x * x + y * y).sqrt();
        let light = if x + y < -12.0 { 24 } else { 0 };
        [
            r.saturating_add(light),
            g.saturating_add(light),
            b.saturating_add(light),
            (edge.clamp(0.0, 1.0) * 255.0) as u8,
        ]
    });
    Pixels::from_rgba(SIDE as u32, SIDE as u32, rgba.collect())
}

fn file(root: &str, inside: &str, name: &str) -> File {
    let path = Path::new(root).join(inside).join(name);
    File { path: path.into(), name: name.into(), inside: inside.into() }
}

fn put(s: &mut App, tool: Tool, groups: Vec<Group>) {
    if tool == Tool::PixelFix {
        let pictures: Vec<_> = (0..8).map(sprite).collect();
        for (i, file) in groups.iter().flat_map(|group| &group.files).enumerate() {
            s.tools.thumbs.pretend(&file.path, &pictures[i % pictures.len()]);
        }
    }
    let bench = s.tools.bench_mut(tool);
    let loose = groups.iter().filter(|group| group.root.is_none()).flat_map(|group| &group.files);
    let mut inputs: Vec<PathBuf> = groups.iter().filter_map(|group| group.root.clone()).collect();
    inputs.extend(loose.map(|file| file.path.to_path_buf()));
    bench.add(inputs);
    bench.found(groups);
}

fn grid() -> App {
    let mut s = images();
    s.settings.view = FileView::Grid;
    s
}

fn in_settings() -> App {
    let mut s = app();
    s.in_settings = true;
    (s.update.can_update, s.update.checked) = (true, true);
    s
}

fn updating(step: Option<Step>) -> App {
    let mut s = images();
    s.update.can_update = true;
    s.update.latest = Some("9.1.0".into());
    s.update.step = step;
    s
}

fn without_ffmpeg(state: ffmpeg::State) -> App {
    let mut s = sounds();
    s.tools.ffmpeg = state;
    s
}

fn with_menu(mut s: App, target: Target) -> App {
    s.tools.menu = Some((target, (220.0, 190.0)));
    s
}

// ── Public API ────────────────────────────
/// The window as it first opens.
pub fn app() -> App {
    let mut settings = Settings::default();
    settings.look.theme = Theme::Light;
    let mut s = App::new(Jobs::default(), settings, true);
    s.update.current = "9.0.0";
    s
}

/// A folder of images with another inside it, an empty one, and an image added by itself.
pub fn images() -> App {
    let mut s = app();
    let names = ["coin.png", "gem.png", "heart.png", "key.png", "potion.png", "shield.png", "star.png"];
    let mut files: Vec<File> = names.iter().map(|name| file(SPRITES, "", name)).collect();
    files.push(file(SPRITES, "enemies", "slime.png"));
    files.push(file(SPRITES, "enemies", "a-very-long-name-for-a-small-bat-with-both-its-wings-open.png"));
    let empty = "C:/path/to/game/fonts";
    let groups = vec![
        Group { root: Some(SPRITES.into()), name: "sprites".into(), files },
        Group { root: Some(empty.into()), name: "fonts".into(), files: Vec::new() },
        Group { root: None, name: "Files".into(), files: vec![file("D:/downloads", "", "logo.png")] },
    ];
    put(&mut s, Tool::PixelFix, groups);
    s
}

/// `count` images in one folder.
pub fn many(count: usize) -> App {
    let mut s = app();
    let files = (0..count).map(|i| file(SPRITES, "", &format!("sprite-{i:05}.png"))).collect();
    put(&mut s, Tool::PixelFix, vec![Group { root: Some(SPRITES.into()), name: "sprites".into(), files }]);
    s
}

/// Audio Convert with a folder of sounds and ffmpeg at hand.
pub fn sounds() -> App {
    let mut s = app();
    s.settings.tool = Tool::AudioConvert;
    let info = FfmpegInfo { path: "C:/path/to/ffmpeg.exe".into(), version: "7.1".into() };
    s.tools.ffmpeg = ffmpeg::State::Found(info);
    let names = ["click.wav", "coin.wav", "door-open.ogg", "jump.wav", "theme.mp3"];
    let files = names.iter().map(|name| file(SOUNDS, "", name)).collect();
    put(&mut s, Tool::AudioConvert, vec![Group { root: Some(SOUNDS.into()), name: "sounds".into(), files }]);
    s
}

/// The outcome of the image at place `i`, written over the original.
fn result(i: usize, path: &Path) -> FileResult {
    match i {
        3 => FileResult::new(path, Status::Skipped, "No transparent pixels"),
        8 => FileResult::new(path, Status::Failed, "Couldn't read the image: the file ends too early"),
        _ => FileResult { output: Some(path.into()), ..FileResult::new(path, Status::Written, "Filled 1,204 pixels") },
    }
}

/// Pixel Fix partway through its images.
pub fn running() -> App {
    let mut s = images();
    let bench = s.tools.bench_mut(Tool::PixelFix);
    let files = bench.files();
    bench.run.begin(files.len());
    bench.run.take(files.iter().take(4).enumerate().map(|(i, path)| result(i, path)).collect());
    s
}

/// Ends what `running` started, with an outcome for each of the rest.
pub fn finish(s: &mut App) {
    let bench = s.tools.bench_mut(Tool::PixelFix);
    let files = bench.files();
    bench.run.take(files.iter().enumerate().skip(4).map(|(i, path)| result(i, path)).collect());
    bench.run.end(End::Done);
    bench.results_changed();
}

fn done() -> App {
    let mut s = running();
    finish(&mut s);
    s
}

/// The window's logic on `state`, without a window: its first frame is drawn.
#[cfg(test)]
pub fn window(state: App) -> iro_ui::rune::Runtime<App> {
    use iro_ui::rune::{Env, Runtime};
    let mut rt = Runtime::new(state, crate::shell::view, crate::SIZE, Env::new(false, 1.0));
    rt.frame(0.0);
    rt
}
