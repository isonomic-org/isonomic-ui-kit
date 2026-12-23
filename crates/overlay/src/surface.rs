// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an overlay draws, and the record of where it can be clicked.

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use isonomic_ui::component::ThemeStyled as _;
use isonomic_ui::{
    AnyElement, App, Bounds, Corners, Div, Global, IntoElement, ParentElement, Pixels, Point,
    RenderOnce, StyleRefinement, Styled, Window, WindowId, canvas, div, point, px,
};

/// What of an overlay is under the pointer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Hit {
    /// Nothing: the pointer belongs to whatever is behind the overlay.
    #[default]
    Outside,
    /// A surface.
    Surface,
    /// A control on a surface.
    Control,
}

/// Where the overlay in one window was last drawn.
#[derive(Debug, Default)]
pub(crate) struct Drawn {
    surfaces: Vec<(Bounds<Pixels>, Corners<Pixels>)>,
    controls: Vec<Bounds<Pixels>>,
}

impl Drawn {
    /// Forget the last frame.
    pub(crate) fn clear(&mut self) {
        self.surfaces.clear();
        self.controls.clear();
    }

    /// What is at `position`.
    pub(crate) fn hit(&self, position: Point<Pixels>) -> Hit {
        let on_surface = self
            .surfaces
            .iter()
            .any(|(bounds, corners)| in_rounded(*bounds, *corners, position));
        if !on_surface {
            Hit::Outside
        } else if self.controls.iter().any(|area| area.contains(&position)) {
            Hit::Control
        } else {
            Hit::Surface
        }
    }

    /// Whether `position` is within `distance` of a surface.
    pub(crate) fn is_near(&self, position: Point<Pixels>, distance: Pixels) -> bool {
        self.surfaces
            .iter()
            .any(|(bounds, _)| bounds.dilate(distance).contains(&position))
    }
}

/// Whether `position` is inside `bounds` with its corners rounded off.
fn in_rounded(bounds: Bounds<Pixels>, corners: Corners<Pixels>, position: Point<Pixels>) -> bool {
    if !bounds.contains(&position) {
        return false;
    }
    let center = bounds.center();
    let (left, top) = (position.x < center.x, position.y < center.y);
    let radius = match (left, top) {
        (true, true) => corners.top_left,
        (false, true) => corners.top_right,
        (true, false) => corners.bottom_left,
        (false, false) => corners.bottom_right,
    }
    .min(bounds.size.width / 2.)
    .min(bounds.size.height / 2.);
    // How far the point is past the centre of the corner's circle.
    let past = point(
        if left {
            bounds.left() + radius - position.x
        } else {
            position.x - (bounds.right() - radius)
        }
        .max(px(0.)),
        if top {
            bounds.top() + radius - position.y
        } else {
            position.y - (bounds.bottom() - radius)
        }
        .max(px(0.)),
    );
    past.x.as_f32().hypot(past.y.as_f32()) <= radius.as_f32()
}

/// The drawn areas of every open overlay, by window.
#[derive(Default)]
struct Windows(HashMap<WindowId, Rc<RefCell<Drawn>>>);

impl Global for Windows {}

/// Start recording what is drawn in `window`.
pub(crate) fn track(window: WindowId, cx: &mut App) -> Rc<RefCell<Drawn>> {
    let drawn = Rc::<RefCell<Drawn>>::default();
    cx.default_global::<Windows>()
        .0
        .insert(window, drawn.clone());
    drawn
}

/// Stop recording what is drawn in `window`.
pub(crate) fn untrack(window: WindowId, cx: &mut App) {
    cx.default_global::<Windows>().0.remove(&window);
}

