// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::{
    AnyElement, App, IntoElement, ParentElement, RenderOnce, StyleRefinement, Styled, Window, div,
    px,
};
use smallvec::SmallVec;

use crate::{ActiveTheme as _, StyledExt as _, TextRole as _};

/// A small line of text over a picture, a map or a video, on a surface of its
/// own so that it reads whatever is under it.
///
/// The parent places it, and says how wide it gets with `max_w`; add
/// `truncate` to cut a long line instead of wrapping it. A press on it goes
/// to what is under it.
///
/// ```
/// # mod isonomic_ui { pub extern crate isonomic_ui_component as component; }
/// use gpui::ParentElement as _;
/// use isonomic_ui::component::overlay_caption::OverlayCaption;
///
/// let _ = OverlayCaption::new().child("Harbour, 1962");
/// ```
#[derive(IntoElement, Default)]
pub struct OverlayCaption {
    style: StyleRefinement,
    children: SmallVec<[AnyElement; 1]>,
}

impl OverlayCaption {
    /// An empty caption. Add its text with `child`.
    pub fn new() -> Self {
        Self::default()
    }
}

impl ParentElement for OverlayCaption {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for OverlayCaption {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for OverlayCaption {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .px_2()
            .py(px(2.))
            .rounded(theme.radius)
            .bg(theme.background.opacity(0.92))
            .text_color(theme.foreground)
            .text_caption()
            .children(self.children)
            .refine_style(&self.style)
    }
}
