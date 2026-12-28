//! Tools: Pixel Fix and Audio Convert, each on a page of its own: the files at the left, its options and its run at the
//! right.

mod audio;
pub mod bench;
pub mod ffmpeg;
pub mod files;
mod folding;
mod list;
pub mod menu;
mod options;
mod pixel_fix;
mod progress;
pub mod run;
pub mod thumbs;

// ── Imports ───────────────────────────────
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use iro_ui::rune::{El, FileDialogFilesResult, FileDialogOptions, Icon, ScrollSpec, Tx, col, row};
use iro_ui::style::Look;
use iro_ui::{Toast, ToastTone, icons};
use prepkit_core::audio::AUDIO_EXTENSIONS;
use prepkit_core::pixel_fix::{IMAGE_EXTENSIONS, PixelFixOptions};

use crate::app::App;
use crate::settings::Settings;
use crate::shell::leaving;
use crate::theme::px;
use bench::Bench;
use folding::Pace;

// ── Types ─────────────────────────────────
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tool {
    #[default]
    PixelFix,
    AudioConvert,
}

impl Tool {
    pub const ALL: [Tool; 2] = [Tool::PixelFix, Tool::AudioConvert];

    pub fn name(self) -> &'static str {
        match self {
            Tool::PixelFix => "Pixel Fix",
            Tool::AudioConvert => "Audio Convert",
        }
    }

    pub fn icon(self) -> &'static Icon {
        match self {
            Tool::PixelFix => &icons::IMAGE,
            Tool::AudioConvert => &icons::AUDIO_BARS,
        }
    }

    /// What it works on, over its list and in the file dialog.
    pub fn kind(self) -> &'static str {
        match self {
            Tool::PixelFix => "Images",
            Tool::AudioConvert => "Audio",
        }
    }

    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            Tool::PixelFix => IMAGE_EXTENSIONS,
            Tool::AudioConvert => AUDIO_EXTENSIONS,
        }
    }
}

/// Everything the tools show.
pub struct State {
    benches: [Bench; 2],
    pub ffmpeg: ffmpeg::State,
    pub thumbs: thumbs::Thumbs,
    /// What was right-clicked in the list, and where.
    pub menu: Option<(menu::Target, (f32, f32))>,
    pub fields: options::Fields,
    /// How wide and high the open list is, and one of its files.
    area: Rc<Cell<(f32, f32)>>,
    file: Cell<(f32, f32)>,
    /// How many seconds a folder takes to open.
    folds_in: Cell<f32>,
    /// The options the images were last listed with.
    listed_with: PixelFixOptions,
}

impl State {
    pub fn new(settings: &Settings) -> State {
        State {
            benches: Default::default(),
            ffmpeg: ffmpeg::State::default(),
            thumbs: thumbs::Thumbs::default(),
            menu: None,
            fields: options::Fields::new(settings),
            area: Rc::default(),
            file: Cell::default(),
            folds_in: Cell::default(),
            listed_with: settings.pixel_fix.clone(),
        }
    }

    pub fn bench(&self, tool: Tool) -> &Bench {
        &self.benches[tool as usize]
    }

    pub fn bench_mut(&mut self, tool: Tool) -> &mut Bench {
        &mut self.benches[tool as usize]
    }

    /// A sentence on what's at work, when something is.
    pub fn running(&self) -> Option<String> {
        let working = Tool::ALL.into_iter().find(|tool| self.bench(*tool).run.is_running());
        if let Some(tool) = working {
            let run = &self.bench(tool).run;
            return Some(format!("{} has done {} of {}.", tool.name(), run.done(), counted(run.total, tool)));
        }
        self.ffmpeg.is_installing().then(|| "ffmpeg is being installed.".into())
    }

    /// Asks every running tool to stop after the files at hand.
    pub fn stop(&mut self) {
        self.benches.iter().for_each(|bench| bench.run.stop());
        self.ffmpeg.give_up();
    }
}

// ── Private helpers ───────────────────────
/// "1 image", "12 files".
fn counted(count: usize, tool: Tool) -> String {
    let one = if tool == Tool::PixelFix { "image" } else { "file" };
    format!("{count} {one}{}", if count == 1 { "" } else { "s" })
}

/// Reads the disk again for what `tool`'s files are.
fn relist(s: &mut App, tool: Tool) {
    let options = s.settings.pixel_fix.clone();
    if tool == Tool::PixelFix {
        s.tools.listed_with = options.clone();
    }
    let live = s.jobs.window().is_some();
    let bench = s.tools.bench_mut(tool);
    if bench.inputs.is_empty() || !live {
        return;
    }
    bench.listing = true;
    bench.round += 1;
    let (round, inputs) = (bench.round, bench.inputs.clone());
    s.jobs.run(
        "list files",
        move |_| Ok(files::list(tool, &inputs, &options)),
        move |s, groups, tx| {
            if s.tools.bench(tool).round == round {
                listed(s, tool, groups, tx);
            }
        },
    );
}

/// Shows what a listing found; without a folder or a file the tool takes, the list is empty again and says why.
fn listed(s: &mut App, tool: Tool, groups: Result<Vec<files::Group>, String>, tx: &mut Tx) {
    let bench = s.tools.bench_mut(tool);
    bench.listing = false;
    let groups = match groups {
        Ok(groups) => groups,
        Err(error) => {
            // What was listed before stays; without any, files can be dropped again.
            if bench.groups.is_empty() {
                bench.clear();
            }
            return s.fail("Couldn't read the files", error, tx);
        }
    };
    if !groups.is_empty() {
        return bench.found(groups);
    }
    bench.clear();
    let kind = tool.kind().to_lowercase();
    let toast = Toast::new(format!("No {kind} there")).description(tool.extensions().join(" · "));
    s.toasts.show(toast.tone(ToastTone::Info), tx.clock());
}

