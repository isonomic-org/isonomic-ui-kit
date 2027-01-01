// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A heading at the start of a page's content, with optional actions and filters.

use gpui::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement, ParentElement, RenderOnce,
    Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _,
};
use isonomic_ui_base::{LogicalStyledExt as _, TestSupportExt as _};

use crate::{ActiveTheme as _, StyledExt as _, TextRole as _, h_flex, v_flex};

/// A page title and trailing action. Children form a separate row below
/// the title, for example a search field and a sort button.
///
/// The heading scrolls with its page. For persistent window navigation,
/// see [`AppBar`](crate::app_bar::AppBar).
///
/// ```
/// use gpui::ParentElement as _;
/// use isonomic_ui_component::{button::Button, page_heading::PageHeading};
///
/// let heading = PageHeading::new("projects-heading", "Projects")
///     .trailing(Button::new("add").label("New project"))
///     .child(Button::new("sort").label("Sort"));
/// ```
#[derive(IntoElement)]
pub struct PageHeading {
    id: ElementId,
    title: SharedString,
    level: usize,
    trailing: Option<AnyElement>,
    controls: Vec<AnyElement>,
    style: StyleRefinement,
}

impl PageHeading {
    /// Name the page. The full title stays available to assistive technology
    /// when the visible title is shortened to make room for the action.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            level: 1,
            trailing: None,
            controls: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Set the semantic heading level. The default is 1.
    pub fn heading_level(mut self, level: usize) -> Self {
        self.level = level.max(1);
        self
    }

    /// Place an action or group of actions at the end of the title row.
    pub fn trailing(mut self, element: impl IntoElement) -> Self {
        self.trailing = Some(element.into_any_element());
        self
    }
}

impl ParentElement for PageHeading {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.controls.extend(elements);
    }
}

impl Styled for PageHeading {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for PageHeading {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let spacing = cx.theme().spacing_tokens();
        let title = div()
            .id("title")
            .test_support()
            .role(Role::Heading)
            .aria_level(self.level)
            .aria_label(self.title.clone())
            .flex_1()
            .min_w_0()
            .text_heading()
            .text_start(cx)
            .text_color(cx.theme().foreground)
            .truncate()
            .child(self.title);

        v_flex()
            .id(self.id)
            .test_support()
            .w_full()
            .min_w_0()
            .flex_none()
            .pt(spacing.xl)
            .px(spacing.xl)
            .gap(spacing.lg)
            .refine_style(&self.style)
            .child(
                h_flex()
                    .flex_row_dir(cx)
                    .gap(spacing.md)
                    .child(title)
                    .when_some(self.trailing, |row, action| {
                        row.child(div().flex_none().child(action))
                    }),
            )
            .when(!self.controls.is_empty(), |this| {
                this.child(
                    h_flex()
                        .flex_row_dir(cx)
                        .justify_flex_start()
                        .flex_wrap()
                        .gap(spacing.sm)
                        .children(self.controls),
                )
            })
    }
}

#[cfg(all(test, feature = "test-support"))]
mod tests {
    use super::*;
    use gpui::{Context, Render, TestAppContext, px};
    use isonomic_ui_base::{LayoutDirection, test_support::find};

    const TITLE: &str = "A page title long enough to compete with its action";

    struct Page(bool);

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let control = |id: &'static str| div().id(id).test_support().w(px(72.)).h(px(28.));
            div()
                .w(px(300.))
                .child(PageHeading::new("heading", TITLE).when(self.0, |heading| {
                    heading
                        .trailing(control("action"))
                        .child(control("search"))
                        .child(control("sort"))
                }))
        }
    }

    #[gpui::test]
    fn action_and_filters_follow_the_reading_direction(cx: &mut TestAppContext) {
        cx.update(crate::init);
        for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
            cx.update(|cx| direction.set_global(cx));
            let (_, cx) = cx.add_window_view(|_, _| Page(true));
            cx.update(|window, cx| {
                window.draw(cx).clear(cx);
                let item = |id: &'static str| find(window, &[], &id.into()).unwrap();
                let heading = item("heading").bounds();
                let title = item("title");
                assert_eq!(title.role(), Some(Role::Heading));
                assert_eq!(title.label(), Some(TITLE));
                let title = title.bounds();
                let action = item("action").bounds();
                let search = item("search").bounds();
                let sort = item("sort").bounds();
                assert_eq!(title.top(), heading.top() + px(24.));
                assert_eq!(title.size.height, px(32.));
                assert_eq!(action.center().y, title.center().y);
                assert_eq!(search.top(), title.bottom() + px(16.));
                assert_eq!(search.top(), sort.top());
                if direction.is_rtl() {
                    assert_eq!(action.left(), heading.left() + px(24.));
                    assert_eq!(title.left(), action.right() + px(12.));
                    assert_eq!(search.right(), title.right());
                    assert_eq!(sort.right() + px(8.), search.left());
                } else {
                    assert_eq!(action.right(), heading.right() - px(24.));
                    assert_eq!(title.right() + px(12.), action.left());
                    assert_eq!(search.left(), title.left());
                    assert_eq!(search.right() + px(8.), sort.left());
                }
            });
        }
    }

    #[gpui::test]
    fn title_alone_leaves_no_empty_row(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let (_, cx) = cx.add_window_view(|_, _| Page(false));
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let heading = find(window, &[], &"heading".into()).unwrap().bounds();
            let title = find(window, &[], &"title".into()).unwrap().bounds();
            assert_eq!(title.bottom(), heading.bottom());
            assert_eq!(title.size.width, heading.size.width - px(48.));
        });
    }
}
