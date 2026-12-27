//! Update: the app's own updates from its GitHub releases. It checks after the start and every 6 hours while "Check for
//! updates" is on, and when the user asks; installing runs only on the user's click, and never while a tool runs. The
//! notice under the header and Settings show where it stands.

// ── Imports ───────────────────────────────
use std::path::{Path, PathBuf};
use std::time::Duration;

use iro_ui::rune::Tx;
use iro_ui::{Button, Size, Variant};

use crate::app::App;
use crate::config::INSTALLED;
use crate::release::{self, Release};

// ── Constants ─────────────────────────────
/// The first check waits for the window to settle, in seconds.
const FIRST: f64 = 10.0;
const EVERY: f64 = 6.0 * 60.0 * 60.0;

// ── Types ─────────────────────────────────
/// What the updater is doing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Checking,
    /// How much of the update has downloaded, 0 to 1, once that's known.
    Downloading(Option<f32>),
    Installing,
}

/// The running version and what GitHub has.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub current: &'static str,
    /// A newer version, once a check found one.
    pub latest: Option<String>,
    pub step: Option<Step>,
    /// Why the last check or install failed.
    pub error: Option<String>,
    /// An installed build that knows whose updates to take; a development run never checks.
    pub can_update: bool,
    /// A check has finished since the start.
    pub checked: bool,
    /// The newer release as it was signed, to download it by.
    release: Option<Release>,
    /// When the next check is due on the app's clock.
    next: Option<f64>,
    /// The version the user put off with "Later", until the next start.
    pub put_off: Option<String>,
}

impl Default for State {
    fn default() -> State {
        State {
            current: env!("CARGO_PKG_VERSION"),
            latest: None,
            step: None,
            error: None,
            can_update: INSTALLED && release::can_check(),
            checked: false,
            release: None,
            next: None,
            put_off: None,
        }
    }
}

impl State {
    /// The newer version the notice shows, if it shows.
    pub fn offered(&self) -> Option<&str> {
        self.latest.as_deref().filter(|latest| self.can_update && self.put_off.as_deref() != Some(latest))
    }

    /// The notice's words for where the update is.
    pub fn line(&self, latest: &str) -> String {
        match self.step {
            Some(Step::Downloading(Some(done))) => {
                format!("Downloading PrepKit {latest} {}%", (done * 100.0).round())
            }
            Some(Step::Downloading(None)) => format!("Downloading PrepKit {latest}"),
            Some(Step::Installing) => "Installing; PrepKit restarts".into(),
            _ => format!("PrepKit {latest} is out. You have {}.", self.current),
        }
    }

    /// One line on where updates stand, for Settings.
    pub fn standing(&self) -> String {
        if !self.can_update {
            return "This build doesn't update itself.".into();
        }
        match (self.step, &self.error, &self.latest) {
            (Some(Step::Checking), ..) => "Checking for updates".into(),
            (Some(_), _, latest) => self.line(latest.as_deref().unwrap_or_default()),
            (_, Some(error), _) => error.clone(),
            (_, _, Some(latest)) => format!("PrepKit {latest} is out."),
            _ if self.checked => "Up to date.".into(),
            _ => "Not checked yet.".into(),
        }
    }

    /// Whether an update is on its way in.
    pub fn busy(&self) -> bool {
        matches!(self.step, Some(Step::Downloading(_) | Step::Installing))
    }
}

// ── Private helpers ───────────────────────
/// Downloads the release a check found, starts its installer and quits, so it can take this version's place.
fn install(s: &mut App) {
    let Some((release, window)) = s.update.release.clone().zip(s.jobs.window()) else { return };
    if s.update.step.is_some() {
        return;
    }
    (s.update.step, s.update.error) = (Some(Step::Downloading(None)), None);
    let work = move |dir: PathBuf| {
        let mut told = 0;
        release::download(&release, &folder(&dir), move |done| {
            let percent = (done * 100.0) as u32;
            if percent > told {
                told = percent;
                window.update(move |s, _| s.update.step = Some(Step::Downloading(Some(percent as f32 / 100.0))));
            }
        })
    };
    s.jobs.run("download update", work, |s, file, _| match file {
        // A tool started meanwhile keeps the app: `poll` goes on once it's done.
        Ok(file) => (s.update.step, s.update_ready) = (Some(Step::Installing), Some(file)),
        Err(error) => (s.update.step, s.update.error) = (None, Some(error)),
    });
}

