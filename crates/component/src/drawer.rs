// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use isonomic_ui_base::TestSupportExt as _;
use std::{rc::Rc, time::Duration};

use gpui::{
    AbsoluteLength, AnyElement, App, ClickEvent, DefiniteLength, DismissEvent, Edges, EventEmitter,
    FocusHandle, InteractiveElement as _, IntoElement, ParentElement, Pixels, RenderOnce,
    StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _, px,
};
use isonomic_ui_base::{
    Drawer as BaseDrawer, ElementExt as _, LayoutDirection, LogicalStyledExt as _,
    TextSelectionScopeId, actions::Cancel, motion::Transition,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    ActiveTheme, IconName, Placement, Sizable, StyledExt as _, TextRole as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    dialog::overlay_color,
    h_flex,
    scroll::ScrollableElement as _,
    title_bar::TITLE_BAR_HEIGHT,
    v_flex,
};

pub(crate) fn init(_: &mut App) {}

/// How long a drawer takes to slide in or out: the theme's normal duration,
/// nothing under reduced motion.
pub(crate) fn drawer_motion_duration(cx: &App) -> Duration {
    if cx.reduce_motion() {
        Duration::ZERO
    } else {
        cx.theme().motion_tokens().duration_normal
    }
}

/// The entrance and exit a drawer rides: the same curve both ways, so closing
/// mid-entrance reverses from where it is.
pub(crate) fn drawer_transition(cx: &App) -> Transition {
    let easing = cx.theme().motion_tokens().easing_enter.clone();
    Transition::new(drawer_motion_duration(cx))
        .ease(move |delta| easing.sample(delta).clamp(0., 1.))
}

/// How far a drawer of `extent` sits past its edge at `visibility` (0 hidden,
/// 1 at rest).
pub(crate) fn slide_offset(extent: Pixels, visibility: f32) -> Pixels {
    extent.max(px(0.)) * (1. - visibility.clamp(0., 1.))
}

/// The physical side a drawer opened at `placement` slides in from.
///
/// Left and right are written for left-to-right layout, so `Right` (the
/// default) is the end edge: in RTL the drawer slides in from the left.
pub(crate) fn physical_placement(placement: Placement, direction: LayoutDirection) -> Placement {
    match (placement, direction) {
        (Placement::Left, LayoutDirection::Rtl) => Placement::Right,
        (Placement::Right, LayoutDirection::Rtl) => Placement::Left,
        (placement, _) => placement,
    }
}

/// The settings for drawers.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[non_exhaustive]
pub struct DrawerSettings {
    /// The margin top for the drawer, default is [`TITLE_BAR_HEIGHT`], the
    /// default theme's top bar. [`crate::Theme::set_top_bar_height`] moves it
    /// with the bar.
    pub margin_top: Pixels,
}

impl Default for DrawerSettings {
    fn default() -> Self {
        Self {
            margin_top: TITLE_BAR_HEIGHT,
        }
    }
}

/// Drawer component that slides in from the side of the window.
#[derive(IntoElement)]
pub struct Drawer {
    pub(crate) focus_handle: FocusHandle,
    pub(crate) placement: Placement,
    pub(crate) size: DefiniteLength,
    pub(crate) selection_scope: TextSelectionScopeId,
    resizable: bool,
    on_close: Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>,
    title_bar: bool,
    title: Option<AnyElement>,
    footer: Option<AnyElement>,
    style: StyleRefinement,
    children: Vec<AnyElement>,
    overlay: bool,
    overlay_closable: bool,
    /// How far through its entrance (or exit) the drawer is, 0 to 1.
    pub(crate) visibility: f32,
    /// Set while the drawer slides out after closing; it takes no input.
    pub(crate) closing: bool,
}

