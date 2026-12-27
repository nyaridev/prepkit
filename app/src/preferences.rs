//! Preferences: changes the settings from the window. A change shows at once and is saved in the background a moment
//! later; a save that fails says why, and the next change tries again.

// ── Imports ───────────────────────────────
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use iro_ui::rune::{ColorScheme, Spring, Tx};

use crate::app::App;
use crate::settings::{self, Look, Preferences, Settings, Theme};
use crate::system::start;

// ── Constants ─────────────────────────────
/// How long a change waits for the next one before both are saved, in seconds: typing a name is many.
const WAIT: f64 = 0.3;

// ── State ─────────────────────────────────
/// What still has to be saved.
#[derive(Default)]
pub struct State {
    /// The settings as they were last handed to a save.
    saved: Option<Settings>,
    /// When the change not saved yet was seen, on the app's clock.
    changed: Option<f64>,
    /// How many saves were started.
    round: u64,
    /// The theme Windows' own parts of the window have; `None` before the first poll.
    painted: Option<Theme>,
}

impl State {
    /// For settings that were just read, so the first change is what's saved first.
    pub fn of(settings: &Settings) -> State {
        State { saved: Some(settings.clone()), ..State::default() }
    }
}

// ── Private helpers ───────────────────────
/// Makes Windows' own parts of the window light or dark too, whenever the theme changes, and eases the window into it.
fn paint(s: &mut App, tx: &mut Tx) {
    let theme = s.settings.look.theme;
    if s.saving.painted == Some(theme) {
        return;
    }
    if s.saving.painted.replace(theme).is_some() {
        // Every surface at one speed: each part's own would leave some of the window behind for a moment.
        tx.color_motion(Spring::new(0.24, 0.0));
    }
    tx.set_color_scheme(match theme {
        Theme::System => ColorScheme::System,
        Theme::Light => ColorScheme::Light,
        Theme::Dark => ColorScheme::Dark,
    });
}

/// Saves the settings in the background. Saves can overtake each other, so an older one never replaces a newer one.
fn save(s: &mut App) {
    static NEWEST: Mutex<u64> = Mutex::new(0);
    let settings = s.settings.clone();
    s.saving.saved = Some(settings.clone());
    s.saving.round += 1;
    let round = s.saving.round;
    let work = move |dir: std::path::PathBuf| {
        let mut newest = NEWEST.lock().unwrap_or_else(PoisonError::into_inner);
        if round < *newest {
            return Ok(());
        }
        *newest = round;
        settings::save(&dir, &settings)
    };
    s.jobs.run("save settings", work, |s, saved, tx| {
        if let Err(error) = saved {
            s.fail("Couldn't save the settings", error, tx);
        }
    });
}

// ── Public API ────────────────────────────
/// Paints the theme, and saves what changed once it has settled.
pub fn poll(s: &mut App, now: f64, tx: &mut Tx) {
    paint(s, tx);
    if s.saving.saved.as_ref() == Some(&s.settings) {
        s.saving.changed = None;
        return;
    }
    let left = *s.saving.changed.get_or_insert(now) + WAIT - now;
    if left > 0.0 {
        return tx.wake_after(Duration::from_secs_f64(left));
    }
    s.saving.changed = None;
    save(s);
}

/// Saves a change at once: the window closes, and nothing may ask again for a long time.
pub fn save_now(s: &mut App) {
    if unsaved(s).is_some() {
        s.saving.changed = None;
        save(s);
    }
}

/// The settings to save before the app ends, when the last change isn't saved yet.
pub fn unsaved(s: &App) -> Option<&Settings> {
    (s.saving.saved.as_ref() != Some(&s.settings)).then_some(&s.settings)
}

/// Changes how the window looks.
pub fn set_look(s: &mut App, change: fn(&mut Look)) {
    change(&mut s.settings.look);
}

/// Changes how the app starts, closes and updates.
pub fn set(s: &mut App, change: fn(&mut Preferences)) {
    change(&mut s.settings.preferences);
}

/// Turns starting with Windows on or off, there too; when Windows refuses, the switch goes back.
pub fn start_with_system(s: &mut App, on: bool) {
    s.settings.preferences.start_with_system = on;
    s.jobs.run(
        "start entry",
        move |_| start::sync(on),
        move |s, changed, tx| {
            if let Err(error) = changed {
                s.settings.preferences.start_with_system = !on;
                s.fail("Start with Windows didn't change", error, tx);
            }
        },
    );
}
