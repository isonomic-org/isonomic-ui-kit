// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tips grid: a panel of short tips, each with one action.
//!
//! Taking a tip's action turns it into a done state and moves the counter in
//! the heading. Only the tips scroll; the heading and the close row stay put.

use std::{cell::Cell, rc::Rc};

use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use isonomic_ui::{
    AnyElement, App, Bounds, ElementId, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, RenderOnce, Role, ScrollHandle, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, TestSupportExt as _, Window, div, prelude::FluentBuilder as _, px,
};

use crate::common::resting_shadow;

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;

/// One tip: a title, a short explanation and one thing to do.
pub struct Tip {
    id: SharedString,
    title: SharedString,
    description: Option<AnyElement>,
    action: SharedString,
    done_label: SharedString,
    primary: bool,
    on_action: Option<Handler>,
}

impl Tip {
    /// Create a tip whose button reads "Try it".
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            description: None,
            action: "Try it".into(),
            done_label: "Done".into(),
            primary: false,
            on_action: None,
        }
    }

    /// A short explanation. It can hold more than text, such as a key cap.
    pub fn description(mut self, description: impl IntoElement) -> Self {
        self.description = Some(description.into_any_element());
        self
    }

    /// The button's text.
    pub fn action(mut self, action: impl Into<SharedString>) -> Self {
        self.action = action.into();
        self
    }

    /// The text shown once the action was taken, such as "Enabled".
    pub fn done_label(mut self, label: impl Into<SharedString>) -> Self {
        self.done_label = label.into();
        self
    }

    /// Show the action as the filled button. Use it for one tip at most.
    pub fn primary(mut self, primary: bool) -> Self {
        self.primary = primary;
        self
    }

    /// Run when the action is taken.
    pub fn on_action(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_action = Some(Rc::new(handler));
        self
    }
}

/// A card holding a grid of tips.
#[derive(IntoElement)]
pub struct TipsGrid {
    id: ElementId,
    style: StyleRefinement,
    title: SharedString,
    tips: Vec<Tip>,
    columns: u16,
    max_height: Pixels,
    close_label: SharedString,
    on_close: Option<Handler>,
}

impl TipsGrid {
    /// Create an empty panel titled "Tips" with three columns.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: "Tips".into(),
            tips: Vec::new(),
            columns: 3,
            max_height: px(420.),
            close_label: "Close".into(),
            on_close: None,
        }
    }

    /// Set the heading.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// Add one tip.
    pub fn tip(mut self, tip: Tip) -> Self {
        self.tips.push(tip);
        self
    }

    /// Add several tips.
    pub fn tips(mut self, tips: impl IntoIterator<Item = Tip>) -> Self {
        self.tips.extend(tips);
        self
    }

    /// How many tips sit side by side. Use fewer in a narrow panel.
    pub fn columns(mut self, columns: u16) -> Self {
        self.columns = columns.max(1);
        self
    }

    /// How tall the tips grow before they scroll.
    pub fn max_height(mut self, max_height: impl Into<Pixels>) -> Self {
        self.max_height = max_height.into();
        self
    }

    /// Show a close button in the last row and run this when it is pressed.
    pub fn on_close(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }

    /// The close button's text.
    pub fn close_label(mut self, label: impl Into<SharedString>) -> Self {
        self.close_label = label.into();
        self
    }
}

impl Styled for TipsGrid {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

#[derive(Default)]
struct GridState {
    done: Vec<SharedString>,
    scroll: ScrollHandle,
}

// Both bounds are in window coordinates and already include the current scroll.
fn reveal_action(scroll: &ScrollHandle, action: Bounds<Pixels>, window: &mut Window) {
    let view = scroll.bounds();
    // The focus ring extends beyond the button layout box.
    let action = action.dilate(px(3.));
    let delta = if action.top() < view.top() {
        view.top() - action.top()
    } else if action.bottom() > view.bottom() {
        view.bottom() - action.bottom()
    } else {
        return;
    };
    let mut offset = scroll.offset();
    offset.y = (offset.y + delta).clamp(-scroll.max_offset().y, px(0.));
    scroll.set_offset(offset);
    window.request_animation_frame();
}

/// A key for each tip that stays unique when two tips share an id, so marking
/// one never marks the other.
fn keys(ids: &[SharedString]) -> Vec<SharedString> {
    let mut out: Vec<SharedString> = Vec::with_capacity(ids.len());
    for (ix, id) in ids.iter().enumerate() {
        let earlier = ids[..ix].iter().filter(|other| *other == id).count();
        // Escape the separator so a literal "a#1" cannot match the second "a".
        let id = id.replace('#', "##");
        out.push(match earlier {
            0 => id.into(),
            n => format!("{id}#{n}").into(),
        });
    }
    out
}

impl RenderOnce for TipsGrid {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let line = theme.border;
        // Tiles sit on a fainter edge than the panel's rules.
        let tile_line = isonomic_ui::component::look::ink::hairline(cx);
        let success = theme.success;
        let radius = theme.radius;
        let radius_lg = theme.radius_lg;

        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| GridState::default());
        let ids: Vec<SharedString> = self.tips.iter().map(|tip| tip.id.clone()).collect();
        let keys = keys(&ids);
        let done = state.read(cx).done.clone();
        let scroll = state.read(cx).scroll.clone();
        // Only tips still in the list count.
        let done_count = keys.iter().filter(|key| done.contains(key)).count();
        let progress = SharedString::from(format!("{done_count}/{} done", self.tips.len()));
        let grid_id = self.id.clone();

