//! Thumbs: the images' small pictures, read in the background once a row with one is built, and kept while there's room.
//! The newest asked for comes first, so what's on screen doesn't wait for what was scrolled past.

// ── Imports ───────────────────────────────
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use iro_ui::rune::{Pixels, task};
use prepkit_core::preview;

use crate::app::{self, Jobs};

// ── Constants ─────────────────────────────
/// How many bytes of pictures are kept.
const ROOM: usize = 32 * 1024 * 1024;
/// How many may wait to be read; past that the oldest are dropped until a row asks again.
const WAITING: usize = 1024;
/// How many are read at a time: enough to fill a page quickly, few enough to leave a run its cores.
const READERS: usize = 4;

// ── Types ─────────────────────────────────
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Size {
    /// Beside a name.
    Small,
    /// On a tile.
    Large,
}

impl Size {
    /// In pixels, for a screen at 200%.
    fn pixels(self) -> u32 {
        match self {
            Size::Small => 64,
            Size::Large => 208,
        }
    }

    fn bytes(self) -> usize {
        (self.pixels() * self.pixels() * 4) as usize
    }
}

/// A picture, empty until it's read.
#[derive(Clone)]
struct Kept {
    picture: Pixels,
    failed: bool,
    used: u64,
}

#[derive(Default)]
struct Queue {
    waiting: Vec<(PathBuf, Size, Pixels)>,
    readers: usize,
}

#[derive(Default)]
pub struct Thumbs {
    kept: RefCell<Shelf>,
    queue: Arc<Mutex<Queue>>,
}

#[derive(Default)]
struct Shelf {
    pictures: HashMap<(PathBuf, Size), Kept>,
    bytes: usize,
    clock: u64,
}

// ── Private helpers ───────────────────────
/// Reads what waits, the newest first, until nothing does.
fn read(queue: &Mutex<Queue>, failed: &dyn Fn(PathBuf, Size)) {
    loop {
        let next = {
            let mut queue = queue.lock().unwrap_or_else(PoisonError::into_inner);
            let next = queue.waiting.pop();
            if next.is_none() {
                queue.readers -= 1;
            }
            next
        };
        let Some((path, size, picture)) = next else { return };
        let thumb = || preview::thumbnail(&path, size.pixels()).map_err(|error| error.to_string());
        match app::to_its_end(thumb) {
            // The window draws it by itself: whoever shows this picture is told.
            Ok(thumb) => picture.set(thumb.width, thumb.height, thumb.rgba),
            Err(_) => failed(path, size),
        }
    }
}

impl Shelf {
    /// Makes room by letting go of those not shown for the longest.
    fn trim(&mut self) {
        if self.bytes <= ROOM {
            return;
        }
        let mut old: Vec<_> = self.pictures.iter().map(|(key, kept)| (kept.used, key.clone())).collect();
        old.sort_unstable_by_key(|(used, _)| *used);
        for (_, key) in old {
            if self.bytes <= ROOM * 3 / 4 {
                break;
            }
            self.pictures.remove(&key);
            self.bytes -= key.1.bytes();
        }
    }
}

// ── Public API ────────────────────────────
impl Thumbs {
    /// The picture of the image at `path`, empty until it's read; none when it can't be.
    pub fn of(&self, jobs: &Jobs, path: &Path, size: Size) -> Option<Pixels> {
        let mut shelf = self.kept.borrow_mut();
        shelf.clock += 1;
        let clock = shelf.clock;
        if let Some(kept) = shelf.pictures.get_mut(&(path.to_path_buf(), size)) {
            kept.used = clock;
            return (!kept.failed).then(|| kept.picture.clone());
        }
        let picture = Pixels::new();
        let kept = Kept { picture: picture.clone(), failed: false, used: clock };
        shelf.pictures.insert((path.to_path_buf(), size), kept);
        shelf.bytes += size.bytes();
        shelf.trim();
        for (path, size, _) in self.ask(jobs, (path.to_path_buf(), size, picture.clone())) {
            if shelf.pictures.remove(&(path, size)).is_some() {
                shelf.bytes -= size.bytes();
            }
        }
        Some(picture)
    }

    /// Puts one in line and has it read; gives those that waited too long and won't be.
    fn ask(&self, jobs: &Jobs, one: (PathBuf, Size, Pixels)) -> Vec<(PathBuf, Size, Pixels)> {
        let Some(window) = jobs.window() else { return Vec::new() };
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        queue.waiting.push(one);
        let extra = queue.waiting.len().saturating_sub(WAITING);
        let dropped = queue.waiting.drain(..extra).collect();
        if queue.readers < READERS {
            queue.readers += 1;
            let line = self.queue.clone();
            let started = task::spawn("thumbnails", move || {
                read(&line, &|path, size| window.update(move |s, _| s.tools.thumbs.fail(path, size)));
            });
            if started.is_err() {
                queue.readers -= 1;
            }
        }
        dropped
    }

    /// Notes that an image can't be read, so its row shows an icon.
    pub fn fail(&self, path: PathBuf, size: Size) {
        if let Some(kept) = self.kept.borrow_mut().pictures.get_mut(&(path, size)) {
            kept.failed = true;
        }
    }

    /// Lets go of every picture, for a list that was emptied: the same files may look different next time.
    pub fn clear(&self) {
        *self.kept.borrow_mut() = Shelf::default();
        self.queue.lock().unwrap_or_else(PoisonError::into_inner).waiting.clear();
    }

    /// Puts a made-up picture in place, for a window without a disk.
    #[cfg(any(test, debug_assertions))]
    pub fn pretend(&self, path: &Path, picture: &Pixels) {
        for size in [Size::Small, Size::Large] {
            let kept = Kept { picture: picture.clone(), failed: false, used: 0 };
            self.kept.borrow_mut().pictures.insert((path.to_path_buf(), size), kept);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_oldest_pictures_make_room_for_new_ones() {
        let thumbs = Thumbs::default();
        let many = ROOM / Size::Large.bytes() + 10;
        for i in 0..many {
            thumbs.of(&Jobs::default(), &PathBuf::from(format!("{i}.png")), Size::Large);
        }
        let shelf = thumbs.kept.borrow();
        assert!(shelf.bytes <= ROOM);
        assert_eq!(shelf.bytes, shelf.pictures.len() * Size::Large.bytes());
        assert!(shelf.pictures.contains_key(&(PathBuf::from(format!("{}.png", many - 1)), Size::Large)));
        assert!(!shelf.pictures.contains_key(&(PathBuf::from("0.png"), Size::Large)));
    }

    #[test]
    fn an_image_that_cant_be_read_has_no_picture() {
        let thumbs = Thumbs::default();
        let path = Path::new("broken.png");
        assert!(thumbs.of(&Jobs::default(), path, Size::Small).is_some());
        thumbs.fail(path.into(), Size::Small);
        assert!(thumbs.of(&Jobs::default(), path, Size::Small).is_none());
    }
}
