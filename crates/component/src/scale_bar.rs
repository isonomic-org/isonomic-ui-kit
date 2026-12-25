// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::{
    App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, RenderOnce,
    Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div, px,
};
use isonomic_ui_base::TestSupportExt as _;
use rust_i18n::t;

use crate::{StyledExt as _, overlay_caption::OverlayCaption, v_flex};

/// How high the ends of the bar stand.
const TICK: Pixels = px(5.);

/// A line of a known length with what it stands for, such as "500 m" on a
/// map, a floor plan or a microscope picture.
///
/// The owner works out both: a round distance, and how many pixels it takes
/// at the present zoom.
///
/// ```
/// # mod isonomic_ui { pub extern crate isonomic_ui_component as component; }
/// use gpui::px;
/// use isonomic_ui::component::scale_bar::ScaleBar;
///
/// let _ = ScaleBar::new("scale", px(84.), "500 m");
/// ```
#[derive(IntoElement)]
pub struct ScaleBar {
    id: ElementId,
    length: Pixels,
    label: SharedString,
    style: StyleRefinement,
}

impl ScaleBar {
    /// A bar `length` long that stands for `label`.
    pub fn new(
        id: impl Into<ElementId>,
        length: impl Into<Pixels>,
        label: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            length: length.into(),
            label: label.into(),
            style: StyleRefinement::default(),
        }
    }
}

impl Styled for ScaleBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ScaleBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let length = f32::from(self.length);
        // The two ends take a pixel each.
        let length = px(if length.is_finite() {
            length.max(2.)
        } else {
            2.
        });
        let name = t!("ScaleBar.label", distance = self.label).to_string();
        div()
            .id(self.id)
            .role(Role::Image)
            .aria_label(name)
            .test_support()
            .flex()
            .refine_style(&self.style)
            .child(
                OverlayCaption::new().pb(px(4.)).child(
                    v_flex()
                        .items_start()
                        .child(div().whitespace_nowrap().child(self.label))
                        .child(
                            div()
                                .debug_selector(|| "scale-bar-line".into())
                                .flex_none()
                                .w(length)
                                .h(TICK)
                                .border_1()
                                .border_t_0()
                                .border_color(crate::look::ink::strong(cx)),
                        ),
                ),
            )
    }
}
