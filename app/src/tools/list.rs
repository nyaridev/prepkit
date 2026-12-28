//! List: a tool's files in a card: a line for each added folder with its files under it, as rows or, for images, as tiles.
//! Each file shows how its last run went. Only what's near the window is built, however many files there are, so it's one
//! list with folders and files in it: this Rune draws wrongly with two such lists in a window.

// ── Imports ───────────────────────────────
use std::borrow::Cow;
use std::path::Path;
use std::rc::Rc;

use iro_ui::paint::{Looks, decorate};
use iro_ui::rune::{El, GrowthSpec, Icon, Pixels, ScrollSpec, Spring, SurfaceFit, col, el, row};
use iro_ui::style::Look;
use iro_ui::{
    Button, DropZone, EmptyState, Glyph, IconButton, IconSize, IconVariant, Node, Segmented, SegmentedOption,
    SegmentedSize, Size, TreeRow, Within, icons, tooltip,
};
use prepkit_core::batch::{FileResult, Status};

use super::bench::{Bench, Piece};
use super::files::{File, Group};
use super::menu::{self, Target};
use super::thumbs::Size as ThumbSize;
use super::{Tool, clear, fold, pick_files, pick_folders, remove};
use crate::app::App;
use crate::motion;
use crate::settings::FileView;
use crate::theme::{color, px, words};

// ── Constants ─────────────────────────────
/// A kind of outcome, with its word, icon and color.
pub struct Outcome {
    pub status: Status,
    pub name: &'static str,
    pub icon: &'static Icon,
    tone: &'static str,
}

pub static OUTCOMES: [Outcome; 3] = [
    Outcome { status: Status::Written, name: "Written", icon: &icons::CHECK_CIRCLE, tone: "--iro-success" },
    Outcome { status: Status::Skipped, name: "Skipped", icon: &icons::MINUS_CIRCLE, tone: "--iro-fg-3" },
    Outcome { status: Status::Failed, name: "Failed", icon: &icons::ALERT_CIRCLE, tone: "--iro-danger" },
];

fn outcome(status: Status) -> &'static Outcome {
    OUTCOMES.iter().find(|outcome| outcome.status == status).unwrap_or(&OUTCOMES[2])
}

// ── Measures ──────────────────────────────
/// The sizes of the list's parts, in points.
#[derive(Clone, Copy)]
struct Measures {
    row: f32,
    thumb: f32,
    tile: f32,
    /// A tile with its name under it.
    cell: f32,
    /// Between two tiles.
    gap: f32,
    pad: f32,
    /// Under each line of a grid, tiles or not. The list puts it around the line, so it folds away with a folder.
    under: f32,
}

impl Measures {
    fn new(look: &Look, grid: bool) -> Measures {
        let (gap, pad) = (px(look, "--iro-space-2"), px(look, "--iro-space-2"));
        let tile = px(look, "--iro-space-6") * 3.0;
        let name = px(look, "--iro-text-xs") * px(look, "--iro-leading").max(1.5);
        let row = px(look, "--iro-control-lg");
        let under = if grid { gap } else { 0.0 };
        Measures { row, thumb: px(look, "--iro-control-sm"), tile, cell: tile + name + gap, gap, pad, under }
    }
}

// ── A file's parts ────────────────────────
/// An image on a checkerboard, so what's transparent shows; an icon for one that can't be read.
fn thumb(s: &App, look: &Look, path: &Path, side: f32, size: ThumbSize) -> El {
    let radius = px(look, if size == ThumbSize::Small { "--iro-radius-xs" } else { "--iro-radius-md" });
    let frame = el().size(side, side).radius(radius);
    let line = color(look, "--iro-line");
    let Some(picture) = s.tools.thumbs.of(&s.jobs, path, size) else {
        let missing = Glyph::new(&icons::IMAGE_OFF).size(side.min(40.0) * 0.5).build(look);
        return frame.fill(color(look, "--iro-sunken")).center().child(missing.color(color(look, "--iro-fg-4")));
    };
    let square = px(look, "--iro-space-2");
    frame
        .pixels_tile(&checks(look), [square * 2.0, square * 2.0])
        .child(el().size(side, side).radius(radius).pixels_fit(&picture, SurfaceFit::Fit))
        .border(1.0, line)
        .a11y_hidden()
}

