//! Ffmpeg: whether Audio Convert has the ffmpeg it needs, and getting it when the user asks: PrepKit downloads it and
//! adds it to the user's PATH. It's looked for the first time Audio Convert opens, and again whenever the window comes to
//! the front without one.

// ── Imports ───────────────────────────────
use std::path::PathBuf;

use iro_ui::rune::{El, Tx, col};
use iro_ui::style::Look;
use iro_ui::{Badge, BadgeTone, BannerTone, Button, ProgressBar, Size, Variant, icons, tooltip};
use prepkit_core::ffmpeg::{self, FfmpegInfo, InstallOptions, InstallProgress, Stage};

use super::Tool;
use crate::app::App;
use crate::shell::Notice;
use crate::theme::{plain, px, words};

// ── State ─────────────────────────────────
#[derive(Clone, Debug, Default)]
pub enum State {
    /// Nobody has looked yet.
    #[default]
    Unknown,
    Looking,
    Found(FfmpegInfo),
    /// There's none, and why getting it failed, if it did.
    Missing(Option<String>),
    /// How far getting it is, once that's known.
    Installing(Option<InstallProgress>),
}

impl State {
    pub fn path(&self) -> Option<PathBuf> {
        match self {
            State::Found(info) => Some(info.path.clone()),
            _ => None,
        }
    }

    pub fn is_installing(&self) -> bool {
        matches!(self, State::Installing(_))
    }

    /// The app ends without it: PATH changes last, so nothing is left half done.
    pub fn give_up(&mut self) {
        if self.is_installing() {
            *self = State::Missing(None);
        }
    }
}

// ── Private helpers ───────────────────────
fn search(s: &mut App) {
    s.tools.ffmpeg = State::Looking;
    s.jobs.run(
        "find ffmpeg",
        |_| Ok(ffmpeg::locate()),
        |s, found, _| {
            s.tools.ffmpeg = match found {
                Ok(Some(info)) => State::Found(info),
                Ok(None) => State::Missing(None),
                Err(error) => State::Missing(Some(error)),
            };
        },
    );
}

fn install(s: &mut App, _: &mut Tx) {
    let Some(window) = s.jobs.window().filter(|_| !s.tools.ffmpeg.is_installing()) else { return };
    s.tools.ffmpeg = State::Installing(None);
    let work = move |_| {
        // The download reports every 256 KB; a percent at a time is enough to see it move.
        let told = std::cell::Cell::new(None);
        let report = |progress: InstallProgress| {
            let percent = progress.total.map(|total| progress.downloaded * 100 / total.max(1));
            let now = Some((progress.stage, percent.unwrap_or(progress.downloaded >> 20)));
            if told.replace(now) != now {
                window.update(move |s, _| {
                    if s.tools.ffmpeg.is_installing() {
                        s.tools.ffmpeg = State::Installing(Some(progress));
                    }
                });
            }
        };
        ffmpeg::install(&InstallOptions::default(), report).map_err(|error| format!("{error:#}"))
    };
    s.jobs.run("install ffmpeg", work, |s, installed, _| {
        s.tools.ffmpeg = match installed {
            Ok(info) => State::Found(info),
            Err(error) => State::Missing(Some(error)),
        };
    });
}

fn stands(progress: Option<&InstallProgress>) -> String {
    let Some(progress) = progress else { return "Starting…".into() };
    let mb = |bytes: u64| bytes >> 20;
    match (progress.stage, progress.total) {
        (Stage::Downloading, Some(total)) => format!("Downloading… {} of {} MB", mb(progress.downloaded), mb(total)),
        (Stage::Downloading, None) => format!("Downloading… {} MB", mb(progress.downloaded)),
        (Stage::Verifying, _) => "Checking the download…".into(),
        (Stage::Extracting, _) => "Unpacking…".into(),
        (Stage::AddingToPath, _) => "Adding it to your PATH…".into(),
    }
}

// ── Public API ────────────────────────────
/// Looks for ffmpeg, unless that was done before.
pub fn look(s: &mut App) {
    if matches!(s.tools.ffmpeg, State::Unknown) && s.jobs.window().is_some() {
        search(s);
    }
}

/// Looks again when there was none: the user may have installed it meanwhile.
pub fn look_again(s: &mut App) {
    if matches!(s.tools.ffmpeg, State::Missing(_)) && s.jobs.window().is_some() {
        search(s);
    }
}

/// Which ffmpeg is used, in a word.
pub fn badge(s: &App, look: &Look) -> Option<El> {
    match &s.tools.ffmpeg {
        State::Found(info) => {
            let badge = Badge::new(format!("ffmpeg {}", info.version)).tone(BadgeTone::Success).build(look);
            Some(tooltip(badge, info.path.to_string_lossy()))
        }
        State::Unknown | State::Looking => Some(Badge::new("Looking for ffmpeg…").build(look)),
        State::Missing(_) => Some(Badge::new("No ffmpeg").tone(BadgeTone::Warning).build(look)),
        State::Installing(_) => None,
    }
}

/// Says under the header that Audio Convert needs ffmpeg, and offers to get it.
pub fn notice(s: &App, look: &Look) -> Option<El> {
    if s.settings.tool != Tool::AudioConvert || s.in_settings {
        return None;
    }
    let (progress, error) = match &s.tools.ffmpeg {
        State::Missing(error) => (None, error.as_ref()),
        State::Installing(progress) => (Some(progress.as_ref()), None),
        _ => return None,
    };
    let tone = if progress.is_some() { BannerTone::Info } else { BannerTone::Warning };
    let notice = Notice::with(tone, |c| {
        let Some(progress) = progress else {
            let line = "Audio needs ffmpeg. PrepKit can download it (about 200 MB) and add it to your PATH, so other \
                        tools can use it too.";
            let error = error.map(|e| words(c, e, "--iro-text-sm", "--iro-danger").wrap().selectable(true));
            return col().child(plain(c, line).wrap()).children(error);
        };
        let done = progress.filter(|progress| progress.stage == Stage::Downloading);
        let done = done.and_then(|p| Some(p.downloaded as f32 / p.total.filter(|total| *total > 0)? as f32));
        let bar = ProgressBar::new(done).label("Getting ffmpeg").build(c).w(px(c, "--iro-space-6") * 8.0);
        col().gap(px(c, "--iro-space-1")).child(plain(c, stands(progress))).child(bar)
    });
    let get = Button::new("Download ffmpeg").key("get-ffmpeg").size(Size::Sm).variant(Variant::Primary);
    let get = progress.is_none().then(|| get.icon(&icons::DOWNLOAD).on_press(install));
    Some(notice.actions(get).build(look).key("ffmpeg"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_notice_says_how_far_it_is() {
        let at = |stage, downloaded, total| stands(Some(&InstallProgress { stage, downloaded, total }));
        assert_eq!(stands(None), "Starting…");
        assert_eq!(at(Stage::Downloading, 52 << 20, Some(205 << 20)), "Downloading… 52 of 205 MB");
        assert_eq!(at(Stage::Downloading, 52 << 20, None), "Downloading… 52 MB");
        assert_eq!(at(Stage::Extracting, 0, None), "Unpacking…");
    }
}
