//! Bench: one tool's files on the window: what was added, the files found in it, which of them show, and its run.

// ── Imports ───────────────────────────────
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use iro_ui::rune::Tx;
use prepkit_core::batch::Status;

use super::files::{File, Group};
use super::folding::{self, Folding, Pace, Step};
use super::run::Run;

// ── Types ─────────────────────────────────
#[derive(Default)]
pub struct Bench {
    /// The files and folders the user added, in that order.
    pub inputs: Vec<PathBuf>,
    /// What was found in them.
    pub groups: Rc<Vec<Group>>,
    /// Files the user took off the list again, though their folder is still there.
    removed: HashSet<PathBuf>,
    /// Folders folded shut.
    shut: HashSet<PathBuf>,
    /// Those on their way open or shut.
    folding: Vec<Folding>,
    /// The disk is being read; which time it is, so only the last answer counts.
    pub listing: bool,
    pub round: u64,
    pub run: Run,
    /// Shows only files with this outcome.
    pub show: Option<Status>,
    /// What the list shows, top to bottom, and a number that changes with it.
    pub pieces: Rc<[Piece]>,
    pub version: u64,
    /// How many files a run would take.
    pub count: usize,
}

/// A line of the list, by its place in `groups`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    /// A folder's line, or the one over files added by themselves, with how many show.
    Group(usize, usize),
    File(usize, usize),
    /// Under an open folder without files.
    Empty(usize),
    /// In place of a folder's files while it opens or shuts.
    Folding(usize),
}

// ── Public API ────────────────────────────
impl Bench {
    /// Adds paths that aren't there yet; one taken off before is back. Says whether anything changed.
    pub fn add(&mut self, paths: Vec<PathBuf>) -> bool {
        let before = (self.inputs.len(), self.removed.len());
        self.removed.retain(|file| !paths.iter().any(|path| file.starts_with(path)));
        let form = |path: &Path| path.to_string_lossy().to_lowercase();
        let mut known: HashSet<String> = self.inputs.iter().map(|path| form(path)).collect();
        self.inputs.extend(paths.into_iter().filter(|path| known.insert(form(path))));
        before != (self.inputs.len(), self.removed.len())
    }

    pub fn clear(&mut self) {
        // The run's outcomes go with their files; the round goes on, so a listing under way is dropped.
        *self = Bench { round: self.round + 1, version: self.version + 1, ..Bench::default() };
    }

    /// Takes one file off the list.
    pub fn remove_file(&mut self, path: &Path) {
        self.inputs.retain(|input| input != path);
        self.removed.insert(path.to_path_buf());
        if self.inputs.is_empty() {
            self.clear();
        } else {
            self.arrange();
        }
    }

    /// Takes an added folder off, with everything in it.
    pub fn remove_folder(&mut self, root: &Path) {
        self.inputs.retain(|input| input != root);
        if self.inputs.is_empty() {
            return self.clear();
        }
        let mut groups = (*self.groups).clone();
        groups.retain(|group| group.root.as_deref() != Some(root));
        self.found(groups);
    }

    /// Takes what a listing found.
    pub fn found(&mut self, groups: Vec<Group>) {
        self.groups = Rc::new(groups);
        self.arrange();
    }

    pub fn is_shut(&self, group: &Group) -> bool {
        group.root.as_ref().is_some_and(|root| self.shut.contains(root))
    }

    /// Opens an added folder, or shuts it.
    pub fn fold(&mut self, root: &Path, pace: Pace) {
        if !self.shut.remove(root) {
            self.shut.insert(root.to_path_buf());
        }
        if folding::turn(&mut self.folding, root, pace) {
            self.arrange();
        }
    }

    /// Whether `group` is drawn open.
    pub fn is_open(&self, group: &Group) -> bool {
        let shut = self.is_shut(group);
        self.folding(group).map_or(!shut, |folding| folding.is_open(shut))
    }

    /// How `group` is on its way open or shut, when it is.
    pub fn folding(&self, group: &Group) -> Option<&Folding> {
        self.folding.iter().find(|folding| folding.is_of(group.root.as_deref()))
    }

    /// Brings the folders on their way a step further; says whether the list changed.
    pub fn poll(&mut self, now: f64, tx: &mut Tx) -> bool {
        let step = folding::step(&mut self.folding, now, tx);
        if step == Step::Lines {
            self.arrange();
        }
        step != Step::Nothing
    }

    pub fn file(&self, group: usize, file: usize) -> Option<&File> {
        self.groups.get(group)?.files.get(file)
    }