/// Two by two squares to repeat, in two shades between the look's surface and its text.
fn checks(look: &Look) -> Pixels {
    thread_local! {
        static MADE: std::cell::RefCell<Vec<([u8; 8], Pixels)>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    let (under, over) = (color(look, "--iro-surface"), color(look, "--iro-fg"));
    let shade = |share: f32| {
        let mix = |a: f32, b: f32| ((a + (b - a) * share).clamp(0.0, 1.0) * 255.0).round() as u8;
        [mix(under.r, over.r), mix(under.g, over.g), mix(under.b, over.b), 255]
    };
    let (a, b) = (shade(0.02), shade(0.14));
    let key = [a[0], a[1], a[2], a[3], b[0], b[1], b[2], b[3]];
    MADE.with_borrow_mut(|made| {
        if let Some((_, pixels)) = made.iter().find(|(known, _)| *known == key) {
            return pixels.clone();
        }
        const SIDE: usize = 16;
        let rgba = (0..SIDE * SIDE).flat_map(|i| if (i % SIDE < SIDE / 2) == (i / SIDE < SIDE / 2) { a } else { b });
        let pixels = Pixels::from_rgba(SIDE as u32, SIDE as u32, rgba.collect());
        made.push((key, pixels.clone()));
        pixels
    })
}

/// How a file's run went: an icon and the message.
fn verdict(look: &Look, result: &FileResult) -> El {
    let kind = outcome(result.status);
    let sign = Glyph::new(kind.icon).size(px(look, "--iro-control-icon-sm")).build(look).color(color(look, kind.tone));
    let message = words(look, result.message.clone(), "--iro-text-xs", kind.tone).truncate();
    let line = row().min_w(0.0).gap(px(look, "--iro-space-1")).items_center().child(sign).child(message);
    tooltip(line.label(format!("{}: {}", kind.name, result.message)), full(result))
}

/// The whole message, and where the result went.
fn full(result: &FileResult) -> String {
    let output = result.output.as_ref().map(|output| format!("\n{}", output.display()));
    format!("{}{}", result.message, output.unwrap_or_default())
}

fn remove_button(tool: Tool, target: Target, name: &str, off: bool) -> IconButton {
    IconButton::new(&icons::CLOSE, format!("Take {name} off the list"))
        .key(format!("remove-{}", target.path().display()))
        .tooltip(false)
        .disabled(off)
        .on_press(move |s: &mut App| remove(s, tool, &target))
}

/// A file on a line.
fn file_row(s: &App, look: &Look, m: Measures, tool: Tool, file: &File) -> El {
    let bench = s.tools.bench(tool);
    let lead = match tool {
        Tool::PixelFix => thumb(s, look, &file.path, m.thumb, ThumbSize::Small),
        Tool::AudioConvert => {
            let sign = Glyph::new(&icons::FILE_AUDIO).size(px(look, "--iro-control-icon-md")).build(look);
            el().size(m.thumb, m.thumb).center().child(sign.color(color(look, "--iro-fg-3")))
        }
    };
    let inside = (!file.inside.is_empty())
        .then(|| words(look, file.inside.clone(), "--iro-text-xs", "--iro-fg-4").truncate().min_w(0.0));
    let name = row()
        .grow(1.0)
        .flex_basis(0.0)
        .min_w(m.row * 2.0)
        .gap(px(look, "--iro-space-2"))
        .items_center()
        .child(words(look, file.name.clone(), "--iro-text-sm", "--iro-fg").truncate())
        .children(inside);
    let result = bench.run.result(&file.path).map(|result| verdict(look, result).max_w(m.row * 6.0).shrink());
    let target = Target::File(file.path.clone());
    let off = remove_button(tool, target.clone(), &file.name, bench.run.is_running()).size(IconSize::Sm);
    let line = row()
        .w_full()
        .h(m.row)
        .px(m.pad)
        .gap(px(look, "--iro-space-3"))
        .items_center()
        .radius(px(look, "--iro-radius-md"))
        .hover_fill(color(look, "--iro-field-hover"))
        .child(lead)
        .child(tooltip(name, file.path.display().to_string()))
        .children(result)
        .child(off.build(look));
    menu::on(look, tool, target, line)
}

/// An image on a tile, with its name under it.
fn tile(s: &App, look: &Look, m: Measures, file: &File) -> El {
    let tool = Tool::PixelFix;
    let bench = s.tools.bench(tool);
    let target = Target::File(file.path.clone());
    let off = remove_button(tool, target.clone(), &file.name, bench.run.is_running());
    let off = off.size(IconSize::Xs).variant(IconVariant::Overlay).build(look);
    let result = bench.run.result(&file.path);
    let mark = result.map(|result| {
        let kind = outcome(result.status);
        let sign = Glyph::new(kind.icon).size(px(look, "--iro-control-icon-md")).build(look);
        let spot = el().radius(m.row).fill(color(look, "--iro-surface")).padding(1.0);
        spot.child(sign.color(color(look, kind.tone))).label(format!("{}: {}", kind.name, result.message))
    });
    let corner = px(look, "--iro-space-1");
    let picture = el()
        .size(m.tile, m.tile)
        .child(thumb(s, look, &file.path, m.tile, ThumbSize::Large))
        .child(off.pin(None, Some(corner), Some(corner), None))
        .children(mark.map(|mark| mark.pin(Some(corner), None, None, Some(corner))));
    let name = words(look, file.name.clone(), "--iro-text-xs", "--iro-fg-2").truncate();
    let help = match result {
        Some(result) => format!("{}\n{}", file.path.display(), full(result)),
        None => file.path.display().to_string(),
    };
    let item = col().w(m.tile).h(m.cell).gap(px(look, "--iro-space-1")).child(picture).child(name);
    menu::on(look, tool, target, tooltip(item, help))
}

/// The line of an added folder, or over files added by themselves.
fn group_row(s: &App, look: &Look, m: Measures, tool: Tool, group: &Group, count: usize) -> El {
    let bench = s.tools.bench(tool);
    let count = if bench.listing && count == 0 { "…".into() } else { count.to_string() };
    let line = TreeRow::new(&group.name).large().meta(count).key(format!("group-{}", group.name));
    let Some(root) = group.root.clone() else {
        // Its number stands under the folders' ones, which have a button after them.
        let line = line.icon(&icons::FILES).build(look).pr(px(look, "--iro-control-sm") + px(look, "--iro-space-2"));
        return col().w_full().h(m.row).justify_center().child(line);
    };
    let target = Target::Folder(root.clone());
    let off = remove_button(tool, target.clone(), &group.name, bench.run.is_running()).size(IconSize::Sm);
    let help = root.display().to_string();
    let line = line
        .icon(&icons::FOLDER)
        .open(bench.is_open(group))
        .actions([off])
        .on_press(move |s: &mut App| fold(s, tool, &root));
    let line = col().w_full().h(m.row).justify_center().child(line.build(look));
    menu::on(look, tool, target, tooltip(line, help)).focusable(false)
}

fn empty_row(look: &Look, m: Measures, tool: Tool, listing: bool) -> El {
    let says = if listing { "Reading…".into() } else { format!("No {} in this folder.", tool.kind().to_lowercase()) };
    let line = words(look, says, "--iro-text-sm", "--iro-fg-4");
    row().w_full().h(m.row).items_center().pl(m.pad + m.thumb).child(line)
}

/// A folder's files on their way open or shut: their lines in one that eases to its height.
fn folding_row(s: &App, look: &Look, m: Measures, tool: Tool, grid: bool, at: usize) -> Option<El> {
    let bench = s.tools.bench(tool);
    let group = bench.groups.get(at)?;
    let folding = bench.folding(group)?;
    folding.drawn.set(true);
    let lines = folding.files.iter().map(|file| Piece::File(at, *file));
    let lines = lines.chain(folding.files.is_empty().then_some(Piece::Empty(at)));
    let lines = lines.map(|line| piece(s, look, m, tool, grid, line).key(piece_key(bench, grid, line)));
    let inside = if grid { row().flex_wrap().gaps(0.0, m.gap) } else { col() };
    let (open, motion) = (bench.is_open(group), motion::curve(look, "--iro-dur"));
    let seen = if open { 1.0 } else { 0.0 };
    let line = col().w_full().animated_height_auto(open, motion).opacity(seen).opacity_motion(motion);
    Some(line.child(inside.w_full().children(lines)))
}

// ── The list ──────────────────────────────
/// Tells the compiler that a list's `key` may borrow from the state.
fn keyed<F: for<'a> Fn(&'a App, usize) -> Cow<'a, str>>(key: F) -> F {
    key
}

