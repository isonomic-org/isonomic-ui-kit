// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, ElementId, InteractiveElement as _, IntoElement, ParentElement,
    PathBuilder, Pixels, Point, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, canvas, div, prelude::FluentBuilder as _, px, rems,
};
use isonomic_ui_base::{LogicalStyledExt as _, Placement, TestSupportExt as _};
use rust_i18n::t;
use smallvec::SmallVec;

use crate::{
    ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, TextRole as _,
    ThemeStyled as _,
    button::{Button, ButtonVariants as _},
    popover::{arrow_join_bounds, arrow_points},
    styled::popover_ring,
};

/// How far the tip stands out from the surface.
const TIP: Pixels = px(7.);

type CloseHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// A popover that points at a spot, such as a place on a map or a point of a
/// chart, where a [`Popover`](crate::popover::Popover) opens from a button.
///
/// It shows for as long as its owner draws it. The end of its tip is the
/// middle of the element's edge, so an owner that places elements itself puts
/// that point on the spot. [`at`](Self::at) does so inside a parent that is
/// positioned.
///
/// ```
/// # mod isonomic_ui { pub extern crate isonomic_ui_component as component; }
/// use gpui::{ParentElement as _, point, px};
/// use isonomic_ui::component::pointing_popover::PointingPopover;
///
/// let _ = PointingPopover::new("station")
///     .at(point(px(120.), px(80.)))
///     .on_close(|_, _| {})
///     .child("Central station");
/// ```
#[derive(IntoElement)]
pub struct PointingPopover {
    id: ElementId,
    side: Placement,
    at: Option<Point<Pixels>>,
    offset: Pixels,
    close_icon: Icon,
    on_close: Option<CloseHandler>,
    accessibility_label: Option<SharedString>,
    style: StyleRefinement,
    children: SmallVec<[AnyElement; 2]>,
}

impl PointingPopover {
    /// A popover above the spot it points at.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            side: Placement::Top,
            at: None,
            offset: px(0.),
            close_icon: IconName::Close.into(),
            on_close: None,
            accessibility_label: None,
            style: StyleRefinement::default(),
            children: SmallVec::new(),
        }
    }

    /// The side of the spot it stands on: above it by default.
    pub fn side(mut self, side: Placement) -> Self {
        self.side = side;
        self
    }

    /// Places the end of the tip at a point of the parent, which has to be
    /// positioned, as with `relative`.
    pub fn at(mut self, spot: Point<Pixels>) -> Self {
        self.at = Some(spot);
        self
    }

    /// Leaves room between the spot and the tip, such as for a pin.
    pub fn offset(mut self, offset: impl Into<Pixels>) -> Self {
        self.offset = offset.into();
        self
    }

    /// Shows a close button. The owner then stops drawing the popover.
    pub fn on_close(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }

    /// Replaces the close button's icon, for a host that carries its own
    /// drawings.
    pub fn close_icon(mut self, icon: impl Into<Icon>) -> Self {
        self.close_icon = icon.into();
        self
    }

    /// Names the popover for screen readers, such as the place it is about.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }
}

impl ParentElement for PointingPopover {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// Styles the surface, such as with `max_w`.
impl Styled for PointingPopover {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for PointingPopover {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let side = self.side;
        let fill = self
            .style
            .background
            .as_ref()
            .and_then(gpui::Fill::color)
            .unwrap_or_else(|| cx.theme().popover.into());
        let ring = popover_ring(cx);
        let radius = cx.theme().radius;
        let surface = div()
            .relative()
            .flex_none()
            .max_w(rems(17.5))
            .popover_style(cx)
            .text_body()
            .p_3()
            .refine_style(&self.style)
            // Whatever the owner's padding, the text stays clear of the button.
            .when(self.on_close.is_some(), |this| this.pe(px(32.), cx))
            .children(self.children)
            .when_some(self.on_close, |this, close| {
                this.child(
                    div().absolute().top(px(6.)).inset_e(px(6.), cx).child(
                        Button::new("close")
                            .ghost()
                            .xsmall()
                            .icon(self.close_icon)
                            .tooltip(t!("PointingPopover.close"))
                            .on_click(move |_, window, cx| close(window, cx)),
                    ),
                )
            })
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        let spot = Bounds::new(bounds.center(), gpui::size(px(0.), px(0.)));
                        // The arrow's side is the one the surface opens to.
                        let points = arrow_points(bounds, spot, side, TIP, radius);
                        let mut tip = PathBuilder::fill();
                        tip.move_to(points[0]);
                        tip.line_to(points[1]);
                        tip.line_to(points[2]);
                        tip.close();
                        if let Ok(path) = tip.build() {
                            window.paint_path(path, fill);
                        }
                        // Covers the surface's own edge where the tip joins it.
                        window
                            .paint_quad(gpui::fill(arrow_join_bounds(points, side, px(1.)), fill));
                        let mut edge = PathBuilder::stroke(px(1.));
                        edge.move_to(points[0]);
                        edge.line_to(points[1]);
                        edge.line_to(points[2]);
                        if let Ok(path) = edge.build() {
                            window.paint_path(path, ring);
                        }
                    },
                )
                .absolute()
                .inset_0()
                .size_full(),
            );
        let reach = TIP + self.offset;
        let body = div()
            .id(self.id)
            .role(Role::Group)
            .when_some(self.accessibility_label, |this, label| {
                this.aria_label(label)
            })
            .test_support()
            .flex()
            .flex_none()
            // A parent can stretch it: the surface stays where the tip is.
            .map(|this| match side {
                Placement::Top => this.pb(reach).justify_center().items_end(),
                Placement::Bottom => this.pt(reach).justify_center().items_start(),
                Placement::Left => this.pr(reach).justify_end().items_center(),
                Placement::Right => this.pl(reach).justify_start().items_center(),
            })
            // Scrolling goes on, so a map still zooms under the pointer.
            .child(surface.block_mouse_except_scroll());
        let Some(at) = self.at else {
            return body.into_any_element();
        };
        // A box without a size at the spot, which the popover grows out of.
        let spot = div()
            .absolute()
            .left(at.x)
            .top(at.y)
            .size_0()
            .flex()
            .items_center();
        match side {
            Placement::Top => spot.flex_col().justify_end(),
            Placement::Bottom => spot.flex_col().justify_start(),
            Placement::Left => spot.flex_row().justify_end(),
            Placement::Right => spot.flex_row().justify_start(),
        }
        .child(body)
        .into_any_element()
    }
}
