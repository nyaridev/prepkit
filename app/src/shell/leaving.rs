//! Leaving: ending the app never loses a running job. While a tool runs, Quit and a close that would end the app ask
//! first: keep going, or stop after the files at hand and quit then.

// ── Imports ───────────────────────────────
use iro_ui::rune::{El, Tx};
use iro_ui::style::Look;

use super::confirm::Confirm;
use super::curtain;
use crate::app::{self, App};

// ── State ─────────────────────────────────
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Staying,
    Asking,
    /// The user said to stop: the app ends once the files at hand are done.
    Stopping,
}

// ── Public API ────────────────────────────
/// Asks whether to end the app when something runs; false when nothing does.
pub fn asks(s: &mut App) -> bool {
    let running = s.tools.running().is_some();
    if running && s.leaving == State::Staying {
        s.leaving = State::Asking;
    }
    running
}

/// Ends the app, after asking when a tool runs. The question needs the window, which may be in the tray.
pub fn quit(s: &mut App, tx: &mut Tx) {
    if asks(s) {
        app::open(s);
    } else {
        curtain::quit(s, tx);
    }
}

fn stop(s: &mut App) {
    s.leaving = State::Stopping;
    s.tools.stop();
}

/// Ends the app once what was stopped is done, and drops the question when the work ended by itself meanwhile.
pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    if s.leaving == State::Staying || s.tools.running().is_some() {
        return false;
    }
    if std::mem::take(&mut s.leaving) == State::Stopping {
        curtain::quit(s, tx);
    }
    true
}

/// Draws the question while it's open.
pub fn dialog(s: &App, look: &Look, layer: &mut Vec<El>) {
    let (State::Asking | State::Stopping, Some(work)) = (s.leaving, s.tools.running()) else { return };
    let question = Confirm {
        key: "leaving",
        title: "Quit while it's still working?".into(),
        description: format!("{work} What's done so far stays."),
        cancel: "Keep going",
        confirm: "Stop and quit",
        busy: s.leaving == State::Stopping,
    };
    question.build(look, layer, |s: &mut App| s.leaving = State::Staying, stop);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake;

    #[test]
    fn quitting_asks_while_a_tool_runs_and_ends_once_it_stopped() {
        let mut rt = fake::window(fake::running());
        rt.update(quit);
        rt.frame(0.1);
        rt.click_by_role("button", "Keep going");
        assert_eq!(rt.state.leaving, State::Staying);
        rt.frame(1.0);
        rt.update(quit);
        rt.frame(1.1);
        rt.click_by_role("button", "Stop and quit");
        assert_eq!(rt.state.leaving, State::Stopping);
        rt.update(|s, tx| assert!(!poll(s, tx), "it waits for the files at hand"));
        rt.update(|s, tx| {
            fake::finish(s);
            assert!(poll(s, tx));
        });
        assert_eq!(rt.state.leaving, State::Staying);
    }

    #[test]
    fn closing_to_the_tray_goes_on_without_asking() {
        let mut rt = fake::window(fake::running());
        rt.update(curtain::close);
        assert_eq!(rt.state.leaving, State::Staying);
        let mut s = fake::running();
        s.settings.preferences.close_to_tray = false;
        let mut rt = fake::window(s);
        rt.update(curtain::close);
        assert_eq!(rt.state.leaving, State::Asking);
    }
}
