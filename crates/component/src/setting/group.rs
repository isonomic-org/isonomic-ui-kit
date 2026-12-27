// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, FontWeight, IntoElement, ParentElement as _, Pixels, SharedString,
    StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _, px,
};

use crate::{
    ActiveTheme, ElementExt as _, StyledExt,
    group_box::{GroupBox, GroupBoxVariant, GroupBoxVariants},
    label::Label,
    look::TextRole as _,
    setting::{RenderOptions, SettingItem},
    v_flex,
};

/// The least height of a settings row: one line of title, or a title and a
/// line of description, stands this tall.
pub const SETTING_ROW_HEIGHT: Pixels = px(60.);

/// Called with a row's bounds when it is laid out.
pub(super) type OnRowLayout = Box<dyn FnOnce(Bounds<Pixels>, &mut Window, &mut App)>;

/// A setting group that can contain multiple setting items.
#[derive(Clone)]
pub struct SettingGroup {
    style: StyleRefinement,
    footer: Option<Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>>,
    variant: Option<GroupBoxVariant>,

    pub(super) title: Option<SharedString>,
    pub(super) description: Option<SharedString>,
    pub(super) items: Vec<SettingItem>,
    pub(super) tab: usize,
}

impl Styled for SettingGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl SettingGroup {
    /// Create a new setting group.
    pub fn new() -> Self {
        Self {
            style: StyleRefinement::default(),
            footer: None,
            variant: None,
            title: None,
            description: None,
            items: Vec::new(),
            tab: 0,
        }
    }

    /// Set the label of the setting group, default is None.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Set the description of the setting group, default is None.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Set the variant of the group surface, overriding the variant set via
    /// `Settings::with_group_variant` for this group, default is None (use the
    /// settings-level variant).
    ///
    /// For example, `GroupBoxVariant::Normal` presents the items directly,
    /// without the card surface a global `Outline` or `Fill` default draws
    /// around the group.
    pub fn variant(mut self, variant: GroupBoxVariant) -> Self {
        self.variant = Some(variant);
        self
    }

    /// Render supporting content below, and outside, the group's surface.
    ///
    /// The footer aligns with the group title and renders as small muted text,
    /// like a description. It scrolls with the group and follows its search
    /// visibility; it does not add an independently searchable item or a
    /// sidebar entry, and a group needs at least one item to be shown.
    pub fn footer<F, E>(mut self, footer: F) -> Self
    where
        E: IntoElement,
        F: Fn(&mut Window, &mut App) -> E + 'static,
    {
        self.footer = Some(Rc::new(move |window, cx| {
            footer(window, cx).into_any_element()
        }));
        self
    }

    /// Put the group on the tab at `tab_ix` of a page split by
    /// [`super::SettingPage::tabs`], default is the first tab.
    pub fn tab(mut self, tab_ix: usize) -> Self {
        self.tab = tab_ix;
        self
    }

    /// Add a setting item to the group.
    pub fn item(mut self, item: SettingItem) -> Self {
        self.items.push(item);
        self
    }

    /// Add multiple setting items to the group.
    pub fn items<I>(mut self, items: I) -> Self
    where
        I: IntoIterator<Item = SettingItem>,
    {
        self.items.extend(items);
        self
    }

    /// Return true if any of the setting items in the group match the given query.
    pub(super) fn is_match(&self, query: &str, cx: &App) -> bool {
        self.items.iter().any(|item| item.is_match(query, cx))
    }

    pub(super) fn is_resettable(&self, query: &str, cx: &App) -> bool {
        self.items
            .iter()
            .any(|item| item.is_match(query, cx) && item.is_resettable(cx))
    }

    pub(super) fn render(
        self,
        query: &str,
        options: &RenderOptions,
        mut on_layout: Option<(usize, OnRowLayout)>,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let variant = self.variant.unwrap_or(options.group_variant());
        // Fill and Outline draw a surface the rows sit on.
        let card = variant != GroupBoxVariant::Normal;
        GroupBox::new()
            .id(SharedString::from(format!("group-{}", options.group_ix())))
            .with_variant(variant)
            .when_some(self.title.clone(), |this, title| {
                // The heading leads in the strong ink at 14/20 semibold; its
                // description sits under it in the regular muted ink.
                this.title(
                    v_flex()
                        .gap_0p5()
                        .child(
                            div()
                                .text_size(px(14.))
                                .line_height(px(20.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(crate::look::ink::strong(cx))
                                .child(title),
                        )
                        .when_some(self.description.clone(), |this, description| {
                            this.child(
                                Label::new(description)
                                    .text_body()
                                    .font_weight(FontWeight::NORMAL)
                                    .text_color(cx.theme().muted_foreground),
                            )
                        }),
                )
            })
            // A card sits 12 px under its heading.
            .map(|this| if card { this.gap_3() } else { this.gap_4() })
            // Rows stand 60 px tall with no rule between them; on a card they
            // fill it edge to edge, 16 px in at the start and 12 px at the end.
            .content_style({
                let rows = StyleRefinement::default().gap_0();
                if card { rows.p_0() } else { rows }
            })
            .children({
                let rows = self
                    .items
                    .iter()
                    .enumerate()
                    .filter(|(_, item)| item.is_match(&query, cx))
                    .collect::<Vec<_>>();
                rows.into_iter()
                    .map(|(item_ix, item)| {
                        let row = item
                            .clone()
                            .render_item(&options.with_item_ix(item_ix), window, cx)
                            .flex()
                            .items_center()
                            .min_h(SETTING_ROW_HEIGHT)
                            .py_2()
                            .when(card, |row| row.pl_4().pr_3());
                        let on_layout = on_layout.take_if(|(ix, _)| *ix == item_ix);
                        row.when_some(on_layout, |row, (_, on_layout)| row.on_prepaint(on_layout))
                    })
                    .collect::<Vec<_>>()
            })
            .when_some(self.footer, |this, footer| this.footer(footer(window, cx)))
            .refine_style(&self.style)
    }

    pub(crate) fn reset(&self, query: &str, window: &mut Window, cx: &mut App) {
        for item in &self.items {
            if item.is_match(query, cx) {
                item.reset(window, cx);
            }
        }
    }
}
