// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::rc::Rc;

use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement, ParentElement as _, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _,
};
use isonomic_ui_base::TestSupportExt as _;
use isonomic_ui_base::{LogicalStyledExt as _, PressableExt as _};

use crate::{
    ActiveTheme as _, Icon, IconName, PressTintExt as _, h_flex, label::Label,
    setting::SettingItem, text::Text, v_flex,
};

/// What a link row does when pressed.
pub(super) type LinkHandler = Rc<dyn Fn(&mut Window, &mut App)>;

impl SettingItem {
    /// A row that leads somewhere when pressed: a sub-page, another page or a
    /// dialog. It shows the title, an optional description and a chevron at
    /// the far end, and is searched by its title, description and keywords.
    ///
    /// ```ignore
    /// SettingItem::link("Members", move |_, cx| {
    ///     selection.update(cx, |selection, cx| selection.open_sub_page("members", cx))
    /// })
    /// .description("Who can open this workspace")
    /// ```
    pub fn link<F>(title: impl Into<SharedString>, on_click: F) -> Self
    where
        F: Fn(&mut Window, &mut App) + 'static,
    {
        SettingItem::Link {
            title: title.into(),
            description: None,
            keywords: Vec::new(),
            disabled: false,
            on_click: Rc::new(on_click),
            id: None,
        }
    }

    pub(super) fn render_link(
        title: SharedString,
        description: Option<Text>,
        disabled: bool,
        on_click: LinkHandler,
        id: Option<gpui::ElementId>,
        cx: &mut App,
    ) -> AnyElement {
        let ring = cx.theme().ring;
        let rtl = isonomic_ui_base::LayoutDirection::global(cx).is_rtl();
        h_flex()
            .id(id.unwrap_or_else(|| "link".into()))
            .test_support()
            .debug_selector(|| "settings-link".into())
            .w_full()
            .flex_row_dir(cx)
            .justify_between()
            .items_center()
            .gap_3()
            .rounded(cx.theme().radius)
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        Label::new(title.clone())
                            .text_sm()
                            .when(disabled, |this| this.opacity(0.5)),
                    )
                    .when_some(description, |this, description| {
                        this.child(
                            div()
                                .w_full()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(description),
                        )
                    }),
            )
            .child(
                Icon::new(if rtl {
                    IconName::ChevronLeft
                } else {
                    IconName::ChevronRight
                })
                .size_4()
                .flex_shrink_0()
                .text_color(cx.theme().muted_foreground)
                .when(disabled, |this| this.opacity(0.5)),
            )
            .when(!disabled, |this| {
                this.pressable(true)
                    .press_tint(cx)
                    .role(Role::Link)
                    .aria_label(title)
                    .tab_index(0)
                    .focus_visible(move |style| style.border_1().border_color(ring))
                    .on_click(move |_, window, cx| on_click(window, cx))
            })
            .into_any_element()
    }
}
