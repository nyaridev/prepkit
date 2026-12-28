//! Folding: a folder of the list on its way open or shut. Until it's there the list has one line for all its files, which
//! eases to its height with only those that fit on screen, so a folder of thousands moves as easily as one of three.

// ── Imports ───────────────────────────────
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::time::Duration;

use iro_ui::rune::{Tx, WakeKey};

// ── Constants ─────────────────────────────
/// The end of the next one. The window's other waits have keys of their own.
const ENDS: WakeKey = WakeKey::new(1);
/// How much longer than its motion the line stays, in seconds: the files' own lines take its place at rest.
const REST: f64 = 0.05;

// ── Types ─────────────────────────────────
/// How a folder folds.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pace {
    /// How many seconds it takes; none at all with motion reduced.
    pub seconds: f32,
    /// At least how many files fill the list.
    pub room: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// Its line isn't in the list yet.
    Asked,
    /// Its line looks as the folder did before, which Rune needs to ease from there.
    Placed,
    Moving,
}

pub struct Folding {
    root: PathBuf,
    pace: Pace,
    stage: Stage,
    /// When the line goes; none until the next `step`.
    ends: Option<f64>,
    /// The files in its line, by their place in the group.
    pub files: Vec<usize>,
    /// The line was drawn.
    pub drawn: Cell<bool>,
}

// ── Public API ────────────────────────────
impl Folding {
    pub fn is_of(&self, root: Option<&Path>) -> bool {
        root == Some(&self.root)
    }

    pub fn room(&self) -> usize {
        self.pace.room
    }

    /// Whether it's drawn open, for a folder that is `shut` once it's there.
    pub fn is_open(&self, shut: bool) -> bool {
        (self.stage == Stage::Moving) != shut
    }
}

/// The folder at `root` was opened or shut. One that's still moving turns back from where it is. Says whether it's there
/// already.
pub fn turn(all: &mut Vec<Folding>, root: &Path, pace: Pace) -> bool {
    match all.iter().position(|folding| folding.is_of(Some(root))) {
        Some(at) if all[at].stage == Stage::Moving => all[at].ends = None,
        // It didn't move yet, so it's back.
        Some(at) => {
            all.remove(at);
            return true;
        }
        None if pace.seconds <= 0.0 => return true,
        None => all.push(Folding {
            root: root.to_path_buf(),
            pace,
            stage: Stage::Asked,
            ends: None,
            files: Vec::new(),
            drawn: Cell::new(false),
        }),
    }
    false
}

/// What a `step` changed.
#[derive(PartialEq, Eq)]
pub enum Step {
    Nothing,
    /// Something moves now.
    Moved,
    /// Lines come or go.
    Lines,
}

/// Brings every folder on its way a step further.
pub fn step(all: &mut Vec<Folding>, now: f64, tx: &mut Tx) -> Step {
    let mut step = Step::Nothing;
    for folding in all.iter_mut() {
        if folding.stage == Stage::Placed && folding.drawn.get() {
            (folding.stage, folding.ends, step) = (Stage::Moving, None, Step::Moved);
        }
        folding.ends.get_or_insert(now + f64::from(folding.pace.seconds) + REST);
    }
    if step == Step::Moved {
        // Rune shows at once what no click asked for, unless told to move. Lines wait for the next step: a line that goes
        // in a change that moves would hold its place while it fades.
        tx.animated();
    } else {
        // One that's scrolled out of sight is never drawn: it goes when its time is up all the same.
        let before = all.len();
        all.retain(|folding| folding.ends.is_none_or(|ends| now < ends));
        let mut lines = all.len() != before;
        for folding in all.iter_mut().filter(|folding| folding.stage == Stage::Asked) {
            (folding.stage, lines) = (Stage::Placed, true);
        }
        if lines {
            step = Step::Lines;
            tx.instant();
        }
    }
    if all.iter().any(|folding| folding.stage != Stage::Moving) {
        tx.wake_after(Duration::ZERO);
    }
    if let Some(next) = all.iter().filter_map(|folding| folding.ends).reduce(f64::min) {
        tx.wake_at_key(ENDS, next);
    }
    step
}
