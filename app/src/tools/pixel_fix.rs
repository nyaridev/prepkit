//! Pixel Fix's options: where the fixed images go, and whether folders are read all the way down.

// ── Imports ───────────────────────────────
use iro_ui::rune::{El, col};
use iro_ui::style::Look;
use iro_ui::{Segmented, SegmentedOption, SegmentedSize, Switch};
use prepkit_core::pixel_fix::{Output, PixelFixOptions, target};

use super::Tool;
use super::options::{card, example, line, name_field};
use crate::app::App;
use crate::motion;
use crate::theme::px;

// ── Constants ─────────────────────────────
const OUTPUTS: [(&str, Output); 3] =
    [("Replace", Output::Replace), ("Folder", Output::Folder), ("Prefix", Output::Prefix)];

// ── Private helpers ───────────────────────
/// Where an image called `coin.png` ends up; none when it's overwritten.
fn lands(options: &PixelFixOptions) -> Option<String> {
    let input = std::path::Path::new("coin.png");
    let output = target(input, options);
    (output != input).then(|| output.to_string_lossy().replace('\\', "/"))
}

// ── Public API ────────────────────────────
pub fn options(s: &App, look: &Look) -> El {
    let now = &s.settings.pixel_fix;
    let picked = OUTPUTS.iter().find(|(_, output)| *output == now.output).map_or("", |(name, _)| name);
    let outputs = OUTPUTS.map(|(name, _)| SegmentedOption::new(name, name));
    let output = Segmented::new("output", &outputs, picked)
        .size(SegmentedSize::Sm)
        .label("Save to")
        .on_pick(|s: &mut App, picked: &str| {
            if let Some((_, output)) = OUTPUTS.iter().find(|(name, _)| *name == picked) {
                s.settings.pixel_fix.output = *output;
            }
        })
        .build(look);
    let fields = &s.tools.fields;
    let folder = (now.output == Output::Folder)
        .then(|| name_field(look, "folder", "Folder name", &fields.folder, |fields| &mut fields.folder))
        .map(|field| line(look, "Folder name", "Made beside each image", field));
    let prefix = (now.output == Output::Prefix)
        .then(|| name_field(look, "prefix", "Prefix", &fields.prefix, |fields| &mut fields.prefix))
        .map(|field| line(look, "Prefix", "Goes before each image's name", field));
    let recursive = Switch::new(now.recursive)
        .key("recursive")
        .aria_label("Include subfolders")
        .on_toggle(|s: &mut App| s.settings.pixel_fix.recursive = !s.settings.pixel_fix.recursive)
        .build(look);
    let result = match lands(now) {
        Some(output) => example(look, "coin.png", Some(&output)),
        None => example(look, "coin.png is overwritten", None),
    };
    let inside = col()
        .w_full()
        .child(line(
            look,
            "Save to",
            "Over the originals, into a folder beside them, or beside them with a prefix",
            output,
        ))
        .child(motion::fold(look, "folder-fold", folder))
        .child(motion::fold(look, "prefix-fold", prefix))
        .child(line(look, "Subfolders", "Also fix images in folders inside the ones you add", recursive))
        .child(result.pt(px(look, "--iro-space-2")));
    card(look, Tool::PixelFix.icon(), Tool::PixelFix.name(), None, inside)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_example_is_what_the_core_does() {
        let lands = |output, folder: &str| {
            lands(&PixelFixOptions { output, folder: folder.into(), ..PixelFixOptions::default() })
        };
        assert_eq!(lands(Output::Replace, "x"), None);
        assert_eq!(lands(Output::Folder, "clean").as_deref(), Some("clean/coin.png"));
        assert_eq!(
            lands(Output::Folder, " ").as_deref(),
            Some("fixed/coin.png"),
            "a name of nothing takes the default"
        );
        assert_eq!(lands(Output::Prefix, "").as_deref(), Some("fixed_coin.png"));
    }
}
