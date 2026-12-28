//! Settings: what the app remembers between runs, saved as `settings.json` in its folder: the open tool, each tool's
//! options, and how the app looks and behaves. Added files and folders are never part of it. A missing or wrong field takes
//! its default, so the Tauri version's file still loads.

// ── Imports ───────────────────────────────
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use prepkit_core::audio::{self, AudioOptions, Mode};
use prepkit_core::pixel_fix::{Output, PixelFixOptions};
use serde_json::{Value, json};

use crate::tools::Tool;

// ── Constants ─────────────────────────────
const FILE_NAME: &str = "settings.json";
const TEMP_NAME: &str = "settings.json.tmp";
/// Where a file that couldn't be read goes, so saving never destroys it.
const BROKEN_NAME: &str = "settings.broken.json";
/// How often a file that's there but can't be read is tried again, and how long after.
const RETRIES: usize = 10;
const RETRY: Duration = Duration::from_millis(50);
/// The targets the window offers, in dBFS.
pub const TARGETS: (f64, f64) = (-60.0, 0.0);
/// The longest folder name, prefix or suffix.
const NAME_LENGTH: usize = 32;

// ── State ─────────────────────────────────
/// Settings files that couldn't be read, until a save has put them aside.
static UNREAD: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

// ── Types ─────────────────────────────────
/// Everything the app remembers. The options start as the core's own defaults, which are the CLI's too.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settings {
    pub tool: Tool,
    pub pixel_fix: PixelFixOptions,
    pub view: FileView,
    pub audio: AudioOptions,
    pub look: Look,
    pub preferences: Preferences,
}

/// How the images are listed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FileView {
    #[default]
    List,
    Grid,
}

/// Light or dark; `System` follows Windows' own setting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    pub theme: Theme,
    /// Windows' own title bar instead of the app's; applies at the next start.
    pub native_frame: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Preferences {
    /// Look for a newer release at start and every 6 hours.
    pub check_for_updates: bool,
    /// Start, hidden, when the user signs in.
    pub start_with_system: bool,
    /// Closing the window hides it in the tray; Quit is in the tray icon's menu.
    pub close_to_tray: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self { check_for_updates: true, start_with_system: false, close_to_tray: true }
    }
}

// ── Names in the file ─────────────────────
const TOOLS: [(&str, Tool); 2] = [("pixel-fix", Tool::PixelFix), ("audio-convert", Tool::AudioConvert)];
const VIEWS: [(&str, FileView); 2] = [("list", FileView::List), ("grid", FileView::Grid)];
const THEMES: [(&str, Theme); 3] = [("system", Theme::System), ("light", Theme::Light), ("dark", Theme::Dark)];
const OUTPUTS: [(&str, Output); 3] =
    [("replace", Output::Replace), ("folder", Output::Folder), ("prefix", Output::Prefix)];
const MODES: [(&str, Mode); 2] = [("peak", Mode::Peak), ("rms", Mode::Rms)];
/// Leaves each audio file in its own format.
const KEEP: &str = "keep";