fn piece_key(bench: &Bench, grid: bool, piece: Piece) -> String {
    let root = |at: usize| bench.groups.get(at).and_then(|group| group.root.as_deref());
    let key = match piece {
        Piece::Group(at, _) => root(at).map_or("files".into(), menu::area),
        Piece::Empty(at) => format!("none-{at}"),
        Piece::Folding(at) => format!("folding-{at}"),
        Piece::File(at, file) => bench.file(at, file).map_or_else(String::new, |file| menu::area(&file.path)),
    };
    // A grid's line is around the item with the menu, which has the other key.
    if grid { format!("under-{key}") } else { key }
}

fn piece(s: &App, look: &Look, m: Measures, tool: Tool, grid: bool, piece: Piece) -> El {
    let bench = s.tools.bench(tool);
    let line = match piece {
        Piece::Group(at, count) => bench.groups.get(at).map(|group| group_row(s, look, m, tool, group, count)),
        Piece::Empty(_) => Some(empty_row(look, m, tool, bench.listing)),
        // Its files have their own room under them.
        Piece::Folding(at) => return folding_row(s, look, m, tool, grid, at).unwrap_or_else(el),
        Piece::File(at, file) if grid => bench.file(at, file).map(|file| tile(s, look, m, file)),
        Piece::File(at, file) => bench.file(at, file).map(|file| file_row(s, look, m, tool, file)),
    };
    let line = line.unwrap_or_else(el);
    if grid { col().pb(m.under).child(line) } else { line }
}

