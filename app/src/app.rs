//! App: what the window shows, and how its slow work runs: reading disks and running tools happen off the window's thread,
//! and their answers come back to the state.

// ── Imports ───────────────────────────────
use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;

use iro_ui::rune::{AppHandle, KeyEvent, LaunchArgs, Tx, task};
use iro_ui::{Toast, ToastTone, Toasts, WindowDropState};

use crate::settings::{self, Settings};
use crate::shell::{curtain, leaving, text_menu};
use crate::system::pick::{self, Pick};
use crate::system::{edge, start};
use crate::{keys, preferences, release, tools, update};

// ── Types ─────────────────────────────────
/// A named state of the window, for a picture.
pub type Scene = (&'static str, fn(&mut App));

/// Everything the window shows.
pub struct App {
    pub jobs: Jobs,
    pub settings: Settings,
    pub saving: preferences::State,
    /// The window drew its own frame at start; a changed setting applies at the next one.
    pub own_frame: bool,
    /// The window is snapped to a part of the screen.
    pub snapped: bool,
    /// Settings shows in place of the open tool.
    pub in_settings: bool,
    pub tools: tools::State,
    /// Files are dragged over the window.
    pub drop: WindowDropState,
    /// Whether the view runs at each step of a resize (`shell::view`).
    pub follows_size: Cell<bool>,
    pub update: update::State,
    /// A downloaded installer, waiting for a tool to finish.
    pub update_ready: Option<PathBuf>,
    pub toasts: Toasts,
    /// Where the header's right-click menu is open.
    pub window_menu: Option<(f32, f32)>,
    /// What was picked in a menu, done at the next poll: a menu can't reach the window.
    pub act: Option<Act>,
    /// How the window opens and closes.
    pub curtain: curtain::State,
    /// The right-click menu of a text field or of selected text.
    pub text_menu: Option<text_menu::State>,
    /// The question whether to end the app while a tool runs.
    pub leaving: leaving::State,
}

/// Something to do with the window at hand.
pub type Act = Box<dyn FnOnce(&mut App, &mut Tx)>;

/// Runs work off the window's thread. A window on made-up data (a scene, a test) has none, so nothing there touches the
/// disk.
#[derive(Clone, Default)]
pub struct Jobs(Option<Live>);

#[derive(Clone)]
struct Live {
    window: AppHandle<App>,
    /// Where the settings are saved.
    dir: PathBuf,
}

// ── Public API ────────────────────────────
/// Runs `work`. One that crashes, on a file no reader expects, ends as an error like any other: Rune only ends its thread's
/// task, and whoever waits for the answer would wait forever.
pub fn to_its_end<T>(work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|_| Err("An error in PrepKit stopped it.".into()))
}

impl Jobs {
    pub fn new(window: AppHandle<App>, dir: PathBuf) -> Jobs {
        Jobs(Some(Live { window, dir }))
    }

    /// Runs `work` with the settings folder in the background, then `done` with its answer on the window's thread, also
    /// when `work` crashed.
    pub fn run<T: Send + 'static>(
        &self,
        name: &'static str,
        work: impl FnOnce(PathBuf) -> Result<T, String> + Send + 'static,
        done: impl FnOnce(&mut App, Result<T, String>, &mut Tx) + Send + 'static,
    ) {
        let Some(Live { window, dir }) = self.0.clone() else { return };
        let job = move || {
            let answer = to_its_end(|| work(dir));
            window.update(move |s, tx| done(s, answer, tx));
        };
        if let Err(error) = task::spawn(name, job) {
            eprintln!("prepkit: can't start {name}: {error}");
        }
    }

    /// The window, for work that reports how far it is; `None` on made-up data.
    pub fn window(&self) -> Option<AppHandle<App>> {
        self.0.as_ref().map(|live| live.window.clone())
    }
}

impl App {
    pub fn new(jobs: Jobs, settings: Settings, own_frame: bool) -> App {
        App {
            jobs,
            saving: preferences::State::of(&settings),
            tools: tools::State::new(&settings),
            settings,
            own_frame,
            snapped: false,
            in_settings: false,
            drop: WindowDropState::default(),
            follows_size: Cell::new(true),
            update: update::State::default(),
            update_ready: None,
            toasts: Toasts::default(),
            window_menu: None,
            act: None,
            curtain: curtain::State::default(),
            text_menu: None,
            leaving: leaving::State::default(),
        }
    }

