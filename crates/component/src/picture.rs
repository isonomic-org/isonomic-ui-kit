// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Loads pictures away from the window's thread for the parts that show large
//! ones, and lets go of them when they leave the screen.

use std::{
    collections::{HashMap, HashSet},
    future::Future,
    pin::Pin,
    sync::Arc,
};

use gpui::{
    App, AppContext as _, Asset as _, Context, Entity, ImageAssetLoader, ImageCacheError,
    ImageSource, RenderImage, Resource, Size, Task, Window, size,
};
use image::{Frame, RgbaImage};

/// The longest side, in pixels, that goes to the graphics card in one piece.
/// Cards refuse larger textures, so a larger picture is drawn from a copy.
const MAX_SIDE: u32 = 8_192;

/// Copies stop once the longest side is this small.
const MIN_SIDE: u32 = 512;

/// A decoded picture, with smaller copies for showing it reduced.
///
/// The graphics card reads only the few pixels nearest to each point, so a
/// large photo drawn small from its full size sparkles. Halved copies keep it
/// smooth.
#[derive(Clone)]
pub(crate) struct Picture {
    /// The picture's own size in pixels.
    pub(crate) pixels: Size<f32>,
    /// The picture, then copies of it, each half the size of the one before.
    levels: Arc<[Arc<RenderImage>]>,
}

impl Picture {
    /// A picture as it is, without copies; none if a card would refuse it.
    fn single(image: Arc<RenderImage>) -> Option<Self> {
        let pixels = pixels_of(&image);
        (pixels.width.max(pixels.height) <= MAX_SIDE as f32).then(|| Self {
            pixels,
            levels: Arc::new([image]),
        })
    }

    /// A picture and its halved copies. Slow for a large one: call it away
    /// from the window's thread. None for an animation a card would refuse.
    fn with_copies(image: Arc<RenderImage>) -> Option<Self> {
        // An animation keeps to its own frames.
        if image.frame_count() != 1 {
            return Self::single(image);
        }
        let pixels = pixels_of(&image);
        let (mut width, mut height) = (pixels.width as u32, pixels.height as u32);
        let mut levels = Vec::new();
        if width.max(height) <= MAX_SIDE {
            levels.push(image.clone());
        }
        let mut bytes = std::borrow::Cow::Borrowed(image.as_bytes(0).unwrap_or_default());
        while width.max(height) > MIN_SIDE.max(1) * 2 {
            let (next, next_width, next_height) = halve(&bytes, width, height);
            (width, height) = (next_width, next_height);
            if width.max(height) <= MAX_SIDE
                && let Some(buffer) = RgbaImage::from_raw(width, height, next.clone())
            {
                levels.push(Arc::new(RenderImage::new([Frame::new(buffer)])));
            }
            bytes = std::borrow::Cow::Owned(next);
        }
        (!levels.is_empty()).then(|| Self {
            pixels,
            levels: levels.into(),
        })
    }

    /// The smallest copy that still has a pixel for each of the `width`
    /// device pixels it is drawn over.
    pub(crate) fn for_width(&self, width: f32) -> Arc<RenderImage> {
        self.levels
            .iter()
            .rev()
            .find(|level| pixels_of(level).width >= width)
            .unwrap_or(&self.levels[0])
            .clone()
    }

    #[cfg(test)]
    fn level_count(&self) -> usize {
        self.levels.len()
    }
}

fn pixels_of(image: &RenderImage) -> Size<f32> {
    if image.frame_count() == 0 {
        return size(0., 0.);
    }
    image.size(0).map(|side| i32::from(side) as f32)
}

/// Halves four-byte pixels by averaging each two-by-two block, so that a
/// clear pixel's colour does not bleed into its neighbours. An odd last row or
/// column averages what is there.
fn halve(bytes: &[u8], width: u32, height: u32) -> (Vec<u8>, u32, u32) {
    let (next_width, next_height) = (width.div_ceil(2), height.div_ceil(2));
    let mut out = Vec::with_capacity(next_width as usize * next_height as usize * 4);
    for y in 0..next_height {
        let rows = [y * 2, (y * 2 + 1).min(height - 1)];
        for x in 0..next_width {
            let columns = [x * 2, (x * 2 + 1).min(width - 1)];
            let mut colour = [0u32; 3];
            let mut alpha = 0u32;
            for row in rows {
                for column in columns {
                    let at = (row as usize * width as usize + column as usize) * 4;
                    let Some(pixel) = bytes.get(at..at + 4) else {
                        continue;
                    };
                    let weight = pixel[3] as u32;
                    for (sum, channel) in colour.iter_mut().zip(pixel) {
                        *sum += *channel as u32 * weight;
                    }
                    alpha += weight;
                }
            }
            let divisor = alpha.max(1);
            out.extend(colour.map(|sum| ((sum + divisor / 2) / divisor) as u8));
            out.push(((alpha + 2) / 4) as u8);
        }
    }
    (out, next_width, next_height)
}