/// Starts the downloaded installer and quits, once no tool runs.
fn hand_over(s: &mut App) {
    let Some(file) = s.update_ready.take_if(|_| s.tools.running().is_none()) else { return };
    s.jobs.run(
        "install update",
        move |_| release::install(&file),
        |s, started, tx| match started {
            Ok(()) => tx.quit(),
            Err(error) => (s.update.step, s.update.error) = (None, Some(error)),
        },
    );
}

// ── Public API ────────────────────────────
/// Where a downloaded installer waits, in the app's own folder.
pub fn folder(dir: &Path) -> PathBuf {
    dir.join("update")
}

/// Looks for a newer version, unless this build can't update or the updater is busy.
pub fn check(s: &mut App) {
    if !s.update.can_update || s.update.step.is_some() {
        return;
    }
    (s.update.step, s.update.error) = (Some(Step::Checking), None);
    let current = s.update.current;
    s.jobs.run(
        "check for updates",
        move |_| release::check(current),
        |s, found, _| {
            s.update.step = None;
            match found {
                Ok(release) => {
                    s.update.checked = true;
                    s.update.latest = release.as_ref().map(|release| release.version.clone());
                    s.update.release = release;
                }
                // An update found earlier is still there to install.
                Err(error) => s.update.error = Some(error),
            }
        },
    );
}

/// Checks after the start and every 6 hours while "Check for updates" is on, and hands over to a downloaded installer.
pub fn poll(s: &mut App, now: f64, tx: &mut Tx) {
    hand_over(s);
    if !s.update.can_update || s.jobs.window().is_none() {
        return;
    }
    let mut next = *s.update.next.get_or_insert(now + FIRST);
    if now >= next {
        next = now + EVERY;
        s.update.next = Some(next);
        if s.settings.preferences.check_for_updates {
            check(s);
        }
    }
    tx.wake_after(Duration::from_secs_f64((next - now).max(0.0)));
}

/// The button that installs the newer version; it waits for a running tool.
pub fn install_button(s: &App) -> Button {
    Button::new(if s.tools.running().is_some() { "Update once it's done" } else { "Update and restart" })
        .key("install-update")
        .size(Size::Sm)
        .variant(Variant::Primary)
        .loading(s.update.busy())
        .disabled(s.update.step.is_some())
        .on_press(install)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_say_where_updates_stand() {
        let mut s = State { can_update: false, ..State::default() };
        assert_eq!(s.standing(), "This build doesn't update itself.");
        s.can_update = true;
        assert_eq!(s.standing(), "Not checked yet.");
        s.checked = true;
        assert_eq!(s.standing(), "Up to date.");
        s.latest = Some("9.0.0".into());
        assert_eq!(s.standing(), "PrepKit 9.0.0 is out.");
        s.error = Some("No network.".into());
        assert_eq!(s.standing(), "No network.");
        s.step = Some(Step::Downloading(Some(0.4)));
        assert_eq!(s.standing(), "Downloading PrepKit 9.0.0 40%");
    }

    #[test]
    fn a_newer_version_shows_until_its_put_off() {
        let mut s = State { latest: Some("9.0.0".into()), can_update: true, ..State::default() };
        assert_eq!(s.offered(), Some("9.0.0"));
        s.put_off = Some("9.0.0".into());
        assert_eq!(s.offered(), None);
        s.latest = Some("9.1.0".into());
        assert_eq!(s.offered(), Some("9.1.0"), "a still newer one shows again");
    }
}
