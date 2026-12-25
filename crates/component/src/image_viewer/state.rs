// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::{
    App, Bounds, Context, Entity, EventEmitter, FocusHandle, Focusable, ImageSource, Pixels, Point,
    SharedString, Size, Subscription, WeakEntity, Window, point, px,
};

use super::geometry;
use crate::picture::{PictureCache, PictureLoad};

/// One picture of an [`ImageViewerState`].
#[derive(Clone)]
pub struct ViewerImage {
    pub(super) source: ImageSource,
    pub(super) alt: SharedString,
    pub(super) caption: Option<SharedString>,
}

impl ViewerImage {
    /// A picture. `alt` describes it for screen readers.
    pub fn new(source: impl Into<ImageSource>, alt: impl Into<SharedString>) -> Self {
        Self {
            source: source.into(),
            alt: alt.into(),
            caption: None,
        }
    }

    /// A line shown under the picture, such as its file name.
    pub fn caption(mut self, caption: impl Into<SharedString>) -> Self {
        self.caption = Some(caption.into());
        self
    }
}

/// What an [`ImageViewerState`] reports.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ImageViewerEvent {
    /// Another picture shows; the index of it.
    Change(usize),
}

/// The pictures of an [`ImageViewer`](super::ImageViewer), which one shows,
/// and how it is zoomed.
///
/// Pictures are read and decoded away from the window's thread. Only the one
/// showing and its two neighbours are kept in memory.
pub struct ImageViewerState {
    images: Vec<ViewerImage>,
    index: usize,
    /// The scale the person chose; none while all of the picture shows.
    scale: Option<f32>,
    pan: Point<Pixels>,
    /// Where the picture is shown, from the last frame.
    pub(super) frame: Bounds<Pixels>,
    /// The viewer that measures `frame`.
    pub(super) mount: Option<WeakEntity<Mount>>,
    /// The picture's size at a scale of 1, once it is loaded.
    picture: Option<Size<Pixels>>,
    /// The pointer's last place while it moves the picture.
    held: Option<Point<Pixels>>,
    pub(super) cache: Entity<PictureCache>,
    pub(super) focus_handle: FocusHandle,
    _cache_changed: Subscription,
}

impl EventEmitter<ImageViewerEvent> for ImageViewerState {}

impl Focusable for ImageViewerState {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl ImageViewerState {
    /// A viewer on the first of `images`.
    pub fn new(images: impl IntoIterator<Item = ViewerImage>, cx: &mut Context<Self>) -> Self {
        let cache = PictureCache::new(cx);
        Self {
            images: images.into_iter().collect(),
            index: 0,
            scale: None,
            pan: Point::default(),
            frame: Bounds::default(),
            mount: None,
            picture: None,
            held: None,
            _cache_changed: cx.observe(&cache, |_, _, cx| cx.notify()),
            cache,
            focus_handle: cx.focus_handle(),
        }
    }

    /// Start on another picture than the first.
    pub fn default_index(mut self, index: usize) -> Self {
        self.index = index.min(self.images.len().saturating_sub(1));
        self
    }

    /// Replace the pictures and show the one at `index`.
    pub fn set_images(
        &mut self,
        images: impl IntoIterator<Item = ViewerImage>,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        self.images = images.into_iter().collect();
        self.index = index.min(self.images.len().saturating_sub(1));
        self.reset_view();
        cx.notify();
    }

    /// The pictures.
    pub fn images(&self) -> &[ViewerImage] {
        &self.images
    }

    /// Which picture shows.
    pub fn index(&self) -> usize {
        self.index
    }

    pub(super) fn image(&self) -> Option<&ViewerImage> {
        self.images.get(self.index)
    }

    /// Show the picture at `index`, all of it. An index past the end is
    /// ignored.
    pub fn show(&mut self, index: usize, cx: &mut Context<Self>) {
        if index == self.index || index >= self.images.len() {
            return;
        }
        self.index = index;
        self.reset_view();
        cx.emit(ImageViewerEvent::Change(index));
        cx.notify();
    }

    /// Whether there is a picture before this one.
    pub fn has_previous(&self) -> bool {
        self.index > 0
    }

    /// Whether there is a picture after this one.
    pub fn has_next(&self) -> bool {
        self.index + 1 < self.images.len()
    }