/// Where a picture is on its way to the screen.
#[derive(Clone)]
pub(crate) enum PictureLoad {
    /// Being read or decoded.
    Loading,
    /// Ready to draw.
    Ready(Picture),
    /// It could not be read, or is not a picture.
    Failed,
}

#[derive(Clone, PartialEq, Eq, Hash)]
enum Key {
    Resource(Resource),
    Image(u64),
    Render(usize),
}

impl Key {
    /// What a source is stored under; none for one that loads itself.
    fn of(source: &ImageSource) -> Option<Self> {
        match source {
            ImageSource::Resource(resource) => Some(Self::Resource(resource.clone())),
            ImageSource::Image(image) => Some(Self::Image(image.id())),
            ImageSource::Render(image) => Some(Self::Render(image.id.0)),
            ImageSource::Custom(_) => None,
        }
    }
}

struct Entry {
    load: PictureLoad,
    /// Dropping the entry stops a load that is still running.
    _task: Task<()>,
}

/// The pictures one part has on screen. They are freed with the cache, or
/// earlier with [`PictureCache::keep_only`].
pub(crate) struct PictureCache {
    entries: HashMap<Key, Entry>,
    /// Entries for pictures that a source of its own handed over since the
    /// last [`PictureCache::keep_only`], which cannot tell from the source.
    handed_over: HashSet<Key>,
}

type Decoding = Pin<Box<dyn Future<Output = Result<Arc<RenderImage>, ImageCacheError>> + Send>>;

impl PictureCache {
    pub(crate) fn new(cx: &mut App) -> Entity<Self> {
        let cache = cx.new(|_| Self {
            entries: HashMap::new(),
            handed_over: HashSet::new(),
        });
        cx.observe_release(&cache, |cache, cx| {
            for (_, entry) in cache.entries.drain() {
                free(entry, None, cx);
            }
        })
        .detach();
        cache
    }

    /// The picture from `source`, starting to load it the first time. The
    /// cache notifies when it is ready.
    pub(crate) fn load(
        &mut self,
        source: &ImageSource,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> PictureLoad {
        if let Some(entry) = Key::of(source).and_then(|key| self.entries.get(&key)) {
            return entry.load.clone();
        }
        let decoding: Decoding = match source {
            ImageSource::Render(image) => {
                if let Some(picture) = Picture::single(image.clone()) {
                    return PictureLoad::Ready(picture);
                }
                let image = image.clone();
                Box::pin(async move { Ok(image) })
            }
            ImageSource::Custom(load) => {
                return match load(window, cx) {
                    Some(Ok(image)) => {
                        let source = ImageSource::Render(image);
                        self.handed_over.extend(Key::of(&source));
                        self.load(&source, window, cx)
                    }
                    Some(Err(_)) => PictureLoad::Failed,
                    None => PictureLoad::Loading,
                };
            }
            ImageSource::Resource(resource) => {
                Box::pin(ImageAssetLoader::load(resource.clone(), cx))
            }
            ImageSource::Image(image) => {
                let (image, svg) = (image.clone(), cx.svg_renderer());
                Box::pin(async move { image.to_image_data(svg).map_err(Into::into) })
            }
        };
        let Some(key) = Key::of(source) else {
            return PictureLoad::Failed;
        };
        let decoding = cx.background_spawn(async move { decoding.await.map(Picture::with_copies) });
        let task = cx.spawn({
            let key = key.clone();
            async move |this, cx| {
                let load = match decoding.await {
                    Ok(Some(picture)) => PictureLoad::Ready(picture),
                    Ok(None) => {
                        log::warn!("a picture is too large to draw");
                        PictureLoad::Failed
                    }
                    Err(error) => {
                        log::warn!("a picture could not be loaded: {error}");
                        PictureLoad::Failed
                    }
                };
                this.update(cx, |this, cx| {
                    if let Some(entry) = this.entries.get_mut(&key) {
                        entry.load = load;
                        cx.notify();
                    }
                })
                .ok();
            }
        });
        self.entries.insert(
            key,
            Entry {
                load: PictureLoad::Loading,
                _task: task,
            },
        );
        PictureLoad::Loading
    }

    /// Frees every picture that is not one of `sources`. Call it before
    /// loading them, once a draw.
    pub(crate) fn keep_only<'a>(
        &mut self,
        sources: impl IntoIterator<Item = &'a ImageSource>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let mut keep = std::mem::take(&mut self.handed_over);
        keep.extend(sources.into_iter().filter_map(Key::of));
        let gone: Vec<Key> = self
            .entries
            .keys()
            .filter(|key| !keep.contains(key))
            .cloned()
            .collect();
        for key in gone {
            if let Some(entry) = self.entries.remove(&key) {
                free(entry, Some(window), cx);
            }
        }
    }