fn items(s: &App, look: &Rc<Look>, tool: Tool, grid: bool) -> El {
    let bench = s.tools.bench(tool);
    let m = Measures::new(look, grid);
    s.tools.file.set(if grid { (m.tile + m.gap, m.cell + m.under) } else { (f32::INFINITY, m.row) });
    s.tools.folds_in.set(motion::seconds(look, "--iro-dur"));
    let (pieces, look) = (bench.pieces.clone(), look.clone());
    let (count, keys) = (pieces.len(), pieces.clone());
    let key = keyed(move |s, i| piece_key(s.tools.bench(tool), grid, keys[i]).into());
    let whole: Vec<usize> =
        pieces.iter().enumerate().filter(|(_, piece)| !matches!(piece, Piece::File(..))).map(|(i, _)| i).collect();
    let build = move |s: &App, i: usize| self::piece(s, &look, m, tool, grid, pieces[i]);
    let list = col().w_full().growth(GrowthSpec { spring: Spring::NONE, ..GrowthSpec::default() });
    let list = if grid {
        let list = list.key("tiles").gaps(0.0, m.gap).virtual_grid(count, (m.tile, m.cell + m.under), key, build);
        list.virtual_grid_full_rows(whole)
    } else {
        list.key("rows").virtual_rows(count, m.row, key, build)
    };
    list.virtual_rows_version((bench.version, grid))
}