fn name_of<T: PartialEq>(names: &[(&'static str, T)], value: &T) -> &'static str {
    names.iter().find(|(_, known)| known == value).map_or("", |(name, _)| name)
}

fn named<T: Copy>(names: &[(&str, T)], saved: &Value, default: T) -> T {
    names.iter().find(|(name, _)| saved.as_str() == Some(name)).map_or(default, |(_, value)| *value)
}

// ── Private helpers ───────────────────────
fn switch(saved: &Value, default: bool) -> bool {
    saved.as_bool().unwrap_or(default)
}

fn name(saved: &Value, default: &str) -> String {
    saved.as_str().map_or_else(|| default.to_string(), clean_name)
}

fn target(saved: &Value, default: f64) -> f64 {
    saved.as_f64().map_or(default, |target| target.clamp(TARGETS.0, TARGETS.1))
}

/// The output format, or none to keep each file's own. The first version had a switch of its own beside it.
fn format(audio: &Value) -> Option<String> {
    let saved = match (&audio["format"], audio["convertEnabled"].as_bool()) {
        (Value::Null, Some(true)) => &audio["convertFormat"],
        (format, _) => format,
    };
    saved.as_str().filter(|format| audio::FORMATS.contains(format)).map(String::from)
}

fn read(saved: &Value) -> Settings {
    let default = Settings::default();
    let (pixel, audio, look, preferences) =
        (&saved["pixelFix"], &saved["audio"], &saved["look"], &saved["preferences"]);
    let tool = match saved["lastTab"].as_str() {
        // What the first version called it.
        Some("audio-normalize") => Tool::AudioConvert,
        _ => named(&TOOLS, &saved["lastTab"], default.tool),
    };
    Settings {
        tool,
        pixel_fix: PixelFixOptions {
            recursive: switch(&pixel["recursive"], default.pixel_fix.recursive),
            output: named(&OUTPUTS, &pixel["output"], default.pixel_fix.output),
            folder: name(&pixel["folder"], &default.pixel_fix.folder),
            prefix: name(&pixel["prefix"], &default.pixel_fix.prefix),
            ..default.pixel_fix
        },
        view: named(&VIEWS, &pixel["view"], default.view),
        audio: AudioOptions {
            normalize: switch(&audio["normalize"], default.audio.normalize),
            mode: named(&MODES, &audio["mode"], default.audio.mode),
            target_peak: target(&audio["targetPeak"], default.audio.target_peak),
            target_rms: target(&audio["targetRms"], default.audio.target_rms),
            convert: format(audio),
            suffix: name(&audio["suffix"], &default.audio.suffix),
            ..default.audio
        },
        look: Look {
            theme: named(&THEMES, &look["theme"], default.look.theme),
            native_frame: switch(&look["nativeFrame"], default.look.native_frame),
        },
        preferences: Preferences {
            check_for_updates: switch(&preferences["checkForUpdates"], default.preferences.check_for_updates),
            start_with_system: switch(&preferences["startWithSystem"], default.preferences.start_with_system),
            close_to_tray: switch(&preferences["closeToTray"], default.preferences.close_to_tray),
        },
    }
}

fn write(s: &Settings) -> Value {
    json!({
        "lastTab": name_of(&TOOLS, &s.tool),
        "pixelFix": {
            "recursive": s.pixel_fix.recursive,
            "output": name_of(&OUTPUTS, &s.pixel_fix.output),
            "folder": s.pixel_fix.folder,
            "prefix": s.pixel_fix.prefix,
            "view": name_of(&VIEWS, &s.view),
        },
        "audio": {
            "normalize": s.audio.normalize,
            "mode": name_of(&MODES, &s.audio.mode),
            "targetPeak": s.audio.target_peak,
            "targetRms": s.audio.target_rms,
            "format": s.audio.convert.as_deref().unwrap_or(KEEP),
            "suffix": s.audio.suffix,
        },
        "look": { "theme": name_of(&THEMES, &s.look.theme), "nativeFrame": s.look.native_frame },
        "preferences": {
            "checkForUpdates": s.preferences.check_for_updates,
            "startWithSystem": s.preferences.start_with_system,
            "closeToTray": s.preferences.close_to_tray,
        },
    })
}

// ── Public API ────────────────────────────
/// What of `typed` can be part of a file name on Windows.
pub fn clean_name(typed: &str) -> String {
    typed.chars().filter(|c| !r#"\/:*?"<>|"#.contains(*c) && !c.is_control()).take(NAME_LENGTH).collect()
}

/// The saved settings, or the defaults when there are none yet. A file that's there but can't be read gives the defaults
/// too, and is kept: the next save puts it aside.
pub fn load(dir: &Path) -> Settings {
    let path = dir.join(FILE_NAME);
    let mut tries = 0..RETRIES;
    let text = loop {
        match fs::read_to_string(&path) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Settings::default(),
            // Another program, such as a virus scanner, holds it for a moment.
            Err(error) if error.kind() != ErrorKind::InvalidData && tries.next().is_some() => thread::sleep(RETRY),
            text => break text.map_err(|error| error.to_string()),
        }
    };
    match text.and_then(|text| serde_json::from_str(&text).map_err(|error| error.to_string())) {
        Ok(saved) => read(&saved),
        Err(error) => {
            eprintln!("prepkit: can't read {}: {error}", path.display());
            UNREAD.lock().unwrap_or_else(PoisonError::into_inner).push(path);
            Settings::default()
        }
    }
}

/// Saves the settings through a temporary file, so a crash never leaves half of one.
pub fn save(dir: &Path, settings: &Settings) -> Result<(), String> {
    let (path, temp) = (dir.join(FILE_NAME), dir.join(TEMP_NAME));
    let mut unread = UNREAD.lock().unwrap_or_else(PoisonError::into_inner);
    let mut keep_unread = || {
        if unread.contains(&path) {
            match fs::rename(&path, dir.join(BROKEN_NAME)) {
                Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
                _ => unread.retain(|kept| *kept != path),
            }
        }
        Ok(())
    };
    fs::create_dir_all(dir)
        .and_then(|()| fs::write(&temp, format!("{:#}\n", write(settings))))
        .and_then(|()| keep_unread())
        .and_then(|()| fs::rename(&temp, &path))
        .map_err(|error| format!("Can't save {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_saved_gives_the_cores_own_defaults() {
        let folder = tempfile::tempdir().unwrap();
        let settings = load(folder.path());
        assert_eq!(settings.pixel_fix, PixelFixOptions::default());
        assert_eq!(settings.audio, AudioOptions::default());
        assert!(!settings.preferences.start_with_system, "starting with Windows is the user's choice");
        assert!(settings.preferences.close_to_tray && settings.preferences.check_for_updates);
        fs::write(folder.path().join(FILE_NAME), "{ not json").unwrap();
        assert_eq!(load(folder.path()), Settings::default());
    }

    /// Holds the settings file as a virus scanner does: nobody else can read it meanwhile.
    #[cfg(windows)]
    fn hold(dir: &Path) -> fs::File {
        use std::os::windows::fs::OpenOptionsExt;
        fs::OpenOptions::new().read(true).share_mode(0).open(dir.join(FILE_NAME)).unwrap()
    }

    #[cfg(windows)]
    #[test]
    fn a_file_held_for_a_moment_is_read_after_it() {
        let folder = tempfile::tempdir().unwrap();
        let saved = Settings { tool: Tool::AudioConvert, view: FileView::Grid, ..Settings::default() };
        save(folder.path(), &saved).unwrap();
        let held = hold(folder.path());
        let scanner = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(150));
            drop(held);
        });
        assert_eq!(load(folder.path()), saved);
        scanner.join().unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn a_file_that_cant_be_read_is_never_saved_over() {
        let folder = tempfile::tempdir().unwrap();
        let saved = Settings { tool: Tool::AudioConvert, view: FileView::Grid, ..Settings::default() };
        save(folder.path(), &saved).unwrap();
        let before = fs::read(folder.path().join(FILE_NAME)).unwrap();
        let held = hold(folder.path());
        let mut settings = load(folder.path());
        assert_eq!(settings, Settings::default());
        settings.look.theme = Theme::Dark;
        assert!(save(folder.path(), &settings).is_err(), "it's still held");
        drop(held);
        assert_eq!(fs::read(folder.path().join(FILE_NAME)).unwrap(), before);
        // Twice, as the second one must not take the kept file's place.
        save(folder.path(), &settings).unwrap();
        save(folder.path(), &settings).unwrap();
        assert_eq!(load(folder.path()), settings);
        assert_eq!(fs::read(folder.path().join("settings.broken.json")).unwrap(), before);
    }

    #[test]
    fn a_broken_file_is_kept_aside() {
        for broken in [&b"{ not json"[..], &[0xff, 0xfe, 0x00]] {
            let folder = tempfile::tempdir().unwrap();
            fs::write(folder.path().join(FILE_NAME), broken).unwrap();
            assert_eq!(load(folder.path()), Settings::default());
            save(folder.path(), &Settings::default()).unwrap();
            assert_eq!(fs::read(folder.path().join("settings.broken.json")).unwrap(), broken);
        }
    }

    #[test]
    fn valid_values_stay_and_wrong_ones_are_repaired() {
        let settings = read(&json!({
            "lastTab": "audio-convert",
            "pixelFix": { "recursive": true, "output": "prefix", "prefix": "fx/_", "view": "grid" },
            "audio": { "mode": "peak", "targetRms": -16, "targetPeak": 12, "format": "exe", "suffix": "_x/y" },
            "look": { "theme": "sepia" },
        }));
        assert_eq!(
            (settings.tool, settings.view, settings.look.theme),
            (Tool::AudioConvert, FileView::Grid, Theme::System)
        );
        let pixel = &settings.pixel_fix;
        assert_eq!((pixel.recursive, pixel.output, pixel.prefix.as_str()), (true, Output::Prefix, "fx_"));
        let audio = &settings.audio;
        assert_eq!((audio.mode, audio.target_rms, audio.target_peak), (Mode::Peak, -16.0, 0.0));
        assert_eq!((audio.convert.as_deref(), audio.suffix.as_str()), (None, "_xy"));
    }

    #[test]
    fn settings_of_the_first_version_still_load() {
        let old =
            read(&json!({ "lastTab": "audio-normalize", "audio": { "convertEnabled": true, "convertFormat": "ogg" } }));
        assert_eq!((old.tool, old.audio.convert.as_deref()), (Tool::AudioConvert, Some("ogg")));
        assert_eq!(read(&json!({ "audio": { "convertEnabled": false, "convertFormat": "mp3" } })).audio.convert, None);
    }

    #[test]
    fn everything_saved_comes_back() {
        let folder = tempfile::tempdir().unwrap();
        let dir = folder.path().join("made");
        let mut settings = Settings { tool: Tool::AudioConvert, view: FileView::Grid, ..Settings::default() };
        settings.pixel_fix.output = Output::Folder;
        settings.audio.convert = Some("opus".into());
        settings.audio.target_rms = -18.5;
        settings.look = Look { theme: Theme::Dark, native_frame: true };
        settings.preferences = Preferences { check_for_updates: false, start_with_system: true, close_to_tray: false };
        save(&dir, &settings).unwrap();
        assert_eq!(load(&dir), settings);
        assert!(!dir.join(TEMP_NAME).exists());
    }

    #[test]
    fn a_name_keeps_only_what_windows_allows() {
        assert_eq!(clean_name("_n<>:\"|?*\\/\n"), "_n");
        assert_eq!(clean_name(&"a".repeat(80)).len(), NAME_LENGTH);
    }
}