    /// Show the picture before this one, if there is one.
    pub fn show_previous(&mut self, cx: &mut Context<Self>) {
        if self.has_previous() {
            self.show(self.index - 1, cx);
        }
    }

    /// Show the picture after this one, if there is one.
    pub fn show_next(&mut self, cx: &mut Context<Self>) {
        self.show(self.index + 1, cx);
    }

    fn reset_view(&mut self) {
        self.scale = None;
        self.pan = Point::default();
        self.picture = None;
        self.held = None;
    }

    /// How large the picture is drawn: at 1, one picture pixel takes one
    /// device pixel.
    pub fn scale(&self) -> f32 {
        let fit = self.fit_scale();
        self.scale
            .map_or(fit, |scale| geometry::clamp_scale(scale, fit))
    }

    /// Whether all of the picture shows, and keeps showing as the viewer is
    /// resized.
    pub fn is_fit(&self) -> bool {
        self.scale.is_none()
    }

    /// Whether there is a picture to zoom.
    pub(super) fn is_loaded(&self) -> bool {
        self.picture.is_some()
    }

    pub(super) fn can_zoom_in(&self) -> bool {
        self.picture.is_some() && self.scale() < geometry::MAX_SCALE
    }

    pub(super) fn can_zoom_out(&self) -> bool {
        self.picture.is_some() && self.scale() > self.fit_scale()
    }

    fn fit_scale(&self) -> f32 {
        self.picture
            .map_or(1., |picture| geometry::fit(picture, self.frame.size))
    }

    /// Show the whole picture.
    pub fn zoom_to_fit(&mut self, cx: &mut Context<Self>) {
        self.scale = None;
        self.pan = Point::default();
        cx.notify();
    }

    /// Draw the picture at `scale`, keeping its middle in place. A scale that
    /// would leave the picture smaller than the whole of it showing shows the
    /// whole of it.
    pub fn zoom_to(&mut self, scale: f32, cx: &mut Context<Self>) {
        self.zoom_about(scale, self.frame.center(), cx);
    }

    /// Zoom in one step.
    pub fn zoom_in(&mut self, cx: &mut Context<Self>) {
        self.zoom_to(self.scale() * geometry::STEP, cx);
    }

    /// Zoom out one step.
    pub fn zoom_out(&mut self, cx: &mut Context<Self>) {
        self.zoom_to(self.scale() / geometry::STEP, cx);
    }

    /// Zoom to `scale`, keeping what is under `position` in the window there.
    pub(super) fn zoom_about(
        &mut self,
        scale: f32,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let Some(picture) = self.picture else {
            return;
        };
        let (from, fit) = (self.scale(), self.fit_scale());
        let to = geometry::clamp_scale(scale, fit);
        if to <= fit {
            return self.zoom_to_fit(cx);
        }
        let anchor = position - self.frame.center();
        let pan = geometry::pan_about(self.pan, anchor, from, to);
        self.pan = geometry::clamp_pan(pan, geometry::reach(picture, self.frame.size, to));
        self.scale = Some(to);
        cx.notify();
    }

    /// Between showing the whole picture and its actual size, at `position`.
    /// A picture whose actual size already fits goes to twice that.
    pub(super) fn toggle_zoom(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        if self.is_fit() {
            let close = if self.fit_scale() < 1. { 1. } else { 2. };
            self.zoom_about(close, position, cx);
        } else {
            self.zoom_to_fit(cx);
        }
    }

    /// How far the picture can move each way.
    pub(super) fn reach(&self) -> Point<Pixels> {
        self.picture.map_or_else(Point::default, |picture| {
            geometry::reach(picture, self.frame.size, self.scale())
        })
    }

    /// Whether some of the picture is outside the frame.
    pub(super) fn can_pan(&self) -> bool {
        let reach = self.reach();
        reach.x > px(0.) || reach.y > px(0.)
    }

    /// Move the picture by `delta`; true if it moved.
    pub(super) fn pan_by(&mut self, delta: Point<Pixels>, cx: &mut Context<Self>) -> bool {
        let pan = geometry::clamp_pan(self.pan + delta, self.reach());
        let moved = pan != self.pan;
        if moved {
            self.pan = pan;
            cx.notify();
        }
        moved
    }

