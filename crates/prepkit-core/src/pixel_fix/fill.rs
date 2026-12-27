//! The pixel work: find the visible pixels that touch transparency, then copy each one's color into the transparent
//! pixels nearest to it.

use image::{ImageBuffer, Pixel, Primitive, Rgba};

use super::edt;

/// Fills the RGB of every fully transparent pixel with its nearest edge pixel's color. Alpha is left as it was,
/// unless `debug` is set (then filled pixels become opaque). Returns whether any pixel was filled.
pub fn fix_pixels<T: Primitive>(image: &mut ImageBuffer<Rgba<T>, Vec<T>>, debug: bool) -> bool
where
    Rgba<T>: Pixel<Subpixel = T>,
{
    let (width, height) = (image.width() as usize, image.height() as usize);
    let clear: Vec<u8> = image.pixels().map(|pixel| u8::from(pixel[3] == T::DEFAULT_MIN_VALUE)).collect();
    if !clear.contains(&1) {
        return false;
    }
    let edges = edges(&clear, width, height);
    if !edges.contains(&1) {
        return false;
    }

    let nearest = edt::nearest_sites(&edges, width, height);
    let raw: &mut [T] = image.as_mut();
    for (index, (source, clear)) in nearest.into_iter().zip(clear).enumerate() {
        if clear != 0 {
            let (from, to) = (source as usize * 4, index * 4);
            raw.copy_within(from..from + 3, to);
            if debug {
                raw[to + 3] = T::DEFAULT_MAX_VALUE;
            }
        }
    }
    true
}

/// Visible pixels with at least one fully transparent neighbor, of eight.
fn edges(clear: &[u8], width: usize, height: usize) -> Vec<u8> {
    // Each pixel or one beside it is clear; the rows above and below then cover the corners too.
    let mut beside = clear.to_vec();
    for (row, wide) in clear.chunks_exact(width).zip(beside.chunks_exact_mut(width)) {
        for (left, wide) in row.iter().zip(&mut wide[1..]) {
            *wide |= left;
        }
        for (right, wide) in row[1..].iter().zip(&mut wide[..]) {
            *wide |= right;
        }
    }
    let mut edges = beside.clone();
    for y in 0..height {
        let edges = &mut edges[y * width..][..width];
        for near in [y.checked_sub(1), (y + 1 < height).then_some(y + 1)].into_iter().flatten() {
            for (edge, near) in edges.iter_mut().zip(&beside[near * width..][..width]) {
                *edge |= near;
            }
        }
        for (edge, clear) in edges.iter_mut().zip(&clear[y * width..][..width]) {
            *edge &= 1 - clear;
        }
    }
    edges
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::RgbaImage;

    #[test]
    fn transparent_pixels_take_the_nearest_edge_color() {
        let mut image = RgbaImage::from_pixel(5, 1, Rgba([0, 0, 0, 0]));
        image.put_pixel(0, 0, Rgba([255, 0, 0, 255]));
        image.put_pixel(4, 0, Rgba([0, 0, 255, 128]));

        assert!(fix_pixels(&mut image, false));
        assert_eq!(image.get_pixel(1, 0), &Rgba([255, 0, 0, 0]));
        assert_eq!(image.get_pixel(3, 0), &Rgba([0, 0, 255, 0]));
        assert_eq!(image.get_pixel(4, 0), &Rgba([0, 0, 255, 128]), "visible pixels are untouched");
    }

    #[test]
    fn only_pixels_at_the_edge_give_their_color() {
        // A green core inside a red ring: green never shows through, though it's visible.
        let mut image = RgbaImage::from_pixel(9, 9, Rgba([0, 0, 0, 0]));
        for (x, y) in (3..6).flat_map(|x| (3..6).map(move |y| (x, y))) {
            image.put_pixel(x, y, Rgba([255, 0, 0, 255]));
        }
        image.put_pixel(4, 4, Rgba([0, 255, 0, 255]));
        assert!(fix_pixels(&mut image, false));
        let filled: Vec<_> = image.pixels().filter(|pixel| pixel[3] == 0).collect();
        assert_eq!(filled.len(), 72);
        assert!(filled.iter().all(|pixel| **pixel == Rgba([255, 0, 0, 0])));
    }

    #[test]
    fn debug_makes_filled_pixels_opaque() {
        let mut image = RgbaImage::from_pixel(2, 1, Rgba([0, 0, 0, 0]));
        image.put_pixel(0, 0, Rgba([9, 9, 9, 255]));
        fix_pixels(&mut image, true);
        assert_eq!(image.get_pixel(1, 0), &Rgba([9, 9, 9, 255]));
    }

    #[test]
    fn fully_transparent_opaque_or_empty_images_are_left_alone() {
        let mut clear = RgbaImage::from_pixel(3, 3, Rgba([1, 2, 3, 0]));
        assert!(!fix_pixels(&mut clear, false));
        let mut solid = RgbaImage::from_pixel(3, 3, Rgba([1, 2, 3, 255]));
        assert!(!fix_pixels(&mut solid, false));
        assert!(!fix_pixels(&mut RgbaImage::new(0, 0), false));
    }
}