    /// Forgets a picture that failed, so that drawing again tries again.
    pub(crate) fn retry(&mut self, source: &ImageSource, cx: &mut Context<Self>) {
        if let Some(key) = Key::of(source)
            && let Some(entry) = self.entries.get(&key)
            && matches!(entry.load, PictureLoad::Failed)
        {
            self.entries.remove(&key);
        }
        cx.notify();
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }
}

fn free(entry: Entry, mut window: Option<&mut Window>, cx: &mut App) {
    if let PictureLoad::Ready(picture) = entry.load {
        for level in picture.levels.iter() {
            cx.drop_image(level.clone(), window.as_deref_mut());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(width: u32, height: u32) -> Arc<RenderImage> {
        Arc::new(RenderImage::new([Frame::new(RgbaImage::new(
            width, height,
        ))]))
    }

    #[test]
    fn halving_averages_blocks_and_keeps_odd_edges() {
        let pixel = |value: u8| [value, value, value, 255];
        let bytes: Vec<u8> = [10, 20, 30, 30, 40, 50]
            .into_iter()
            .flat_map(pixel)
            .collect();
        let (half, width, height) = halve(&bytes, 3, 2);
        assert_eq!((width, height), (2, 1));
        assert_eq!(half, [pixel(25), pixel(40)].concat());
    }

    #[test]
    fn clear_pixels_do_not_darken_their_neighbours() {
        let bytes = [200, 100, 50, 255, 0, 0, 0, 0];
        let (half, ..) = halve(&bytes, 2, 1);
        assert_eq!(half, [200, 100, 50, 128]);
    }

    #[test]
    fn the_smallest_copy_that_is_sharp_enough_is_drawn() {
        let picture = Picture::with_copies(plain(4000, 2000)).unwrap();
        assert_eq!(picture.pixels, size(4000., 2000.));
        assert_eq!(picture.level_count(), 3);
        let width = |over: f32| pixels_of(&picture.for_width(over)).width;
        assert_eq!(width(9000.), 4000.);
        assert_eq!(width(2001.), 4000.);
        assert_eq!(width(2000.), 2000.);
        assert_eq!(width(300.), 1000.);
    }

    #[test]
    fn a_picture_too_large_for_the_card_is_drawn_from_a_copy() {
        let picture = Picture::with_copies(plain(20_000, 10)).unwrap();
        assert_eq!(picture.pixels, size(20_000., 10.));
        assert_eq!(pixels_of(&picture.for_width(20_000.)).width, 5_000.);
    }

    #[test]
    fn an_animation_too_large_for_the_card_is_refused() {
        let frame = || Frame::new(RgbaImage::new(9_000, 1));
        let image = Arc::new(RenderImage::new(vec![frame(), frame()]));
        assert!(Picture::with_copies(image).is_none());
    }

    #[test]
    fn small_and_empty_pictures_have_no_copies() {
        assert_eq!(
            Picture::with_copies(plain(800, 600)).unwrap().level_count(),
            1
        );
        assert_eq!(Picture::with_copies(plain(0, 0)).unwrap().level_count(), 1);
    }
}
