//! An image file, read and written again without losing what the fix has nothing to do with: its depth, its color profile
//! and its camera data.

use std::fs::{self, File};
use std::io::{BufWriter, Cursor, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use image::codecs::gif::GifDecoder;
use image::codecs::png::{PngDecoder, PngEncoder};
use image::codecs::tiff::TiffEncoder;
use image::codecs::webp::{WebPDecoder, WebPEncoder};
use image::{
    AnimationDecoder, ColorType, DynamicImage, ImageDecoder, ImageEncoder, ImageFormat, ImageReader, ImageResult,
};

use super::fill::fix_pixels;

pub struct Picture {
    image: DynamicImage,
    format: ImageFormat,
    color_profile: Option<Vec<u8>>,
    camera_data: Option<Vec<u8>>,
    bytes: Vec<u8>,
}

impl Picture {
    pub fn read(path: &Path) -> Result<Self> {
        let bytes = fs::read(path)?;
        let mut reader = ImageReader::new(Cursor::new(&bytes));
        // The content decides; the name only counts when the content isn't known.
        if let Ok(format) = ImageFormat::from_path(path) {
            reader.set_format(format);
        }
        let reader = reader.with_guessed_format()?;
        let format = reader.format().context("Unknown image format")?;
        let mut decoder = reader.into_decoder().context("Couldn't read the image")?;
        let color_profile = decoder.icc_profile().ok().flatten();
        let camera_data = decoder.exif_metadata().ok().flatten();
        let image = DynamicImage::from_decoder(decoder).context("Couldn't read the image")?;
        Ok(Self { image, format, color_profile, camera_data, bytes })
    }

    /// Fills the transparent pixels in the image's own depth. Returns whether there were any to fill.
    pub fn fix(&mut self, debug: bool) -> bool {
        let image = std::mem::take(&mut self.image);
        let filled;
        self.image = match image.color() {
            ColorType::L16 | ColorType::La16 | ColorType::Rgb16 | ColorType::Rgba16 => {
                let mut deep = image.into_rgba16();
                filled = fix_pixels(&mut deep, debug);
                deep.into()
            }
            ColorType::Rgb32F | ColorType::Rgba32F => {
                let mut float = image.into_rgba32f();
                filled = fix_pixels(&mut float, debug);
                float.into()
            }
            _ => {
                let mut plain = image.into_rgba8();
                filled = fix_pixels(&mut plain, debug);
                plain.into()
            }
        };
        filled
    }

    /// Whether there's more than the one frame that was read.
    pub fn is_animated(&self) -> bool {
        let bytes = Cursor::new(&self.bytes);
        match self.format {
            ImageFormat::Png => PngDecoder::new(bytes).and_then(|png| png.is_apng()).unwrap_or(false),
            ImageFormat::Gif => GifDecoder::new(bytes).is_ok_and(|gif| gif.into_frames().take(2).count() > 1),
            ImageFormat::WebP => WebPDecoder::new(bytes).is_ok_and(|webp| webp.has_animation()),
            _ => false,
        }
    }

    /// Writes to a temporary file first and then moves it into place, so a failed write never leaves a broken image.
    pub fn write(self, path: &Path) -> Result<()> {
        let mut temp = path.as_os_str().to_owned();
        temp.push(".prepkit-tmp");
        let temp = PathBuf::from(temp);
        if let Err(error) = self.encode(&temp) {
            let _ = fs::remove_file(&temp);
            return Err(error).context("Couldn't write the image");
        }
        fs::rename(&temp, path).context("Couldn't move the image into place")
    }

    fn encode(self, path: &Path) -> Result<()> {
        let mut file = BufWriter::new(File::create(path)?);
        let to = &mut file;
        let Self { image, format, color_profile, camera_data, .. } = self;
        let extras = (color_profile, camera_data);
        match format {
            ImageFormat::Png => encode_with(PngEncoder::new(to), &image, extras)?,
            ImageFormat::WebP => encode_with(WebPEncoder::new_lossless(to), &image, extras)?,
            ImageFormat::Tiff => encode_with(TiffEncoder::new(to), &image, extras)?,
            _ => image.write_to(to, format)?,
        }
        // Dropping it would lose the error of a full disk.
        file.flush()?;
        Ok(())
    }
}

/// Encodes with what the format can hold: one that has no place for a profile or camera data goes without.
fn encode_with(
    mut encoder: impl ImageEncoder,
    image: &DynamicImage,
    (color_profile, camera_data): (Option<Vec<u8>>, Option<Vec<u8>>),
) -> ImageResult<()> {
    if let Some(profile) = color_profile {
        let _ = encoder.set_icc_profile(profile);
    }
    if let Some(data) = camera_data {
        let _ = encoder.set_exif_metadata(data);
    }
    image.write_with_encoder(encoder)
}