fn picked(s: &mut App, tool: Tool, answer: FileDialogFilesResult, tx: &mut Tx) {
    match answer {
        Ok(Some(paths)) => add(s, tool, paths),
        Ok(None) => {}
        Err(error) => s.fail("Couldn't open the file dialog", error.to_string(), tx),
    }
}

// ── Public API ────────────────────────────
/// Opens a tool.
pub fn show(s: &mut App, tool: Tool) {
    s.in_settings = false;
    s.settings.tool = tool;
}

/// Adds files and folders to a tool's list.
pub fn add(s: &mut App, tool: Tool, paths: Vec<PathBuf>) {
    let bench = s.tools.bench_mut(tool);
    if bench.add(paths) {
        // Those that were taken off are back at once; the disk is read for the rest.
        bench.arrange();
        relist(s, tool);
    }
}

/// Files dropped anywhere on the window go to the open tool.
pub fn drop(s: &mut App, paths: Vec<PathBuf>) {
    let tool = s.settings.tool;
    show(s, tool);
    add(s, tool, paths);
}

/// Lets the user pick files for the open tool.
pub fn pick_files(s: &mut App, tx: &mut Tx) {
    let tool = s.settings.tool;
    let options =
        FileDialogOptions { title: format!("Add {}", tool.kind().to_lowercase()), ..FileDialogOptions::new() };
    let options = options.filter(tool.kind(), tool.extensions());
    tx.open_files(options, move |s: &mut App, answer, tx| picked(s, tool, answer, tx));
}

/// Lets the user pick folders for the open tool.
pub fn pick_folders(s: &mut App, tx: &mut Tx) {
    let tool = s.settings.tool;
    let options = FileDialogOptions { title: "Add folders".into(), ..FileDialogOptions::new() };
    tx.open_folders(options, move |s: &mut App, answer, tx| picked(s, tool, answer, tx));
}

/// Empties a tool's list, unless it's running.
pub fn clear(s: &mut App, tool: Tool) {
    let bench = s.tools.bench_mut(tool);
    if !bench.run.is_running() {
        bench.clear();
        if tool == Tool::PixelFix {
            s.tools.thumbs.clear();
        }
    }
}

/// Takes a file or a folder off a tool's list, unless it's running.
pub fn remove(s: &mut App, tool: Tool, target: &menu::Target) {
    let bench = s.tools.bench_mut(tool);
    if bench.run.is_running() {
        return;
    }
    match target {
        menu::Target::File(path) => bench.remove_file(path),
        menu::Target::Folder(root) => {
            bench.remove_folder(root);
            // Files that were in two added folders are still in the other one.
            relist(s, tool);
        }
    }
}

/// Opens an added folder of a tool's list, or shuts it.
pub fn fold(s: &mut App, tool: Tool, root: &Path) {
    let ((width, height), file) = (s.tools.area.get(), s.tools.file.get());
    let room = (width / file.0).ceil().max(1.0) * (height / file.1).ceil().max(1.0);
    let pace = Pace { seconds: s.tools.folds_in.get(), room: room as usize };
    s.tools.bench_mut(tool).fold(root, pace);
}

/// Why `tool` can't start, in words for its button.
pub fn blocked(s: &App, tool: Tool) -> Option<&'static str> {
    if tool == Tool::AudioConvert {
        if s.tools.ffmpeg.path().is_none() {
            return Some("Audio needs ffmpeg first");
        }
        if !s.settings.audio.normalize && s.settings.audio.convert.is_none() {
            return Some("Turn on Normalize or pick a format");
        }
    }
    (s.tools.bench(tool).count == 0).then_some("Add files first")
}

/// Starts the open tool, if it can.
pub fn start(s: &mut App) {
    let tool = s.settings.tool;
    if blocked(s, tool).is_none() {
        run::start(s, tool);
    }
}

/// Takes what was typed into the options, lists the images again when they'd be others now, and moves folders that open
/// or shut.
pub fn poll(s: &mut App, now: f64, tx: &mut Tx) -> bool {
    options::poll(s);
    let (options, before) = (&s.settings.pixel_fix, &s.tools.listed_with);
    if options != before && !s.tools.bench(Tool::PixelFix).run.is_running() {
        relist(s, Tool::PixelFix);
    }
    if s.settings.tool == Tool::AudioConvert {
        ffmpeg::look(s);
    }
    let folded = s.tools.benches.iter_mut().fold(false, |any, bench| bench.poll(now, tx) | any);
    leaving::poll(s, tx) | folded
}

/// The page of `tool`.
pub fn view(s: &App, look: &Rc<Look>, tool: Tool, layer: &mut Vec<El>) -> El {
    let gap = px(&**look, "--iro-space-4");
    let options = match tool {
        Tool::PixelFix => pixel_fix::options(s, look),
        Tool::AudioConvert => audio::options(s, look, layer),
    };
    // In a low window the options scroll, so the button that starts is always there.
    let options = col().w_full().shrink().min_h(0.0).scroll(ScrollSpec::default()).key("options").child(options);
    let unit = px(&**look, "--iro-space-6");
    let side = col().w(unit * 10.25).shrink().min_w(unit * 8.75).h_full().gap(gap);
    let side = side.child(options).child(progress::card(s, look, tool));
    row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .items_stretch()
        .gap(gap)
        .px(gap)
        .pb(gap)
        .child(list::panel(s, look, tool).grow(1.0).flex_basis(0.0).min_w(unit * 11.75))
        .child(side)
}

#[cfg(test)]
mod tests;