fn tools_of(s: &App, look: &Look, tool: Tool) -> El {
    let bench = s.tools.bench(tool);
    let views = [
        SegmentedOption::icon_only("list", &icons::LIST, "List"),
        SegmentedOption::icon_only("grid", &icons::GRID, "Grid"),
    ];
    let switch = (tool == Tool::PixelFix).then(|| {
        let now = if s.settings.view == FileView::Grid { "grid" } else { "list" };
        let pick = |s: &mut App, picked: &str| {
            s.settings.view = if picked == "grid" { FileView::Grid } else { FileView::List };
        };
        Segmented::new("view", &views, now).size(SegmentedSize::Sm).label("View").on_pick(pick).build(look)
    });
    let add = |label: &str, icon, keys: &str, act: fn(&mut App, &mut iro_ui::rune::Tx)| {
        let button = Button::new(label).key(format!("add-{}", label.to_lowercase())).size(Size::Sm).icon(icon);
        tooltip(button.on_press(act).build(look), format!("Add {} ({keys})", label.to_lowercase()))
    };
    let empty = (!bench.inputs.is_empty()).then(|| {
        IconButton::new(&icons::TRASH, "Clear the list")
            .key("clear")
            .size(IconSize::Sm)
            .disabled(bench.run.is_running())
            .on_press(move |s: &mut App| clear(s, tool))
            .build(look)
    });
    row()
        .gap(px(look, "--iro-space-2"))
        .items_center()
        .children(switch)
        .child(add("Folders", &icons::FOLDER_PLUS, "Ctrl+Shift+O", pick_folders))
        .child(add("Files", &icons::FILE_PLUS, "Ctrl+O", pick_files))
        .children(empty)
}

/// Where the first files go: a press picks some, and a drop anywhere on the window adds them.
fn invitation(s: &App, look: &Look, tool: Tool) -> El {
    let zone = DropZone::new("first", "Drop files or folders, or click to choose files", &s.tools.fields.zone)
        .hint(tool.extensions().join(" · "))
        .icon(tool.icon())
        .accept(tool.kind(), tool.extensions())
        .multiple(true)
        .on_files(|s: &mut App| &mut s.tools.fields.zone, super::drop);
    let pad = px(look, "--iro-space-3");
    col().w_full().grow(1.0).min_h(0.0).px(pad).pb(pad).child(zone.build(look).w_full().grow(1.0)).key("first-files")
}

// ── Public API ────────────────────────────
/// The card with a tool's files.
pub fn panel(s: &App, look: &Rc<Look>, tool: Tool) -> El {
    let bench = s.tools.bench(tool);
    let l: &Look = look;
    let title = row()
        .gap(px(l, "--iro-space-2"))
        .items_center()
        .child(words(l, tool.kind(), "--iro-text-base", "--iro-fg").role("heading"))
        .children((bench.count > 0).then(|| words(l, bench.count.to_string(), "--iro-text-sm", "--iro-fg-4")));
    let pad = px(l, "--iro-space-3");
    let head = row()
        .w_full()
        .px(pad)
        .py(px(l, "--iro-space-2"))
        .items_center()
        .justify_between()
        .gap(pad)
        .child(title.pl(px(l, "--iro-space-1")))
        .child(tools_of(s, l, tool));
    let body = if bench.inputs.is_empty() {
        invitation(s, l, tool)
    } else if bench.pieces.is_empty() {
        let screen = if bench.show.is_none() {
            EmptyState::new("Reading…").build(l)
        } else {
            EmptyState::new("No files like that").icon(&icons::SEARCH).build(l)
        };
        col().w_full().grow(1.0).center().child(screen).key("no-files")
    } else {
        // Each tool's own, so it's scrolled as it was left.
        let viewport = col().w_full().grow(1.0).flex_basis(0.0).min_h(0.0).scroll(ScrollSpec::default());
        let area = s.tools.area.clone();
        let viewport = viewport.on_layout_any(move |[_, _, width, height], tx| {
            area.set((width, height));
            tx.live_only();
        });
        let grid = tool == Tool::PixelFix && s.settings.view == FileView::Grid;
        // The last tiles bring the room under them along.
        let under = if grid { 0.0 } else { px(l, "--iro-space-2") };
        let inside = col().w_full().px(px(l, "--iro-space-2")).pb(under).child(items(s, look, tool, grid));
        viewport.key(format!("list-{}", tool.name())).child(inside)
    };
    let frame = Looks::of(l.computed(), Node::new(&["div", "iro-panel"]));
    crate::theme::unhovered(decorate(col(), &frame)).padding(0.0).gap(0.0).items_stretch().child(head).child(body)
}
