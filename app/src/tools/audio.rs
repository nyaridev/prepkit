//! Audio Convert's options: how loud, in which format, and what's added to each name.

// ── Imports ───────────────────────────────
use iro_ui::rune::{El, Tx, col};
use iro_ui::style::Look;
use iro_ui::{NumberField, Segmented, SegmentedOption, SegmentedSize, SelectOption, SingleSelect, Switch};
use prepkit_core::audio::{self, AudioOptions, Mode};

use super::options::{card, example, field_width, line, name_field};
use super::{Tool, ffmpeg};
use crate::app::App;
use crate::settings::TARGETS;
use crate::theme::px;

// ── Constants ─────────────────────────────
const MODES: [(&str, Mode); 2] = [("RMS", Mode::Rms), ("Peak", Mode::Peak)];
/// The step of the target's − and +, in dB.
const STEP: f64 = 0.5;
const KEEP: &str = "keep";

// ── Private helpers ───────────────────────
fn target(options: &mut AudioOptions) -> &mut f64 {
    match options.mode {
        Mode::Peak => &mut options.target_peak,
        Mode::Rms => &mut options.target_rms,
    }
}

/// Where a sound called `jump.wav` ends up.
fn lands(options: &AudioOptions) -> String {
    audio::output_path(std::path::Path::new("jump.wav"), options).to_string_lossy().replace('\\', "/")
}

// ── Public API ────────────────────────────
pub fn options(s: &App, look: &Look, layer: &mut Vec<El>) -> El {
    let now = &s.settings.audio;
    let normalize = Switch::new(now.normalize)
        .key("normalize")
        .aria_label("Normalize volume")
        .on_toggle(|s: &mut App| s.settings.audio.normalize = !s.settings.audio.normalize)
        .build(look);

    let modes = MODES.map(|(name, _)| SegmentedOption::new(name, name));
    let mode = Segmented::new("mode", &modes, if now.mode == Mode::Rms { "RMS" } else { "Peak" })
        .size(SegmentedSize::Sm)
        .label("Mode")
        .disabled(!now.normalize)
        .on_pick(|s: &mut App, picked: &str| {
            if let Some((_, mode)) = MODES.iter().find(|(name, _)| *name == picked) {
                s.settings.audio.mode = *mode;
            }
        })
        .build(look);
    let explained = match now.mode {
        Mode::Peak => "The loudest sample reaches the target",
        Mode::Rms => "The average loudness reaches the target; peaks stay under -1 dBFS",
    };

    let level = NumberField::new("target", &s.tools.fields.target)
        .label("Target in dBFS")
        .value(Some(*target(&mut now.clone())))
        .range(TARGETS.0, TARGETS.1)
        .step(STEP)
        .unit("dBFS")
        .disabled(!now.normalize)
        .on_change(
            |s: &mut App| &mut s.tools.fields.target,
            |s: &mut App, typed| {
                // An emptied field keeps the last target.
                if let Some(typed) = typed {
                    *target(&mut s.settings.audio) = (typed * 10.0).round() / 10.0;
                }
            },
        )
        .build(look)
        .w(field_width(look));

    let mut formats = vec![SelectOption::new(KEEP, "Keep original")];
    formats.extend(audio::FORMATS.iter().map(|format| SelectOption::new(*format, format!(".{format}"))));
    let format = SingleSelect::new("format", &formats, &s.tools.fields.format)
        .value(Some(now.convert.as_deref().unwrap_or(KEEP)))
        .label("Format")
        .width(field_width(look))
        .on_choose(
            |s: &mut App| &mut s.tools.fields.format,
            |s: &mut App, picked: &str, _: &mut Tx| {
                s.settings.audio.convert = (picked != KEEP).then(|| picked.to_string())
            },
        )
        .build(look, layer);

    let suffix = name_field(look, "suffix", "Suffix", &s.tools.fields.suffix, |fields| &mut fields.suffix);
    let inside = col()
        .w_full()
        .child(line(look, "Normalize", "Brings every file to the same loudness", normalize))
        .child(line(look, "Mode", explained, mode))
        .child(line(look, "Target", "", level))
        .child(line(look, "Format", "", format))
        .child(line(look, "Suffix", "Goes after each file's name", suffix))
        .child(example(look, "jump.wav", Some(&lands(now))).pt(px(look, "--iro-space-2")))
        .child(example(look, "Originals stay, and existing files are skipped", None));
    card(look, Tool::AudioConvert.icon(), Tool::AudioConvert.name(), ffmpeg::badge(s, look), inside)
}
