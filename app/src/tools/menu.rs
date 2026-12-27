//! Menu: what a right click on a file or a folder of the list offers: opening it, showing it in Explorer, its result, its
//! path, and taking it off the list.

// ── Imports ───────────────────────────────
use std::path::{Path, PathBuf};
use std::sync::Arc;

use iro_ui::rune::{El, Tx, el};
use iro_ui::style::Look;
use iro_ui::{ContextMenu, MenuAction, MenuEntry, icons};

use super::{Tool, remove};
use crate::app::App;

// ── Constants ─────────────────────────────
const OPEN: &str = "Open";
const SHOW: &str = "Show in Explorer";
const OPEN_RESULT: &str = "Open the result";
const SHOW_RESULT: &str = "Show the result";
const COPY: &str = "Copy path";
const COPY_WHY: &str = "Copy the message";
const FOLD: &str = "Fold up";
const UNFOLD: &str = "Open up";
const REMOVE: &str = "Take off the list";

// ── Types ─────────────────────────────────
/// What was right-clicked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    File(Arc<Path>),
    Folder(PathBuf),
}

impl Target {
    pub fn path(&self) -> &Path {
        match self {
            Target::File(path) => path,
            Target::Folder(path) => path,
        }
    }
}

// ── Private helpers ───────────────────────
/// The key a row's menu goes by; the row itself has `area`, where the focus returns to.
fn key(target: &Target) -> String {
    format!("item-{}", target.path().display())
}

/// The file a run wrote for this one, when it isn't the same file.
fn result(s: &App, tool: Tool, target: &Target) -> Option<PathBuf> {
    let result = s.tools.bench(tool).run.result(target.path())?;
    let written = result.status != prepkit_core::batch::Status::Failed;
    result.output.clone().filter(|output| written && output != target.path())
}

fn entries(s: &App, tool: Tool, target: &Target) -> Vec<MenuEntry> {
    let action = |label: &str, icon| MenuEntry::Action(MenuAction::new(label).icon(icon));
    let bench = s.tools.bench(tool);
    let mut entries = Vec::new();
    match target {
        Target::File(path) => {
            entries.push(action(OPEN, &icons::EXTERNAL_LINK));
            entries.push(action(SHOW, &icons::FOLDER_OPEN));
            if result(s, tool, target).is_some() {
                entries.push(MenuEntry::Separator);
                entries.push(action(OPEN_RESULT, tool.icon()));
                entries.push(action(SHOW_RESULT, &icons::FOLDER_CHECK));
            }
            entries.push(MenuEntry::Separator);
            entries.push(action(COPY, &icons::COPY));
            if bench.run.result(path).is_some() {
                entries.push(action(COPY_WHY, &icons::CLIPBOARD_PASTE));
            }
        }
        Target::Folder(root) => {
            let shut = bench.groups.iter().any(|g| g.root.as_deref() == Some(root) && bench.is_shut(g));
            let (label, icon) = if shut { (UNFOLD, &icons::CHEVRON_DOWN) } else { (FOLD, &icons::CHEVRON_UP) };
            entries.push(action(label, icon));
            entries.push(action(SHOW, &icons::FOLDER_OPEN));
            entries.push(MenuEntry::Separator);
            entries.push(action(COPY, &icons::COPY));
        }
    }
    entries.push(MenuEntry::Separator);
    let off = MenuAction::new(REMOVE).icon(&icons::CLOSE).shortcut("Del").disabled(bench.run.is_running());
    entries.push(MenuEntry::Action(off));
    entries
}

fn choose(s: &mut App, tool: Tool, target: Target, picked: &str) {
    let written = result(s, tool, &target);
    let path = target.path().to_path_buf();
    // Through Explorer or the file's own program, which only the window can start.
    let reach = |s: &mut App, path: PathBuf, reveal: bool| {
        s.act = Some(Box::new(move |s: &mut App, tx: &mut Tx| {
            let done = if reveal { tx.reveal_path(&path) } else { tx.open_path(&path) };
            if let Err(error) = done {
                s.fail(format!("Couldn't open {}", super::files::name_of(&path)), error.to_string(), tx);
            }
        }));
    };
    let copy = |s: &mut App, words: String| s.act = Some(Box::new(move |_, tx| tx.copy(words)));
    match (picked, written) {
        (OPEN, _) => reach(s, path, false),
        (SHOW, _) => reach(s, path, true),
        (OPEN_RESULT, Some(written)) => reach(s, written, false),
        (SHOW_RESULT, Some(written)) => reach(s, written, true),
        (COPY, _) => copy(s, path.display().to_string()),
        (COPY_WHY, _) => {
            let message = s.tools.bench(tool).run.result(&path).map(|result| result.message.clone());
            copy(s, message.unwrap_or_default());
        }
        (FOLD | UNFOLD, _) => s.tools.bench_mut(tool).fold(&path),
        (REMOVE, _) => remove(s, tool, &target),
        _ => {}
    }
}

// ── Public API ────────────────────────────
/// The key of an item with a menu, which the list has to give it too.
pub fn area(path: &Path) -> String {
    format!("item-{}-area", path.display())
}

/// `item` of the list with its menu on a right click, on the Menu key while it has the focus, and Delete to take it off.
pub fn on(look: &Look, tool: Tool, target: Target, item: El) -> El {
    let (opened, deleted) = (target.clone(), target.clone());
    let open = move |s: &mut App, at: Option<(f32, f32)>| s.tools.menu = at.map(|at| (opened.clone(), at));
    // The menu itself is drawn by `view`: a row is built too late to add to the layer.
    ContextMenu::new(key(&target), &[], None, item)
        .on_choose(open, |_: &mut App, _: &str| {})
        .build(look, &mut Vec::new())
        .on_key(move |s: &mut App, event, _: &mut Tx| {
            let delete = event.key == iro_ui::rune::Key::Delete;
            if delete {
                remove(s, tool, &deleted);
            }
            delete
        })
}

/// Draws the menu while it's open.
pub fn view(s: &App, look: &Look, layer: &mut Vec<El>) {
    let Some((target, at)) = &s.tools.menu else { return };
    let tool = s.settings.tool;
    let (chosen, entries) = (target.clone(), entries(s, tool, target));
    ContextMenu::new(key(target), &entries, Some(*at), el())
        .on_choose(
            |s: &mut App, at: Option<(f32, f32)>| {
                if at.is_none() {
                    s.tools.menu = None;
                }
            },
            move |s: &mut App, picked: &str| choose(s, tool, chosen.clone(), picked),
        )
        .build(look, layer);
}