    fn listed(&self) -> impl Iterator<Item = &File> {
        self.groups.iter().flat_map(|group| &group.files).filter(|file| !self.removed.contains(&*file.path))
    }

    /// The files a run would take.
    pub fn files(&self) -> Vec<PathBuf> {
        self.listed().map(|file| file.path.to_path_buf()).collect()
    }

    /// Shows only files with this outcome, or all again.
    pub fn show_only(&mut self, status: Status) {
        self.show = (self.show != Some(status)).then_some(status);
        self.arrange();
    }

    /// Outcomes came in: a list narrowed to one kind of them has others now.
    pub fn results_changed(&mut self) {
        if self.show.is_some() {
            self.arrange();
        }
    }

    /// Works out what the list shows. Looks at every file, so it runs on a change and never for a frame.
    pub fn arrange(&mut self) {
        let mut pieces = Vec::new();
        for (at, group) in self.groups.iter().enumerate() {
            let shows = |file: &File| {
                let outcome = || self.run.result(&file.path).map(|result| result.status);
                !self.removed.contains(&*file.path) && self.show.is_none_or(|status| outcome() == Some(status))
            };
            let shown: Vec<usize> = (0..group.files.len()).filter(|i| shows(&group.files[*i])).collect();
            if shown.is_empty() && (self.show.is_some() || group.root.is_none()) {
                continue;
            }
            pieces.push(Piece::Group(at, shown.len()));
            if let Some(folding) = self.folding.iter_mut().find(|folding| folding.is_of(group.root.as_deref())) {
                folding.files = shown.into_iter().take(folding.room()).collect();
                pieces.push(Piece::Folding(at));
                continue;
            }
            if self.is_shut(group) {
                continue;
            }
            if shown.is_empty() {
                pieces.push(Piece::Empty(at));
            }
            pieces.extend(shown.into_iter().map(|file| Piece::File(at, file)));
        }
        self.pieces = pieces.into();
        self.count = self.listed().count();
        self.version += 1;
    }
}

#[cfg(test)]
mod tests {
    use prepkit_core::batch::FileResult;

    use super::*;

    fn file(path: &str) -> File {
        File {
            path: Path::new(path).into(),
            name: super::super::files::name_of(Path::new(path)),
            inside: String::new(),
        }
    }

    fn bench() -> Bench {
        let mut bench = Bench::default();
        bench.add(vec!["D:/ui".into(), "D:/logo.png".into()]);
        bench.found(vec![
            Group {
                root: Some("D:/ui".into()),
                name: "ui".into(),
                files: vec![file("D:/ui/a.png"), file("D:/ui/b.png")],
            },
            Group { root: None, name: "Files".into(), files: vec![file("D:/logo.png")] },
        ]);
        bench
    }

    #[test]
    fn a_file_taken_off_stays_off_until_its_added_again() {
        let mut bench = bench();
        bench.remove_file(Path::new("D:/ui/a.png"));
        assert_eq!((bench.count, bench.files().len()), (2, 2));
        assert!(!bench.add(vec!["d:/logo.png".into()]), "it's there already, however it's written");
        assert!(bench.add(vec!["D:/ui/a.png".into()]));
        bench.arrange();
        assert_eq!(bench.count, 3);
    }

    #[test]
    fn a_single_file_goes_without_leaving_a_group_behind() {
        let mut bench = bench();
        bench.remove_file(Path::new("D:/logo.png"));
        assert_eq!(bench.inputs, [PathBuf::from("D:/ui")]);
        assert_eq!(*bench.pieces, [Piece::Group(0, 2), Piece::File(0, 0), Piece::File(0, 1)]);
        bench.remove_folder(Path::new("D:/ui"));
        assert!(bench.pieces.is_empty() && bench.inputs.is_empty());
    }

    #[test]
    fn folders_fold_and_an_outcome_narrows_the_list() {
        let mut bench = bench();
        bench.fold(Path::new("D:/ui"), Pace::default());
        assert_eq!(*bench.pieces, [Piece::Group(0, 2), Piece::Group(1, 1), Piece::File(1, 0)]);
        assert_eq!(bench.count, 3, "folded files still count");
        bench.fold(Path::new("D:/ui"), Pace::default());
        bench.run.begin(3);
        bench.run.take(vec![FileResult::new(Path::new("D:/ui/b.png"), Status::Failed, "")]);
        bench.show_only(Status::Failed);
        assert_eq!(*bench.pieces, [Piece::Group(0, 1), Piece::File(0, 1)]);
        bench.show_only(Status::Failed);
        assert_eq!(bench.pieces.len(), 5);
    }
}
