// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sheet a desktop window's content sits on, under its top bar.

use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement, ParentElement, Pixels, RenderOnce,
    StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _, px,
};
use smallvec::SmallVec;

use crate::{ActiveTheme as _, StyledExt as _};

/// How far the panel sits in from the window's edges.
pub const CONTENT_PANEL_INSET: Pixels = px(8.);
/// The panel's corner radius.
pub const CONTENT_PANEL_RADIUS: Pixels = px(12.);

/// The white sheet under a desktop window's top bar: inset 8 px from the
/// window's sides and foot over the window's grey, with a 1 px border and
/// radius 12. It clips what it holds to its corners.
///
/// Put it after a [`crate::TitleBar`] in a column that fills the window.
#[derive(IntoElement)]
pub struct ContentPanel {
    style: StyleRefinement,
    children: SmallVec<[AnyElement; 1]>,
    top_inset: bool,
}

impl ContentPanel {
    /// An empty panel.
    pub fn new() -> Self {
        Self {
            style: StyleRefinement::default(),
            children: SmallVec::new(),
            top_inset: false,
        }
    }

    /// Keep the 8 px inset at the top too, for a panel with no bar above it;
    /// default is false, so it starts right under the bar.
    pub fn top_inset(mut self, inset: bool) -> Self {
        self.top_inset = inset;
        self
    }
}

impl Default for ContentPanel {
    fn default() -> Self {
        Self::new()
    }
}

impl ParentElement for ContentPanel {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for ContentPanel {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ContentPanel {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .px(CONTENT_PANEL_INSET)
            .pb(CONTENT_PANEL_INSET)
            .when(self.top_inset, |this| this.pt(CONTENT_PANEL_INSET))
            .bg(theme.title_bar)
            .child(
                div()
                    .debug_selector(|| "content-panel".into())
                    .size_full()
                    .overflow_hidden()
                    .bg(theme.background)
                    .border_1()
                    .border_color(theme.border)
                    .rounded(CONTENT_PANEL_RADIUS)
                    .refine_style(&self.style)
                    .children(self.children),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Context, Render, TestAppContext, VisualTestContext, size};

    struct Host;

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            crate::v_flex()
                .size_full()
                .child(div().h(px(40.)))
                .child(ContentPanel::new().child(div().id("inside").size_full()))
        }
    }

    #[gpui::test]
    fn the_panel_sits_inset_under_the_bar(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (_, cx) = cx.add_window_view(|_, _| Host);
        let cx: &mut VisualTestContext = cx;
        cx.simulate_resize(size(px(800.), px(600.)));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let panel = cx
            .debug_bounds("content-panel")
            .expect("the panel is drawn");
        assert_eq!(panel.left(), px(8.));
        assert_eq!(panel.right(), px(800. - 8.));
        assert_eq!(panel.top(), px(40.));
        assert_eq!(panel.bottom(), px(600. - 8.));
    }
}