    /// What the app does once it runs: clears old downloads and settles whether it starts with Windows.
    pub fn start(&mut self, _: &mut Tx) {
        let clean = |dir: PathBuf| {
            release::clean(&update::folder(&dir));
            Ok(())
        };
        self.jobs.run("clean up", clean, |_, _, _| {});
        let wanted = self.settings.preferences.start_with_system;
        self.jobs.run(
            "start entry",
            move |dir| {
                let choice = start::take_installer_choice(&dir);
                // The installer's box wins once; otherwise a wanted entry that got lost is put back, and none is removed.
                // The app works without it, and Settings says why when the user changes it.
                if choice.is_some() || wanted {
                    let _ = start::sync(choice.unwrap_or(wanted));
                }
                Ok(choice)
            },
            |s, choice, _| {
                if let Ok(Some(on)) = choice {
                    s.settings.preferences.start_with_system = on;
                }
            },
        );
    }

    /// Says for a moment that something failed, and why.
    pub fn fail(&mut self, what: impl Into<String>, why: String, tx: &mut Tx) {
        self.toasts.show(Toast::new(what).description(why).tone(ToastTone::Error), tx.clock());
    }
}

/// Does what was picked in the taskbar button's or the tray icon's menu.
pub fn do_pick(s: &mut App, pick: Pick, tx: &mut Tx) {
    match pick {
        Pick::Tool(tool) => tools::show(s, tool),
        Pick::Settings => s.in_settings = true,
        Pick::Quit => leaving::quit(s, tx),
    }
}

/// PrepKit was started again while it runs: it comes to the front, with what that start asked for.
pub fn started_again(s: &mut App, start: LaunchArgs, tx: &mut Tx) {
    let picked = pick::picked(start.args.into_iter().filter_map(|arg| arg.into_string().ok()));
    open_with(s, picked, tx);
}

/// Brings the window to the front and does what was picked; Quit leaves it as it is.
pub fn open_with(s: &mut App, picked: Option<Pick>, tx: &mut Tx) {
    if picked != Some(Pick::Quit) {
        open(s);
    }
    if let Some(picked) = picked {
        do_pick(s, picked, tx);
    }
}

/// Brings the window to the front.
pub fn open(s: &mut App) {
    if let Some(window) = s.jobs.window() {
        curtain::stay(s);
        window.open();
    }
}

/// The window closed, however it was: without "Close to tray" that ends the app, unless a tool still runs.
pub fn closed(s: &mut App, tx: &mut Tx) {
    curtain::closed(s);
    if !s.settings.preferences.close_to_tray && s.tools.running().is_none() {
        // `quitting` saves, as this app is over before a job would be.
        tx.quit();
    } else {
        preferences::save_now(s);
    }
}

/// The app ends: saves a change made in the last moment. There's no time left for a job, so it's done here.
pub fn quitting(s: &mut App, _: &mut Tx) {
    if let (Some(settings), Some(live)) = (preferences::unsaved(s), &s.jobs.0)
        && let Err(error) = settings::save(&live.dir, settings)
    {
        eprintln!("prepkit: {error}");
    }
}

/// The window came to the front, or left it.
pub fn focused(s: &mut App, front: bool, _: &mut Tx) {
    if front {
        tools::ffmpeg::look_again(s);
    }
}

/// A key anywhere in the window, before anything that has the focus.
pub fn key(s: &mut App, event: &KeyEvent, tx: &mut Tx) -> bool {
    keys::press(s, event, tx)
}

/// Runs after every event and whenever something's time is up; says whether the window changed.
pub fn poll(s: &mut App, now: f64, tx: &mut Tx) -> bool {
    let acted = s.act.take().map(|act| act(s, tx)).is_some();
    text_menu::poll(s, tx);
    let worked = tools::poll(s, now, tx);
    preferences::poll(s, now, tx);
    update::poll(s, now, tx);
    let snapped = std::mem::replace(&mut s.snapped, s.own_frame && edge::snapped()) != s.snapped;
    let toasts = s.toasts.poll(now, tx);
    curtain::poll(s, now, tx) | acted | worked | snapped | toasts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crashed_job_still_answers() {
        let (tell, told) = std::sync::mpsc::channel();
        let work = || -> Result<(), String> { panic!("a file nobody can read") };
        task::spawn("crash", move || tell.send(to_its_end(work)).unwrap()).unwrap();
        let answer = told.recv_timeout(std::time::Duration::from_secs(5)).expect("the window hears of its end");
        assert_eq!(answer, Err("An error in PrepKit stopped it.".into()));
        assert_eq!(to_its_end(|| Ok(7)), Ok(7));
    }
}