        let cells = self.tips.into_iter().zip(keys).map(|(tip, key)| {
            let is_done = done.contains(&key);
            let part = |name: &str| {
                ElementId::NamedChild(grid_id.clone().into(), format!("{name}:{key}").into())
            };
            let item_id = part("item");
            let mut row = h_flex().mt_3();
            let action = if is_done {
                h_flex()
                    .id(part("done"))
                    .role(Role::Group)
                    .aria_label(format!("{}: {}", tip.title, tip.done_label))
                    .h(px(32.))
                    .gap_1p5()
                    .font_medium()
                    .text_color(success)
                    .child(Icon::new(IconName::CircleCheck).small())
                    .child(tip.done_label)
                    .into_any_element()
            } else {
                let state = state.clone();
                let focus_state = window.use_keyed_state(part("focus"), cx, |_, cx| {
                    (cx.focus_handle(), Cell::new(false))
                });
                let (focus, was_focused) = focus_state.read(cx);
                let focused = focus.is_focused(window);
                // Reveal on entry only, so manual scrolling still works while focused.
                if !was_focused.replace(focused) && focused {
                    let scroll = scroll.clone();
                    row = row.on_children_prepainted(move |bounds, window, _| {
                        if let Some(action) = bounds.first() {
                            reveal_action(&scroll, *action, window);
                        }
                    });
                }
                let on_action = tip.on_action;
                Button::new(part("action"))
                    .track_focus(focus)
                    .map(|this| {
                        if tip.primary {
                            this.primary()
                        } else {
                            this.outline()
                        }
                    })
                    .label(tip.action)
                    .on_click(move |_, window, cx| {
                        state.update(cx, |state, cx| {
                            state.done.push(key.clone());
                            cx.notify();
                        });
                        if let Some(on_action) = &on_action {
                            on_action(window, cx);
                        }
                    })
                    .into_any_element()
            };

            v_flex()
                .id(item_id)
                .role(Role::ListItem)
                .gap_0p5()
                .p_3()
                .min_w_0()
                .rounded(radius)
                .border_1()
                .border_color(tile_line)
                .child(div().font_medium().child(tip.title))
                .child(div().flex_1().text_color(quiet).children(tip.description))
                .child(row.child(action))
        });
        let cells: Vec<_> = cells.collect();

        v_flex()
            .id(self.id.clone())
            .role(Role::Region)
            .aria_label(self.title.clone())
            .w_full()
            .overflow_hidden()
            .rounded(radius_lg)
            .bg(fill)
            .text_color(ink)
            .text_body_large()
            .shadow(resting_shadow(cx))
            .child(
                h_flex()
                    .flex_none()
                    .justify_between()
                    .gap_3()
                    .h(px(50.))
                    .px_4()
                    .border_b_1()
                    .border_color(line)
                    .child(
                        div()
                            .id((self.id.clone(), "heading"))
                            .role(Role::Heading)
                            .aria_level(3)
                            .aria_label(self.title.clone())
                            .min_w_0()
                            .truncate()
                            .text_title()
                            .child(self.title),
                    )
                    .child(
                        div()
                            .flex_none()
                            .id((self.id.clone(), "progress"))
                            .role(Role::Status)
                            .aria_label(progress.clone())
                            .text_body()
                            .text_color(quiet)
                            .child(progress),
                    ),
            )
            .child(
                div()
                    .id("tips")
                    .role(Role::List)
                    .test_support()
                    .track_scroll(&scroll)
                    // Scrollable padding leaves room for the ring at both ends.
                    .p_3()
                    .max_h(self.max_height)
                    .overflow_y_scroll()
                    .child(div().grid().grid_cols(self.columns).gap_2().children(cells)),
            )
            .when_some(self.on_close, |this, on_close| {
                this.child(
                    h_flex()
                        .flex_none()
                        .justify_end()
                        .p_2()
                        .border_t_1()
                        .border_color(line)
                        .child(
                            Button::new((self.id.clone(), "close"))
                                .outline()
                                .label(self.close_label)
                                .on_click(move |_, window, cx| on_close(window, cx)),
                        ),
                )
            })
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinct_ids_are_their_own_keys() {
        let ids: Vec<SharedString> = vec!["search".into(), "digest".into()];
        assert_eq!(keys(&ids), ["search", "digest"]);
    }

    #[test]
    fn repeated_ids_get_separate_keys() {
        let ids: Vec<SharedString> = vec!["a".into(), "b".into(), "a".into(), "a".into()];
        assert_eq!(keys(&ids), ["a", "b", "a#1", "a#2"]);
    }

    #[test]
    fn literal_suffixes_do_not_alias_repeated_ids() {
        let ids: Vec<SharedString> = vec!["a".into(), "a".into(), "a#1".into()];
        assert_eq!(keys(&ids), ["a", "a#1", "a##1"]);
    }

    #[test]
    fn a_panel_always_has_a_column() {
        assert_eq!(TipsGrid::new("tips").columns(0).columns, 1);
    }
}
