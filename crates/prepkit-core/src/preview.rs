//! Small previews of images, for a window that lists them.

use std::path::Path;

use anyhow::{Context, Result};
use image::{ImageDecoder, ImageReader, Limits};

/// The most memory one image may take while it's read for its preview.
const LARGEST: u64 = 512 * 1024 * 1024;

/// A picture as straight RGBA bytes, row by row from the top.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thumbnail {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// The image at `path`, no larger than `size` on either side. Smaller images keep their own size.
pub fn thumbnail(path: &Path, size: u32) -> Result<Thumbnail> {
    let mut reader = ImageReader::open(path)?.with_guessed_format()?;
    let mut limits = Limits::default();
    limits.max_alloc = Some(LARGEST);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().context("Couldn't read the image")?;
    // A photo from a phone lies on its side and says so.
    let turned = decoder.orientation()?;
    let image = image::DynamicImage::from_decoder(decoder).context("Couldn't read the image")?;
    let large = image.width() > size || image.height() > size;
    let mut image = if large { image.thumbnail(size, size) } else { image };
    image.apply_orientation(turned);
    let image = image.into_rgba8();
    Ok(Thumbnail { width: image.width(), height: image.height(), rgba: image.into_raw() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    #[test]
    fn a_large_image_shrinks_to_fit_and_a_small_one_stays() {
        let dir = tempfile::tempdir().unwrap();
        let (large, small) = (dir.path().join("large.png"), dir.path().join("small.png"));
        RgbaImage::from_pixel(400, 100, Rgba([10, 20, 30, 255])).save(&large).unwrap();
        RgbaImage::from_pixel(8, 6, Rgba([10, 20, 30, 0])).save(&small).unwrap();

        let shown = thumbnail(&large, 64).unwrap();
        assert_eq!((shown.width, shown.height), (64, 16));
        assert_eq!(shown.rgba[..4], [10, 20, 30, 255]);
        let shown = thumbnail(&small, 64).unwrap();
        assert_eq!((shown.width, shown.height, shown.rgba.len()), (8, 6, 8 * 6 * 4));
    }

    #[test]
    fn a_file_that_isnt_an_image_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notes.png");
        std::fs::write(&path, "not an image").unwrap();
        assert!(thumbnail(&path, 64).is_err());
    }
}