impl Drawer {
    /// Creates a new Drawer.
    pub fn new(_: &mut Window, cx: &mut App) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            placement: Placement::Right,
            size: DefiniteLength::Absolute(px(350.).into()),
            selection_scope: TextSelectionScopeId::default(),
            resizable: true,
            title_bar: true,
            title: None,
            footer: None,
            style: StyleRefinement::default(),
            children: Vec::new(),
            overlay: true,
            overlay_closable: true,
            on_close: Rc::new(|_, _, _| {}),
            visibility: 1.,
            closing: false,
        }
    }

    /// Sets the title of the drawer.
    pub fn title(mut self, title: impl IntoElement) -> Self {
        self.title = Some(title.into_any_element());
        self
    }

    /// Show the standard heading and close button (the default). Set this to
    /// `false` when the content supplies its own header. Escape and backdrop
    /// dismissal still work. Wire a custom close button to [`Self::dismiss`].
    pub fn title_bar(mut self, visible: bool) -> Self {
        self.title_bar = visible;
        self
    }

    /// A click handler for a close button inside the drawer. It takes the
    /// same path as Escape, including the [`Self::on_close`] notification.
    pub fn dismiss(_: &ClickEvent, window: &mut Window, cx: &mut App) {
        window.dispatch_action(Box::new(Cancel), cx);
    }

    /// Set the footer of the drawer.
    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer = Some(footer.into_any_element());
        self
    }

    /// Sets the preferred width or height, capped at the available space.
    /// Defaults to 350px.
    pub fn size(mut self, size: impl Into<DefiniteLength>) -> Self {
        self.size = size.into();
        self
    }

    /// Sets whether the drawer is resizable, default is `true`.
    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    /// Set whether the drawer should have an overlay, default is `true`.
    pub fn overlay(mut self, overlay: bool) -> Self {
        self.overlay = overlay;
        self
    }

    /// Set whether the drawer should be closable by clicking the overlay, default is `true`.
    pub fn overlay_closable(mut self, overlay_closable: bool) -> Self {
        self.overlay_closable = overlay_closable;
        self
    }

    /// Listen to the close event of the drawer.
    pub fn on_close(
        mut self,
        on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_close = Rc::new(on_close);
        self
    }
}

impl EventEmitter<DismissEvent> for Drawer {}
impl ParentElement for Drawer {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}
impl Styled for Drawer {
    fn style(&mut self) -> &mut gpui::StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Drawer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let placement = self.placement;
        let selection_scope = self.selection_scope;
        let frame_insets = crate::window_border::window_content_insets(window);
        let safe_insets = crate::window_border::window_safe_insets(window);
        let frame_insets = Edges {
            top: frame_insets.top.max(safe_insets.top),
            right: frame_insets.right.max(safe_insets.right),
            bottom: frame_insets.bottom.max(safe_insets.bottom),
            left: frame_insets.left.max(safe_insets.left),
        };
        let size = window.viewport_size()
            - gpui::size(
                frame_insets.left + frame_insets.right,
                frame_insets.top + frame_insets.bottom,
            );
        let top = cx.theme().drawer.margin_top;
        let base_size = window.text_style().font_size;
        let rem_size = window.rem_size();
        let mut paddings = Edges::all(px(16.));
        if let Some(pl) = self.style.padding.left {
            paddings.left = pl.to_pixels(base_size, rem_size);
        }
        if let Some(pr) = self.style.padding.right {
            paddings.right = pr.to_pixels(base_size, rem_size);
        }
        if let Some(pt) = self.style.padding.top {
            paddings.top = pt.to_pixels(base_size, rem_size);
        }
        if let Some(pb) = self.style.padding.bottom {
            paddings.bottom = pb.to_pixels(base_size, rem_size);
        }

        let visibility = self.visibility.clamp(0., 1.);
        let closing = self.closing;
        let scrim = overlay_color(self.overlay, cx);
        // A leaving drawer's backdrop no longer blocks the page beneath it.
        let overlay = div()
            .when(!closing, |this| this.occlude())
            .w(size.width)
            .h(size.height)
            .bg(scrim.alpha(scrim.a * visibility));
        // Use the same visible extent for layout and motion. In particular a
        // left drawer wider than the window would hide its close button.
        let available = if placement.is_horizontal() {
            size.width
        } else {
            size.height - top
        }
        .max(px(0.));
        let extent = self
            .size
            .to_pixels(AbsoluteLength::Pixels(available), rem_size)
            .clamp(px(0.), available);
        let offset = -slide_offset(extent, visibility);