    pub(super) fn hold(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        if self.can_pan() {
            self.held = Some(position);
            cx.notify();
        }
    }

    pub(super) fn is_held(&self) -> bool {
        self.held.is_some()
    }

    pub(super) fn drag_to(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        if let Some(last) = self.held.replace(position) {
            self.pan_by(position - last, cx);
        }
    }

    pub(super) fn let_go(&mut self, cx: &mut Context<Self>) {
        if self.held.take().is_some() {
            cx.notify();
        }
    }

    pub(super) fn retry(&mut self, cx: &mut Context<Self>) {
        if let Some(image) = self.images.get(self.index) {
            self.cache
                .update(cx, |cache, cx| cache.retry(&image.source, cx));
        }
    }

    /// The frame the picture is shown in, as measured by `mount` while drawing.
    pub(super) fn set_frame(
        &mut self,
        frame: Bounds<Pixels>,
        mount: &Entity<Mount>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let owner = self
            .mount
            .as_ref()
            .filter(|owner| owner.upgrade().is_some());
        match owner {
            // Two viewers taking turns would never come to rest.
            Some(owner) if owner.entity_id() != mount.entity_id() => return,
            Some(_) => {}
            None => self.mount = Some(mount.downgrade()),
        }
        if self.frame == frame {
            return;
        }
        self.frame = frame;
        self.pan = geometry::clamp_pan(self.pan, self.reach());
        // The controls show the zoom, which the frame's size decides. Telling
        // them has to wait until this draw is over.
        let state = cx.entity().downgrade();
        window.defer(cx, move |_, cx| {
            state.update(cx, |_, cx| cx.notify()).ok();
        });
    }

    /// The picture showing, loading its neighbours too and freeing the rest.
    pub(super) fn load(&mut self, window: &mut Window, cx: &mut Context<Self>) -> PictureLoad {
        let Some(current) = self.images.get(self.index) else {
            return PictureLoad::Failed;
        };
        let near = self.index.saturating_sub(1)..(self.index + 2).min(self.images.len());
        let load = self.cache.update(cx, |cache, cx| {
            let near = &self.images[near];
            cache.keep_only(near.iter().map(|image| &image.source), window, cx);
            let load = cache.load(&current.source, window, cx);
            // The neighbours wait, so the picture asked for comes first.
            if !matches!(load, PictureLoad::Loading) {
                for image in near {
                    cache.load(&image.source, window, cx);
                }
            }
            load
        });
        if let PictureLoad::Ready(picture) = &load {
            let density = window.scale_factor();
            self.picture = Some(picture.pixels.map(|side| px(side / density)));
        }
        load
    }

    /// Where the picture is drawn in a frame of this size, from its corner,
    /// once it is loaded.
    pub(super) fn placement_in(&self, frame: Size<Pixels>) -> Option<Bounds<Pixels>> {
        let picture = self.picture?;
        let fit = geometry::fit(picture, frame);
        let scale = self
            .scale
            .map_or(fit, |scale| geometry::clamp_scale(scale, fit));
        let size = picture.map(|side| side * scale);
        let pan = geometry::clamp_pan(self.pan, geometry::reach(picture, frame, scale));
        let origin = point(
            (frame.width - size.width) / 2. + pan.x,
            (frame.height - size.height) / 2. + pan.y,
        );
        Some(Bounds::new(origin, size))
    }

    #[cfg(test)]
    pub(super) fn placement(&self) -> Option<Bounds<Pixels>> {
        self.placement_in(self.frame.size)
    }
}

/// One place an [`ImageViewerState`] is shown. The newest measures the frame
/// that the zoom works in, so a viewer opened over a page takes over until it
/// closes.
pub(super) struct Mount;

impl Mount {
    pub(super) fn new(state: &Entity<ImageViewerState>, cx: &mut Context<Self>) -> Self {
        let mount = cx.weak_entity();
        // The view around the viewer draws when its mount changes, even one
        // that is otherwise drawn from the last frame.
        cx.observe(state, |_, _, cx| cx.notify()).detach();
        state.update(cx, |state, _| state.mount = Some(mount));
        let state = state.downgrade();
        cx.on_release(move |_, cx| {
            // Whoever is left draws again and takes over.
            state.update(cx, |_, cx| cx.notify()).ok();
        })
        .detach();
        Self
    }
}
