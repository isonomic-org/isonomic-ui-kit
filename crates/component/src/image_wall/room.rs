// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::rc::Rc;

use gpui::{
    App, AvailableSpace, Bounds, Element, ElementId, GlobalElementId, InspectorElementId,
    IntoElement, LayoutId, Pixels, Style, Window, px, relative, size,
};

use super::layout::{self, Row};

/// Takes the room the rows need, which follows from the width.
///
/// The wall is as high as it will be from its first frame, so a container
/// that scrolls keeps its place when the wall comes back to it.
pub(super) struct Room {
    pub(super) ratios: Rc<[f32]>,
    pub(super) row_height: Pixels,
    pub(super) gap: Pixels,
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
        let layout = window.request_measured_layout(style, move |known, available, _, _| {
            let width = known.width.unwrap_or(match available.width {
                AvailableSpace::Definite(width) => width,
                AvailableSpace::MinContent | AvailableSpace::MaxContent => px(0.),
            });
            let rows = layout::rows(&ratios, width, row_height, gap);
            size(width, rows.last().map_or(px(0.), Row::bottom))
        });
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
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