        let surface = v_flex()
            .id("drawer-content")
            .test_support()
            .absolute()
            .occlude()
            // A modal surface like the dialog's: the popover fill, no border,
            // its edge a 0.5px ring and its lift the dialog's long soft drop.
            .bg(cx.theme().popover)
            .text_color(cx.theme().popover_foreground)
            .shadow(crate::dialog::dialog_shadow(1.))
            .refine_style(&self.style)
            .map(|this| {
                // Set the size of the drawer.
                if placement.is_horizontal() {
                    this.w(extent)
                } else {
                    this.h(extent)
                }
            })
            .map(|this| match self.placement {
                Placement::Top => this.top(top).left_0().right_0(),
                Placement::Right => this.top(top).right_0().bottom_0(),
                Placement::Bottom => this.bottom_0().left_0().right_0(),
                Placement::Left => this.top(top).left_0().bottom_0(),
            })
            .when(self.title_bar, |this| {
                this.child(
                    h_flex()
                        .flex_row_dir(cx)
                        .justify_between()
                        // A 15/22 medium title, like the dialog's, on a 16px edge;
                        // the close button sits 4px nearer its edge.
                        .ps(px(16.), cx)
                        .pe(px(12.), cx)
                        .py(px(12.))
                        .w_full()
                        .text_title()
                        .child(self.title.unwrap_or(div().into_any_element()))
                        .child(
                            Button::new("close")
                                .small()
                                .ghost()
                                .icon(IconName::Close)
                                .accessibility_label("Close")
                                .on_click(Self::dismiss),
                        ),
                )
            })
            .child(
                div().flex_1().overflow_hidden().child(
                    // Body
                    v_flex()
                        .size_full()
                        .overflow_y_scrollbar()
                        .ps(paddings.left, cx)
                        .pe(paddings.right, cx)
                        .children(self.children),
                ),
            )
            .when_some(self.footer, |this, footer| {
                // Footer
                this.child(
                    h_flex()
                        .justify_between()
                        .gap_2()
                        .px(px(16.))
                        .py(px(12.))
                        .w_full()
                        .child(footer),
                )
            })
            .map(|this| match placement {
                Placement::Top => this.top(top + offset),
                Placement::Right => this.right(offset),
                Placement::Bottom => this.bottom(offset),
                Placement::Left => this.left(offset),
            })
            .when(closing, |this| {
                // Content that is leaving must not take a press or a key.
                this.capture_any_mouse_down(|_, _, cx| cx.stop_propagation())
                    .capture_any_mouse_up(|_, _, cx| cx.stop_propagation())
                    .capture_key_down(|_, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                    })
            });
        let surface = surface.text_selection_scope(selection_scope);

        if closing {
            // No focus trap, Escape or backdrop press: the drawer is already
            // closed and only finishing its slide.
            return div()
                .absolute()
                .top(frame_insets.top)
                .left(frame_insets.left)
                .w(size.width)
                .h(size.height)
                .child(overlay)
                .child(surface)
                .into_any_element();
        }

        BaseDrawer::new(cx)
            .top(frame_insets.top)
            .left(frame_insets.left)
            .w(size.width)
            .h(size.height)
            .focus_handle(self.focus_handle)
            .overlay_interactive(self.overlay)
            .overlay_closable(self.overlay && self.overlay_closable)
            .request_close(|window, cx| window.close_drawer(cx))
            .on_close(move |event, window, cx| (self.on_close)(event, window, cx))
            .overlay(overlay)
            .surface(surface)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui::test]
    fn custom_header_uses_the_whole_drawer_and_keeps_all_close_paths(
        cx: &mut gpui::TestAppContext,
    ) {
        use gpui::{AppContext as _, Modifiers, point};
        use isonomic_ui_base::test_support::find;
        use std::cell::Cell;

        cx.update(|cx| {
            crate::init(cx);
            cx.set_reduce_motion(true);
        });
        let (_, cx) = cx.add_window_view(|window, cx| {
            let view = cx.new(|_| gpui::EmptyView);
            crate::Root::new(view, window, cx)
        });

        // The default must still supply a close control, even without a title.
        cx.update(|window, cx| {
            window.open_drawer(cx, |drawer, _, _| drawer.child("Body"));
            window.draw(cx).clear(cx);
            assert!(find(window, &[], &"close".into()).is_some());
            window.close_drawer(cx);
            window.draw(cx).clear(cx);
        });

        for path in ["button", "escape", "backdrop"] {
            let calls = Rc::new(Cell::new(0));
            let count = calls.clone();
            let (button, backdrop) = cx.update(|window, cx| {
                window.open_drawer(cx, move |drawer, _, _| {
                    let count = count.clone();
                    drawer
                        .title("Unused")
                        .title_bar(false)
                        .child(
                            div().id("own-header").test_support().child(
                                Button::new("own-close")
                                    .label("Close")
                                    .on_click(Drawer::dismiss),
                            ),
                        )
                        .on_close(move |_, window, cx| {
                            assert!(!window.has_active_drawer(cx));
                            count.set(count.get() + 1);
                        })
                });
                window.draw(cx).clear(cx);
                assert!(find(window, &[], &"close".into()).is_none());
                let bounds = |id: &'static str| find(window, &[], &id.into()).unwrap().bounds();
                let surface = bounds("drawer-content");
                assert_eq!(bounds("own-header").top(), surface.top());
                (
                    bounds("own-close").center(),
                    point(surface.left() * 0.5, surface.center().y),
                )
            });
            match path {
                "button" => cx.simulate_click(button, Modifiers::default()),
                "escape" => cx.simulate_keystrokes("escape"),
                _ => cx.simulate_click(backdrop, Modifiers::default()),
            }
            cx.run_until_parked();
            assert_eq!(calls.get(), 1, "{path} should notify once");
        }
    }

    #[gpui::test]
    fn oversized_drawers_fit_each_edge_and_recover_after_resize(cx: &mut gpui::TestAppContext) {
        use gpui::{AppContext as _, size};
        use isonomic_ui_base::test_support::find;

        cx.update(|cx| {
            crate::init(cx);
            cx.set_reduce_motion(true);
        });
        let (_, cx) = cx.add_window_view(|window, cx| {
            let view = cx.new(|_| gpui::EmptyView);
            crate::Root::new(view, window, cx)
        });
        for edge in [
            Placement::Left,
            Placement::Right,
            Placement::Top,
            Placement::Bottom,
        ] {
            cx.update(|window, cx| {
                window.open_drawer_at(edge, cx, |drawer, _, _| {
                    drawer.size(px(400.)).title("Details")
                });
            });
            for side in [360., 960.] {
                cx.simulate_resize(size(px(side), px(side)));
                cx.update(|window, cx| {
                    window.draw(cx).clear(cx);
                    let bounds = |id: &'static str| find(window, &[], &id.into()).unwrap().bounds();
                    let surface = bounds("drawer-content");
                    for area in [surface, bounds("close")] {
                        assert!(area.left() >= px(0.) && area.right() <= px(side));
                        assert!(
                            area.top() >= cx.theme().drawer.margin_top && area.bottom() <= px(side)
                        );
                    }
                    let extent = if edge.is_horizontal() {
                        surface.size.width
                    } else {
                        surface.size.height
                    };
                    assert!(extent > px(0.));
                    if side == 960. {
                        assert_eq!(extent, px(400.));
                    }
                });
            }
            cx.update(|window, cx| window.close_drawer(cx));
        }
    }

    #[test]
    fn a_drawer_slides_its_whole_extent() {
        assert_eq!(slide_offset(px(350.), 0.), px(350.));
        assert_eq!(slide_offset(px(350.), 0.5), px(175.));
        assert_eq!(slide_offset(px(350.), 1.), px(0.));
        assert_eq!(slide_offset(px(350.), 1.4), px(0.));
        assert_eq!(slide_offset(px(-10.), 0.), px(0.));
    }

    #[test]
    fn rtl_mirrors_left_and_right_drawers() {
        let rtl = LayoutDirection::Rtl;
        assert_eq!(physical_placement(Placement::Right, rtl), Placement::Left);
        assert_eq!(physical_placement(Placement::Left, rtl), Placement::Right);
        assert_eq!(
            physical_placement(Placement::Bottom, rtl),
            Placement::Bottom
        );
        assert_eq!(
            physical_placement(Placement::Right, LayoutDirection::Ltr),
            Placement::Right
        );
    }
}
