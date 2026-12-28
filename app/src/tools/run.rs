//! Run: a tool at work: started on the files listed then, watched while it goes, and stopped. Each file's outcome stays
//! until the next run.

// ── Imports ───────────────────────────────
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use iro_ui::rune::{AppHandle, Tx, task};
use prepkit_core::batch::{FileResult, Status, Summary};
use prepkit_core::{audio, pixel_fix};

use super::Tool;
use crate::app::App;

// ── Constants ─────────────────────────────
/// How long outcomes gather before the window shows them: small images are done by the thousand each second.
const GATHER: Duration = Duration::from_millis(33);

// ── Types ─────────────────────────────────
/// Where a run is, or how the last one went.
#[derive(Default)]
pub struct Run {
    /// Stops the run at hand; none while nothing runs.
    cancel: Option<Arc<AtomicBool>>,
    /// Which run it is, so what's left of an earlier one is told apart.
    round: u64,
    pub total: usize,
    results: HashMap<PathBuf, FileResult>,
    counts: [usize; 3],
    /// A run has ended, and how.
    pub ended: Option<End>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Done,
    Stopped,
}

/// Outcomes on their way to the window.
#[derive(Default)]
struct Inbox {
    results: Mutex<Vec<FileResult>>,
    /// The window was told there are some.
    told: AtomicBool,
}

// ── Reading it ────────────────────────────
fn place(status: Status) -> usize {
    match status {
        Status::Written => 0,
        Status::Skipped => 1,
        Status::Failed => 2,
    }
}

impl Run {
    pub fn is_running(&self) -> bool {
        self.cancel.is_some()
    }

    /// The user asked it to stop, and it's finishing the files at hand.
    pub fn is_stopping(&self) -> bool {
        self.cancel.as_ref().is_some_and(|cancel| cancel.load(Ordering::Relaxed))
    }

    pub fn done(&self) -> usize {
        self.counts.iter().sum()
    }

    pub fn count(&self, status: Status) -> usize {
        self.counts[place(status)]
    }

    pub fn result(&self, path: &Path) -> Option<&FileResult> {
        self.results.get(path)
    }

    pub fn stop(&self) {
        if let Some(cancel) = &self.cancel {
            cancel.store(true, Ordering::Relaxed);
        }
    }

    // ── Moving it on ──────────────────────
    /// Starts anew, for `total` files; gives the flag that stops it.
    pub fn begin(&mut self, total: usize) -> Arc<AtomicBool> {
        let cancel = Arc::new(AtomicBool::new(false));
        *self = Run { cancel: Some(cancel.clone()), round: self.round + 1, total, ..Run::default() };
        cancel
    }

    pub fn take(&mut self, results: Vec<FileResult>) {
        for result in results {
            self.counts[place(result.status)] += 1;
            self.results.insert(result.path.clone(), result);
        }
    }

    pub fn end(&mut self, how: End) {
        (self.cancel, self.ended) = (None, Some(how));
    }
}

// ── Private helpers ───────────────────────
fn deliver(window: &AppHandle<App>, tool: Tool, round: u64, inbox: &Arc<Inbox>) {
    let (window, inbox) = (window.clone(), inbox.clone());
    let tell = move || {
        window.update(move |s, _| {
            inbox.told.store(false, Ordering::Release);
            let results = std::mem::take(&mut *inbox.results.lock().unwrap_or_else(PoisonError::into_inner));
            let bench = s.tools.bench_mut(tool);
            if bench.run.round == round && !results.is_empty() {
                bench.run.take(results);
                bench.results_changed();
            }
        });
    };
    if let Err(error) = task::spawn_after("results", GATHER, tell) {
        eprintln!("prepkit: can't show results yet: {error}");
    }
}

/// The run is over, however it ended: the tool can be started again, and the app can close.
pub(super) fn ended(s: &mut App, tool: Tool, summary: Result<Summary, String>, tx: &mut Tx) {
    let bench = s.tools.bench_mut(tool);
    let how = match &summary {
        Ok(summary) => {
            // Files that went away since they were listed aren't in it.
            bench.run.total = summary.total;
            if summary.cancelled { End::Stopped } else { End::Done }
        }
        Err(_) => End::Stopped,
    };
    bench.run.end(how);
    bench.results_changed();
    if let Err(error) = summary {
        s.fail(format!("{} stopped", tool.name()), error, tx);
    }
}

// ── Public API ────────────────────────────
/// Starts `tool` on its listed files with the options as they are now.
pub fn start(s: &mut App, tool: Tool) {
    let bench = s.tools.bench_mut(tool);
    let files = bench.files();
    if files.is_empty() || bench.run.is_running() {
        return;
    }
    let ffmpeg = s.tools.ffmpeg.path();
    if tool == Tool::AudioConvert && ffmpeg.is_none() {
        return;
    }
    let bench = s.tools.bench_mut(tool);
    bench.show = None;
    let cancel = bench.run.begin(files.len());
    let round = bench.run.round;
    bench.arrange();
    let (pixel, sound) = (s.settings.pixel_fix.clone(), s.settings.audio.clone());
    let (window, inbox) = (s.jobs.window(), Arc::new(Inbox::default()));
    let left = inbox.clone();
    let work = move |_| {
        let on_result = |result: &FileResult, _: usize, _: usize| {
            inbox.results.lock().unwrap_or_else(PoisonError::into_inner).push(result.clone());
            if let Some(window) = &window
                && !inbox.told.swap(true, Ordering::AcqRel)
            {
                deliver(window, tool, round, &inbox);
            }
        };
        Ok(match (tool, ffmpeg) {
            (Tool::AudioConvert, Some(ffmpeg)) => audio::run(&files, &sound, &ffmpeg, &cancel, on_result),
            _ => pixel_fix::run(&files, &pixel, &cancel, on_result),
        })
    };
    s.jobs.run(tool.name(), work, move |s, summary, tx| {
        let results = std::mem::take(&mut *left.results.lock().unwrap_or_else(PoisonError::into_inner));
        s.tools.bench_mut(tool).run.take(results);
        ended(s, tool, summary, tx);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_counts_its_outcomes_and_a_new_one_starts_empty() {
        let result = |name: &str, status| FileResult::new(Path::new(name), status, "");
        let mut run = Run::default();
        let cancel = run.begin(4);
        run.take(vec![result("a", Status::Written), result("b", Status::Failed)]);
        run.take(vec![result("c", Status::Written)]);
        assert_eq!((run.done(), run.count(Status::Written), run.count(Status::Failed)), (3, 2, 1));
        assert!(run.is_running() && !run.is_stopping());
        run.stop();
        assert!(run.is_stopping() && cancel.load(Ordering::Relaxed));
        run.end(End::Stopped);
        assert!(!run.is_running() && run.result(Path::new("b")).is_some());
        run.begin(1);
        assert_eq!((run.done(), run.ended), (0, None));
        assert!(run.result(Path::new("b")).is_none());
    }
}
