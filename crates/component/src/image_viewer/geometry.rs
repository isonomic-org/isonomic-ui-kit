// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The arithmetic of showing a picture larger or smaller than its frame.
//!
//! A scale of 1 shows one picture pixel per device pixel. `pan` is how far the
//! picture's centre is from the frame's centre.

use gpui::{Pixels, Point, Size, point, px};

/// The largest scale offered for a picture that is not tiny.
pub(super) const MAX_SCALE: f32 = 8.;

/// How much one press of a zoom button multiplies the scale.
pub(super) const STEP: f32 = 1.25;

/// The scale at which all of the picture shows. A picture smaller than the
/// frame keeps its own size.
pub(super) fn fit(picture: Size<Pixels>, frame: Size<Pixels>) -> f32 {
    let (width, height) = (f32::from(picture.width), f32::from(picture.height));
    if width <= 0. || height <= 0. || frame.width <= px(0.) || frame.height <= px(0.) {
        return 1.;
    }
    (f32::from(frame.width) / width)
        .min(f32::from(frame.height) / height)
        .min(1.)
}

/// `scale` kept between showing all of the picture and [`MAX_SCALE`].
pub(super) fn clamp_scale(scale: f32, fit: f32) -> f32 {
    if scale.is_finite() {
        scale.clamp(fit, MAX_SCALE.max(fit))
    } else {
        fit
    }
}

/// How far the picture can move each way before its edge comes inside the
/// frame; zero on an axis where all of it shows.
pub(super) fn reach(picture: Size<Pixels>, frame: Size<Pixels>, scale: f32) -> Point<Pixels> {
    point(
        ((picture.width * scale - frame.width) / 2.).max(px(0.)),
        ((picture.height * scale - frame.height) / 2.).max(px(0.)),
    )
}

/// `pan` kept within `reach`.
pub(super) fn clamp_pan(pan: Point<Pixels>, reach: Point<Pixels>) -> Point<Pixels> {
    point(
        pan.x.clamp(-reach.x, reach.x),
        pan.y.clamp(-reach.y, reach.y),
    )
}

/// The pan that keeps the point of the picture under `anchor` where it is
/// while the scale changes. `anchor` is measured from the frame's centre.
pub(super) fn pan_about(
    pan: Point<Pixels>,
    anchor: Point<Pixels>,
    from: f32,
    to: f32,
) -> Point<Pixels> {
    let ratio = if from > 0. { to / from } else { 1. };
    point(
        anchor.x - (anchor.x - pan.x) * ratio,
        anchor.y - (anchor.y - pan.y) * ratio,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;

    #[test]
    fn large_pictures_shrink_to_fit_and_small_ones_do_not_grow() {
        let frame = size(px(800.), px(600.));
        assert_eq!(fit(size(px(1600.), px(600.)), frame), 0.5);
        assert_eq!(fit(size(px(800.), px(2400.)), frame), 0.25);
        assert_eq!(fit(size(px(80.), px(60.)), frame), 1.);
        assert_eq!(fit(size(px(0.), px(60.)), frame), 1.);
        assert_eq!(fit(size(px(80.), px(60.)), Size::default()), 1.);
    }

    #[test]
    fn the_scale_stays_between_fit_and_the_largest() {
        assert_eq!(clamp_scale(0.1, 0.5), 0.5);
        assert_eq!(clamp_scale(100., 0.5), MAX_SCALE);
        assert_eq!(clamp_scale(f32::NAN, 0.5), 0.5);
        assert_eq!(clamp_scale(2., 0.5), 2.);
    }

    #[test]
    fn a_picture_moves_only_where_it_is_larger_than_its_frame() {
        let reach = reach(size(px(1000.), px(400.)), size(px(800.), px(600.)), 1.);
        assert_eq!(reach, point(px(100.), px(0.)));
        assert_eq!(
            clamp_pan(point(px(-400.), px(50.)), reach),
            point(px(-100.), px(0.))
        );
    }

    #[test]
    fn the_point_under_the_pointer_stays_put() {
        let (anchor, pan) = (point(px(120.), px(-40.)), point(px(10.), px(20.)));
        let next = pan_about(pan, anchor, 1., 2.);
        // The same picture point, before and after.
        let before = (anchor.x - pan.x) / 1.;
        let after = (anchor.x - next.x) / 2.;
        assert_eq!(before, after);
        assert_eq!(pan_about(pan, anchor, 2., 2.), pan);
    }
}