/// An invisible layer that covers its parent and records its bounds each
/// frame, when the window is an overlay's.
fn recorder(
    record: impl FnOnce(&mut Drawn, Bounds<Pixels>) + 'static,
) -> impl IntoElement + Styled {
    canvas(
        move |bounds, window, cx| {
            let id = window.window_handle().window_id();
            let drawn = cx
                .try_global::<Windows>()
                .and_then(|windows| windows.0.get(&id));
            if let Some(drawn) = drawn {
                record(&mut drawn.borrow_mut(), bounds);
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
}

/// A visible piece of an [`Overlay`](crate::Overlay): the part of the window
/// that takes the pointer.
///
/// It looks like the library's popovers and is styled like any element: set a
/// background, padding or [`rounded`](Styled::rounded) corners over the
/// defaults. Clicks outside its rounded shape go to what is behind it. An
/// overlay can draw several, such as a bar with a card above it, and clicks
/// between them pass through.
///
/// Do not put one inside a view drawn with `cached`: a frame that reuses the
/// view does not record where the surface is, and clicks pass through it.
///
/// In a window that is not an overlay it only draws.
#[derive(IntoElement, Default)]
pub struct OverlaySurface {
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl OverlaySurface {
    /// An empty surface.
    pub fn new() -> Self {
        Self::default()
    }
}

impl Styled for OverlaySurface {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for OverlaySurface {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for OverlaySurface {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        use isonomic_ui::Refineable as _;

        let mut surface = div().relative().popover_style(cx);
        surface.style().refine(&self.style);
        let rem = window.rem_size();
        let radii = &surface.style().corner_radii;
        let pixels = |length: Option<isonomic_ui::AbsoluteLength>| {
            length.map_or(px(0.), |length| length.to_pixels(rem))
        };
        let corners = Corners {
            top_left: pixels(radii.top_left),
            top_right: pixels(radii.top_right),
            bottom_right: pixels(radii.bottom_right),
            bottom_left: pixels(radii.bottom_left),
        };
        // An absolute child starts inside the border, which can be clicked too.
        let border = surface.style().border_widths.clone();
        let outset = |width| -pixels(width);
        let (top, right) = (outset(border.top), outset(border.right));
        let (bottom, left) = (outset(border.bottom), outset(border.left));
        surface.children(self.children).child(
            recorder(move |drawn, bounds| drawn.surfaces.push((bounds, corners)))
                .top(top)
                .right(right)
                .bottom(bottom)
                .left(left),
        )
    }
}

/// Wraps a button, or anything else that can be pressed, on an
/// [`OverlaySurface`], so the pointer turns into a hand over it.
///
/// The system asks the key window for the shape of the pointer, and an
/// overlay is never the key window. A control on an overlay therefore keeps its own cursor, hover and pressed styles, and is
/// wrapped in this as well. Leave out the wrapper while the control is
/// disabled.
pub fn overlay_control(control: impl IntoElement) -> Div {
    div()
        .relative()
        .flex_none()
        .child(control)
        .child(recorder(|drawn, bounds| drawn.controls.push(bounds)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use isonomic_ui::size;

    fn bounds(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
    }

    #[test]
    fn a_click_beside_a_rounded_corner_passes_through() {
        let pill = Drawn {
            surfaces: vec![(bounds(0., 0., 200., 36.), Corners::all(px(999.)))],
            controls: vec![],
        };
        assert_eq!(pill.hit(point(px(2.), px(2.))), Hit::Outside);
        assert_eq!(pill.hit(point(px(198.), px(34.))), Hit::Outside);
        assert_eq!(pill.hit(point(px(1.), px(18.))), Hit::Surface);
        assert_eq!(pill.hit(point(px(100.), px(1.))), Hit::Surface);
    }

    #[test]
    fn a_control_counts_only_on_a_surface() {
        let drawn = Drawn {
            surfaces: vec![(bounds(0., 0., 100., 40.), Corners::all(px(0.)))],
            controls: vec![bounds(80., 0., 40., 40.)],
        };
        assert_eq!(drawn.hit(point(px(90.), px(20.))), Hit::Control);
        assert_eq!(drawn.hit(point(px(110.), px(20.))), Hit::Outside);
        assert_eq!(drawn.hit(point(px(10.), px(20.))), Hit::Surface);
    }

    #[test]
    fn the_gap_between_two_surfaces_passes_through() {
        let drawn = Drawn {
            surfaces: vec![
                (bounds(0., 0., 320., 80.), Corners::all(px(12.))),
                (bounds(60., 88., 200., 36.), Corners::all(px(18.))),
            ],
            controls: vec![],
        };
        assert_eq!(drawn.hit(point(px(160.), px(84.))), Hit::Outside);
        assert!(drawn.is_near(point(px(160.), px(84.)), px(10.)));
        assert!(!drawn.is_near(point(px(160.), px(300.)), px(10.)));
    }
}
