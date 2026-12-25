// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where an overlay sits on a screen.

use isonomic_ui::{Bounds, Pixels, Size, point, px, size};

/// Transparent room around the content, so the shadow of a surface at the
/// edge is not cut off by the window.
pub(crate) const SHADOW_ROOM: Pixels = px(24.);

/// A hidden Dock leaves a strip this thin or thinner at its edge of the
/// screen's usable area. It is treated as no Dock at all.
const HIDDEN_DOCK_STRIP: Pixels = px(8.);

/// The place on the screen an overlay is anchored to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum OverlayPosition {
    /// Centred above the Dock, or above the screen's bottom edge when the
    /// Dock is hidden or at a side. The content grows upwards.
    #[default]
    BottomCenter,
    /// Under the menu bar at the right. The content grows down and left.
    TopRight,
    /// Half way up the right edge. The content grows to the left.
    RightCenter,
}

/// The bounds of the window that gives `content` room at `position`, `margin`
/// away from the edges of the usable area `visible` of the screen `screen`.
///
/// The window is larger than the content by [`SHADOW_ROOM`] on every side.
pub(crate) fn place(
    position: OverlayPosition,
    content: Size<Pixels>,
    margin: Pixels,
    screen: Bounds<Pixels>,
    visible: Bounds<Pixels>,
) -> Bounds<Pixels> {
    let bottom = if screen.bottom() - visible.bottom() <= HIDDEN_DOCK_STRIP {
        screen.bottom()
    } else {
        visible.bottom()
    };
    let right = if screen.right() - visible.right() <= HIDDEN_DOCK_STRIP {
        screen.right()
    } else {
        visible.right()
    };
    // Below the content's own edge by the room its shadow needs.
    let outset = margin - SHADOW_ROOM;
    let window = size(
        content.width + SHADOW_ROOM * 2.,
        content.height + SHADOW_ROOM * 2.,
    );
    let origin = match position {
        OverlayPosition::BottomCenter => point(
            visible.center().x - window.width / 2.,
            bottom - outset - window.height,
        ),
        OverlayPosition::TopRight => point(right - outset - window.width, visible.top() + outset),
        OverlayPosition::RightCenter => point(
            right - outset - window.width,
            visible.center().y - window.height / 2.,
        ),
    };
    Bounds::new(origin, window)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
    }

    /// The part of the window the content fills.
    fn content_of(position: OverlayPosition, visible: Bounds<Pixels>) -> Bounds<Pixels> {
        let screen = bounds(0., 0., 1440., 900.);
        let window = place(position, size(px(200.), px(36.)), px(24.), screen, visible);
        Bounds::new(
            window.origin + point(SHADOW_ROOM, SHADOW_ROOM),
            window.size - size(SHADOW_ROOM * 2., SHADOW_ROOM * 2.),
        )
    }

    #[test]
    fn sits_above_the_dock_in_the_middle() {
        let content = content_of(
            OverlayPosition::BottomCenter,
            bounds(0., 25., 1440., 805.), // A 70 high Dock and a menu bar.
        );
        assert_eq!(content, bounds(620., 830. - 24. - 36., 200., 36.));
    }

    #[test]
    fn a_hidden_dock_leaves_no_gap() {
        for strip in [0., 4.] {
            let content = content_of(
                OverlayPosition::BottomCenter,
                bounds(0., 25., 1440., 875. - strip),
            );
            assert_eq!(content.bottom(), px(900. - 24.));
        }
    }

    #[test]
    fn a_side_dock_moves_the_middle_and_not_the_bottom() {
        let content = content_of(
            OverlayPosition::BottomCenter,
            bounds(80., 25., 1360., 875.), // The Dock at the left.
        );
        assert_eq!(content, bounds(660., 900. - 24. - 36., 200., 36.));
    }

    #[test]
    fn the_right_positions_keep_the_margin() {
        let visible = bounds(0., 25., 1440., 805.);
        assert_eq!(
            content_of(OverlayPosition::TopRight, visible),
            bounds(1440. - 24. - 200., 25. + 24., 200., 36.)
        );
        let middle = content_of(OverlayPosition::RightCenter, visible);
        assert_eq!(middle.right(), px(1440. - 24.));
        assert_eq!(middle.center().y, visible.center().y);
    }
}
