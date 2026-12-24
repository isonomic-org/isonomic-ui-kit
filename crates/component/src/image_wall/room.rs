// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{cell::RefCell, rc::Rc};

use gpui::{
    App, AvailableSpace, Bounds, Element, ElementId, Entity, GlobalElementId, InspectorElementId,
    IntoElement, LayoutId, Pixels, Style, Window, px, relative, size,
};

use super::{
    layout::{self, Row},
    mount::Mount,
};

/// Takes the room the rows need, which follows from the width.
///
/// The wall is as high as it will be from its first frame, so a container
/// that scrolls keeps its place when the wall comes back to it.
pub(super) struct Room {
    pub(super) ratios: Rc<[f32]>,
    pub(super) row_height: Pixels,
    pub(super) gap: Pixels,
    pub(super) mount: Entity<Mount>,
    /// The widths it was asked about in this frame.
    pub(super) widths: Rc<RefCell<Vec<Pixels>>>,
}

impl IntoElement for Room {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for Room {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        _: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.flex_shrink = 0.;
        let (ratios, row_height, gap) = (self.ratios.clone(), self.row_height, self.gap);
        let widths = self.widths.clone();
        let layout = window.request_measured_layout(style, move |known, available, _, _| {
            let width = known.width.unwrap_or(match available.width {
                AvailableSpace::Definite(width) => width,
                AvailableSpace::MinContent | AvailableSpace::MaxContent => px(0.),
            });
            widths.borrow_mut().push(width);
            let rows = layout::rows(&ratios, width, row_height, gap);
            size(width, rows.last().map_or(px(0.), Row::bottom))
        });
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        mut bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        // The bounds are rounded to whole device pixels. The rows have to be
        // the ones the height was worked out from, or a long wall would end
        // lower than its last row.
        let nearest = self
            .widths
            .borrow()
            .iter()
            .copied()
            .min_by_key(|width| (*width - bounds.size.width).abs());
        if let Some(width) = nearest {
            bounds.size.width = width;
        }
        let shown = window.content_mask().bounds;
        self.mount
            .update(cx, |mount, cx| mount.measure(bounds, shown, window, cx));
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }
}
