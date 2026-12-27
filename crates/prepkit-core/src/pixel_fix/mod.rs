//! Pixel Fix: fills every fully transparent pixel with the color of the nearest visible edge pixel, keeping it
//! transparent. Filtering and scaling then blend toward the sprite's own colors instead of black or white fringes.
//!
//! Results replace the originals, go into a sub-folder, or sit next to them with a prefix (see [`Output`]).
//! An animated image is never replaced, as only its first frame is fixed.

mod edt;
mod fill;
mod output;
mod picture;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::batch::{self, FileResult, Status, Summary};
use picture::Picture;

pub use fill::fix_pixels;
pub use output::{clean_name, target, Output};

pub const IMAGE_EXTENSIONS: &[&str] = &["apng", "bmp", "gif", "jpg", "jpeg", "png", "tif", "tiff", "webp"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PixelFixOptions {
    /// Look inside sub-folders too.
    pub recursive: bool,
    /// Where results go.
    pub output: Output,
    /// Sub-folder name for [`Output::Folder`].
    pub folder: String,
    /// File name prefix for [`Output::Prefix`].
    pub prefix: String,
    /// Make the filled pixels opaque, to see what was filled.
    pub debug: bool,
}

impl Default for PixelFixOptions {
    fn default() -> Self {
        Self {
            recursive: false,
            output: Output::Replace,
            folder: "fixed".into(),
            prefix: "fixed_".into(),
            debug: false,
        }
    }
}

/// The images that `paths` (files and folders) point to, leaving out earlier results (the output folder, or files
/// that already carry the prefix).
pub fn discover(paths: &[PathBuf], options: &PixelFixOptions) -> Vec<PathBuf> {
    batch::collect_files(paths, options.recursive, IMAGE_EXTENSIONS)
        .into_iter()
        .filter(|path| !output::is_result(path, options))
        .collect()
}

/// Fixes every image under `paths`, reporting each file as it finishes.
pub fn run<P>(paths: &[PathBuf], options: &PixelFixOptions, cancel: &AtomicBool, on_result: P) -> Summary
where
    P: Fn(&FileResult, usize, usize) + Sync,
{
    let files = discover(paths, options);
    batch::run_parallel(files, cancel, |path| Some(fix_file(path, options)), on_result)
}

enum Fix {
    Done,
    /// The image is animated, and only its first frame was fixed.
    FirstFrame,
    /// No pixel needed filling.
    Nothing,
}

/// Fixes one image and writes it where `options.output` says.
pub fn fix_file(path: &Path, options: &PixelFixOptions) -> FileResult {
    let target = output::target(path, options);
    let replacing = target == path;
    let result = match fix_image(path, &target, options.debug) {
        Ok(Fix::Done) => FileResult::new(path, Status::Written, "Fixed"),
        Ok(Fix::FirstFrame) if replacing => {
            FileResult::new(path, Status::Skipped, "Animated, so it's left as it is: only its first frame can be fixed")
        }
        Ok(Fix::FirstFrame) => FileResult::new(path, Status::Written, "Fixed its first frame"),
        Ok(Fix::Nothing) if replacing => FileResult::new(path, Status::Skipped, "No transparent pixels to fix"),
        Ok(Fix::Nothing) => FileResult::new(path, Status::Written, "Copied (nothing to fix)"),
        Err(error) => FileResult::new(path, Status::Failed, format!("{error:#}")),
    };
    if replacing {
        result
    } else {
        result.with_output(target)
    }
}

/// When nothing needs filling, a separate target gets a plain copy, so the output folder (or prefixed set) is always
/// complete.
fn fix_image(path: &Path, target: &Path, debug: bool) -> Result<Fix> {
    let mut picture = Picture::read(path)?;
    let filled = picture.fix(debug);
    let replacing = target == path;
    if !replacing {
        fs::create_dir_all(target.parent().context("The output has no folder")?)?;
    }
    if !filled {
        if !replacing {
            fs::copy(path, target).context("Couldn't copy the image")?;
        }
        return Ok(Fix::Nothing);
    }
    let animated = picture.is_animated();
    if !(animated && replacing) {
        picture.write(target)?;
    }
    Ok(if animated { Fix::FirstFrame } else { Fix::Done })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, ImageEncoder, Rgba, RgbaImage};

    fn sprite(path: &Path) {
        let mut image = RgbaImage::from_pixel(8, 8, Rgba([0, 0, 0, 0]));
        image.put_pixel(4, 4, Rgba([200, 50, 25, 255]));
        image.save(path).unwrap();
    }

    #[test]
    fn replace_rewrites_the_original_and_keeps_alpha() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sprite.png");
        sprite(&path);

        let result = fix_file(&path, &PixelFixOptions::default());
        assert_eq!(result.status, Status::Written, "{}", result.message);
        assert!(result.output.is_none());

        let fixed = image::open(&path).unwrap().to_rgba8();
        assert_eq!(fixed.get_pixel(0, 0), &Rgba([200, 50, 25, 0]));
        assert_eq!(fixed.get_pixel(4, 4), &Rgba([200, 50, 25, 255]));
    }

    #[test]
    fn folder_and_prefix_leave_the_original_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sprite.png");
        sprite(&path);
        let original = fs::read(&path).unwrap();

        let folder = PixelFixOptions { output: Output::Folder, ..PixelFixOptions::default() };
        let result = fix_file(&path, &folder);
        assert_eq!(result.output.as_deref(), Some(dir.path().join("fixed").join("sprite.png").as_path()));
        assert!(dir.path().join("fixed").join("sprite.png").is_file());

        let prefix = PixelFixOptions { output: Output::Prefix, ..PixelFixOptions::default() };
        fix_file(&path, &prefix);
        assert!(dir.path().join("fixed_sprite.png").is_file());
        assert_eq!(fs::read(&path).unwrap(), original, "the source is untouched");
    }

    #[test]
    fn earlier_results_are_not_picked_up_again() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("fixed")).unwrap();
        for name in ["a.png", "fixed_a.png", "fixed/a.png"] {
            fs::write(dir.path().join(name), b"").unwrap();
        }
        let roots = [dir.path().to_path_buf()];
        let folder = PixelFixOptions { output: Output::Folder, recursive: true, ..PixelFixOptions::default() };
        assert_eq!(discover(&roots, &folder).len(), 2, "fixed/ is skipped");
        let prefix = PixelFixOptions { output: Output::Prefix, ..PixelFixOptions::default() };
        assert_eq!(discover(&roots, &prefix).len(), 1, "fixed_a.png is skipped");
    }

    #[test]
    fn opaque_images_are_skipped_in_place_but_copied_elsewhere() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("opaque.png");
        RgbaImage::from_pixel(4, 4, Rgba([10, 20, 30, 255])).save(&path).unwrap();
        assert_eq!(fix_file(&path, &PixelFixOptions::default()).status, Status::Skipped);

        let prefix = PixelFixOptions { output: Output::Prefix, ..PixelFixOptions::default() };
        assert_eq!(fix_file(&path, &prefix).status, Status::Written);
        assert!(dir.path().join("fixed_opaque.png").is_file());
    }

    #[test]
    fn sixteen_bits_and_the_color_profile_stay() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("deep.png");
        let mut deep: ImageBuffer<Rgba<u16>, Vec<u16>> = ImageBuffer::from_pixel(4, 4, Rgba([0, 0, 0, 0]));
        deep.put_pixel(1, 1, Rgba([0x1234, 0x5678, 0x9abc, 0xffff]));
        let mut encoder = image::codecs::png::PngEncoder::new(fs::File::create(&path).unwrap());
        encoder.set_icc_profile(b"a profile".to_vec()).unwrap();
        image::DynamicImage::ImageRgba16(deep).write_with_encoder(encoder).unwrap();

        assert_eq!(fix_file(&path, &PixelFixOptions::default()).status, Status::Written);
        let mut decoder = image::ImageReader::open(&path).unwrap().into_decoder().unwrap();
        assert_eq!(image::ImageDecoder::icc_profile(&mut decoder).unwrap().as_deref(), Some(b"a profile".as_slice()));
        let image::DynamicImage::ImageRgba16(fixed) = image::DynamicImage::from_decoder(decoder).unwrap() else {
            panic!("it lost its depth")
        };
        assert_eq!(fixed.get_pixel(3, 3), &Rgba([0x1234, 0x5678, 0x9abc, 0]));
    }

    #[test]
    fn an_animation_is_never_replaced_by_its_first_frame() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("moving.gif");
        let mut frame = RgbaImage::from_pixel(4, 4, Rgba([0, 0, 0, 0]));
        frame.put_pixel(1, 1, Rgba([200, 50, 25, 255]));
        let frames = [image::Frame::new(frame.clone()), image::Frame::new(frame)];
        image::codecs::gif::GifEncoder::new(fs::File::create(&path).unwrap()).encode_frames(frames).unwrap();
        let original = fs::read(&path).unwrap();

        assert_eq!(fix_file(&path, &PixelFixOptions::default()).status, Status::Skipped);
        assert_eq!(fs::read(&path).unwrap(), original);
        let prefix = PixelFixOptions { output: Output::Prefix, ..PixelFixOptions::default() };
        let result = fix_file(&path, &prefix);
        assert_eq!((result.status, result.message.as_str()), (Status::Written, "Fixed its first frame"));
    }
}
