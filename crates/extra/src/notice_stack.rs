// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Notice stack: announcements stacked behind each other, read one at a time.
//!
//! Only the front notice can be read and used. The next ones peek out below
//! it, and dismissing the front notice brings the next one forward.

use std::{rc::Rc, sync::Arc, time::Duration};

use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::{
    corner,
    spacing::{CHIP, INLINE, PANEL},
};
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, PressTintExt as _, Sizable as _, Size, StyledExt as _,
    ThemeStyled as _,
    button::{Button, ButtonVariants as _},
    h_flex, press_fills, v_flex,
};
use isonomic_ui::{
    Animation, AnimationExt as _, AnyElement, App, Bounds, ClickEvent, Div, ElementId, FocusHandle,
    Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, PathBuilder,
    Pixels, RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, canvas, div, point, prelude::FluentBuilder as _, px, relative,
};

use crate::common::resting_shadow;

/// How far each notice behind peeks out below the one in front of it.
const PEEK: Pixels = px(12.);
/// How many notices behind the front one are hinted at.
const MAX_BEHIND: usize = 2;
const ENTER: Duration = Duration::from_millis(260);
/// The size of the faint drawing in the front card's top right corner.
const ART_W: f32 = 180.;
const ART_H: f32 = 132.;

/// The quiet construction drawing behind the front card's corner: two rings,
/// a cross of hairlines, a diagonal and a dot where the lines meet.
fn corner_art(line: Hsla, dot: Hsla) -> AnyElement {
    // Centres and radii from the box's top right corner, in pixels.
    let ring = |right: f32, top: f32, radius: f32| {
        div()
            .absolute()
            .left(px(ART_W - right - radius))
            .top(px(top - radius))
            .size(px(radius * 2.))
            .rounded_full()
            .border_1()
            .border_color(line)
    };
    let (dot_x, dot_y) = (ART_W - 70., 59.);
    div()
        .absolute()
        .top_0()
        .right_0()
        .w(px(ART_W))
        .h(px(ART_H))
        .overflow_hidden()
        .child(ring(31., 15., 41.))
        .child(ring(29., 10., 86.))
        .child(
            canvas(
                |_, _, _| {},
                move |bounds: Bounds<isonomic_ui::Pixels>, _, window, _| {
                    let at = |x: f32, y: f32| point(bounds.left() + px(x), bounds.top() + px(y));
                    for (from, to) in [
                        ((0., dot_y), (ART_W, dot_y)),
                        ((dot_x, 0.), (dot_x, ART_H)),
                        ((ART_W - 112., 108.), (ART_W, 3.)),
                    ] {
                        let mut path = PathBuilder::stroke(px(1.));
                        path.move_to(at(from.0, from.1));
                        path.line_to(at(to.0, to.1));
                        if let Ok(path) = path.build() {
                            window.paint_path(path, line);
                        }
                    }
                },
            )
            .absolute()
            .inset_0(),
        )
        .child(
            div()
                .absolute()
                .left(px(dot_x - 3.5))
                .top(px(dot_y - 3.5))
                .size(px(7.))
                .rounded_full()
                .bg(dot),
        )
        .into_any_element()
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// One announcement.
#[derive(Clone)]
pub struct Notice {
    id: SharedString,
    badge: Option<SharedString>,
    title: SharedString,
    text: Option<SharedString>,
    action: Option<(SharedString, bool, ClickHandler)>,
}

impl Notice {
    /// Create a notice. The id tells notices apart and is passed to
    /// [`NoticeStack::on_dismiss`].
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            badge: None,
            title: title.into(),
            text: None,
            action: None,
        }
    }

    /// A small label above the title, such as "New".
    pub fn badge(mut self, badge: impl Into<SharedString>) -> Self {
        self.badge = Some(badge.into());
        self
    }

    /// A sentence or two under the title.
    pub fn text(mut self, text: impl Into<SharedString>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// The one thing to do about this notice.
    pub fn action(
        mut self,
        label: impl Into<SharedString>,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Some((label.into(), false, Rc::new(handler)));
        self
    }

    /// Like [`Self::action`], marked as leaving the application.
    pub fn external_action(
        mut self,
        label: impl Into<SharedString>,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Some((label.into(), true, Rc::new(handler)));
        self
    }
}

type DismissHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// A stack of notices that shows the first one and hints at the rest.
#[derive(IntoElement)]
pub struct NoticeStack {
    id: ElementId,
    style: StyleRefinement,
    notices: Vec<Notice>,
    on_dismiss: Option<DismissHandler>,
    expanded: bool,
}

impl NoticeStack {
    /// Create an empty stack.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            notices: Vec::new(),
            on_dismiss: None,
            expanded: false,
        }
    }

    /// Add a notice behind the ones already added.
    pub fn notice(mut self, notice: Notice) -> Self {
        self.notices.push(notice);
        self
    }

    /// Add several notices, first in front.
    pub fn notices(mut self, notices: impl IntoIterator<Item = Notice>) -> Self {
        self.notices.extend(notices);
        self
    }

    /// Start with every notice laid out in full, each with its own controls,
    /// rather than stacked behind the front one. The reader can still stack
    /// them with "Show less" or Escape.
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    /// Run after a notice was dismissed, with its id.
    ///
    /// The stack remembers what was dismissed, so a notice stays gone even if
    /// it is passed in again. Notices with new ids join the stack.
    pub fn on_dismiss(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_dismiss = Some(Rc::new(handler));
        self
    }
}

impl Styled for NoticeStack {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

#[derive(Default)]
struct StackState {
    dismissed: Vec<SharedString>,
    /// Every notice laid out in full, rather than the front one alone.
    expanded: bool,
}

/// The notices still to show, in order.
fn remaining(notices: Vec<Notice>, dismissed: &[SharedString]) -> Vec<Notice> {
    notices
        .into_iter()
        .filter(|notice| !dismissed.contains(&notice.id))
        .collect()
}

/// The spoken name of the control that lays out the notices behind.
fn show_more_words(behind: usize) -> String {
    match behind {
        1 => "Show 1 more notice".into(),
        n => format!("Show {n} more notices"),
    }
}

/// The colours a notice card is drawn with.
#[derive(Clone, Copy)]
struct Look {
    ink: Hsla,
    quiet: Hsla,
    fill: Hsla,
    pill: Hsla,
    art_line: Hsla,
    art_dot: Hsla,
    radius: Pixels,
}

/// One notice as a card: its badge and close button, title, text and action.
fn notice_card(
    stack: &ElementId,
    notice: Notice,
    with_art: bool,
    look: Look,
    dismiss_focus: &FocusHandle,
    on_dismiss: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<Div> {
    let part = |name: &str| {
        ElementId::NamedChild(
            Arc::new(stack.clone()),
            format!("{name}-{}", notice.id).into(),
        )
    };
    v_flex()
        .id(part("article"))
        .role(Role::Article)
        .aria_label(notice.title.clone())
        .relative()
        .w_full()
        .gap(INLINE)
        .pt(PANEL)
        .pb_5()
        .px_5()
        .border_1()
        .border_color(look.art_line)
        .rounded(look.radius)
        .bg(look.fill)
        .text_color(look.ink)
        .text_body()
        .shadow(resting_shadow(cx))
        .when(with_art, |this| {
            this.child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(look.radius)
                    .overflow_hidden()
                    .child(corner_art(look.art_line, look.art_dot)),
            )
        })
        .child(
            h_flex()
                .justify_between()
                .mb_2()
                .child(div().when_some(notice.badge, |this, badge| {
                    this.px(px(9.))
                        .py_0p5()
                        .rounded(corner::full(cx))
                        .bg(look.pill)
                        .text_color(look.quiet)
                        .text_status_label()
                        .child(badge.to_uppercase())
                }))
                .child(
                    Button::new(part("dismiss"))
                        .ghost()
                        .icon_size(Size::XSmall)
                        .icon(IconName::Close)
                        .accessibility_label(format!("Dismiss {}", notice.title))
                        .track_focus(dismiss_focus)
                        .on_click(on_dismiss),
                ),
        )
        .child(
            div()
                .id(part("heading"))
                .role(Role::Heading)
                .aria_level(3)
                .aria_label(notice.title.clone())
                .text_card_title()
                .child(notice.title),
        )
        .when_some(notice.text, |this, text| {
            this.child(
                div()
                    .pr_8()
                    .text_card_description()
                    .text_color(look.quiet)
                    .child(text),
            )
        })
        .when_some(notice.action, |this, (label, external, handler)| {
            this.child(
                h_flex().mt_2p5().child(
                    Button::new(part("action"))
                        .large()
                        .accessibility_label(if external {
                            format!("{label}, opens outside the app")
                        } else {
                            label.to_string()
                        })
                        .child(h_flex().gap_1().child(label).when(external, |this| {
                            this.child(Icon::new(IconName::ExternalLink).xsmall())
                        }))
                        .on_click(move |event, window, cx| handler(event, window, cx)),
                ),
            )
        })
}

impl RenderOnce for NoticeStack {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let look = Look {
            ink: theme.foreground,
            quiet: theme.muted_foreground,
            fill: theme.background,
            pill: isonomic_ui::component::look::ink::wash_strong(cx),
            art_line: theme.foreground.opacity(0.07),
            art_dot: theme.primary.opacity(0.45),
            radius: corner::outer(corner::panel(cx), CHIP),
        };
        let shadow = resting_shadow(cx);
        let animate = !cx.reduce_motion();

        let start_expanded = self.expanded;
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| StackState {
            expanded: start_expanded,
            ..StackState::default()
        });
        // One focus handle for the control that lays the notices out and the
        // one that stacks them again, so focus stays put across the switch.
        let toggle_focus = window
            .use_keyed_state(
                ElementId::NamedChild(Arc::new(self.id.clone()), "toggle-focus".into()),
                cx,
                |_, cx| cx.focus_handle().tab_index(1).tab_stop(true),
            )
            .read(cx)
            .clone();
        let (visible, expanded) = {
            let state = state.read(cx);
            (remaining(self.notices, &state.dismissed), state.expanded)
        };
        let root = div().id(self.id.clone()).w_full().max_w(px(380.));
        if visible.is_empty() {
            return root.refine_style(&self.style);
        }
        let behind = visible.len() - 1;
        let expanded = expanded && behind > 0;

        // Each card's close button, so focus can move on to the next card's
        // when one is dismissed from the keyboard.
        let dismiss_focus: Rc<Vec<FocusHandle>> = Rc::new(
            visible
                .iter()
                .map(|notice| {
                    window
                        .use_keyed_state(
                            ElementId::NamedChild(
                                Arc::new(self.id.clone()),
                                format!("dismiss-focus-{}", notice.id).into(),
                            ),
                            cx,
                            |_, cx| cx.focus_handle(),
                        )
                        .read(cx)
                        .clone()
                })
                .collect(),
        );
        let on_dismiss = self.on_dismiss;
        let dismiss = |ix: usize, id: SharedString| {
            let state = state.clone();
            let on_dismiss = on_dismiss.clone();
            let handles = dismiss_focus.clone();
            move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                let had_focus = handles[ix].is_focused(window);
                state.update(cx, |state, cx| {
                    state.dismissed.push(id.clone());
                    // With one notice left there is nothing to lay out.
                    if handles.len() <= 2 {
                        state.expanded = false;
                    }
                    cx.notify();
                });
                // The card after it, or else the one before, takes focus.
                if had_focus
                    && let Some(next) = handles
                        .get(ix + 1)
                        .or_else(|| ix.checked_sub(1).and_then(|ix| handles.get(ix)))
                {
                    window.focus(next, cx);
                }
                if let Some(on_dismiss) = &on_dismiss {
                    on_dismiss(&id, window, cx);
                }
            }
        };
        let set_expanded = |open: bool| {
            let state = state.clone();
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                state.update(cx, |state, cx| {
                    state.expanded = open;
                    cx.notify();
                })
            }
        };
        let toggle_ring = toggle_focus.is_focused(window);
        // Escape stacks the notices again; it passes on when they already are.
        let escape = {
            let state = state.clone();
            let toggle_focus = toggle_focus.clone();
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                if event.keystroke.key != "escape" || event.keystroke.modifiers.modified() {
                    return;
                }
                // Only a stack with notices behind its front one is laid out;
                // the control that lays it out again then takes focus.
                let changed = state.update(cx, |state, cx| {
                    let was = state.expanded;
                    state.expanded = false;
                    let changed = was && behind > 0;
                    if changed {
                        cx.notify();
                    }
                    changed
                });
                if changed {
                    window.focus(&toggle_focus, cx);
                    cx.stop_propagation();
                }
            }
        };
        let root = root
            .tab_group()
            .relative()
            .role(Role::Region)
            .aria_label("Notifications")
            .on_key_down(escape);

        if expanded {
            // Every notice in full, each with its own controls, and a way
            // to stack them again.
            let cards = visible.into_iter().enumerate().map(|(ix, notice)| {
                let on_dismiss = dismiss(ix, notice.id.clone());
                notice_card(
                    &self.id,
                    notice,
                    ix == 0,
                    look,
                    &dismiss_focus[ix],
                    on_dismiss,
                    cx,
                )
            });
            return root
                .child(
                    v_flex().gap_2().children(cards).child(
                        h_flex().justify_center().child(
                            div()
                                .id((self.id.clone(), "show-less"))
                                .track_focus(&toggle_focus)
                                .role(Role::Button)
                                .aria_label("Show fewer notices")
                                .aria_expanded(true)
                                .flex()
                                .items_center()
                                .gap_1()
                                .h(px(24.))
                                .px_2()
                                .rounded(look.radius)
                                .text_caption()
                                .text_color(look.quiet)
                                .cursor_pointer()
                                .press_tint(cx)
                                .when(toggle_ring, |this| this.focus_ring_style(window, cx))
                                .on_click(set_expanded(false))
                                .child(Icon::new(IconName::ChevronUp).xsmall())
                                .child("Show less"),
                        ),
                    ),
                )
                .refine_style(&self.style);
        }

        let mut visible = visible.into_iter();
        let Some(front) = visible.next() else {
            return root.refine_style(&self.style);
        };
        let behind = behind.min(MAX_BEHIND);

        // The notices behind are drawn as empty edges below the front one,
        // each a little lower and narrower, deepest first so nearer ones
        // cover it. Together they are one control that lays every notice out.
        let peek_group: SharedString = format!("notice-peek-{}", self.id).into();
        let (peek_hover, peek_held) = press_fills(look.fill, cx);
        let edges = (1..=behind).rev().map(|depth| {
            let inset = relative(0.025 * depth as f32);
            div()
                .id(("edge", depth))
                .absolute()
                .left(inset)
                .right(inset)
                .bottom(PEEK * (behind - depth) as f32)
                .h(px(40.))
                .rounded(look.radius)
                .bg(look.fill)
                .shadow(shadow.clone())
                .group_hover(peek_group.clone(), move |style| style.bg(peek_hover))
                .group_active(peek_group.clone(), move |style| style.bg(peek_held))
        });
        let peeks = (behind > 0).then(|| {
            div()
                .id((self.id.clone(), "show-more"))
                // The edges paint first. Tab reaches the front card's actions
                // before the control for the notices underneath.
                .group(peek_group.clone())
                .track_focus(&toggle_focus)
                .role(Role::Button)
                .aria_label(show_more_words(visible.len()))
                .aria_expanded(false)
                .absolute()
                .left_0()
                .right_0()
                .bottom_0()
                // Only the strip the edges show below the front card, so the
                // middle of the control is where the pointer can reach it.
                .h(PEEK * behind as f32)
                .rounded(look.radius)
                .cursor_pointer()
                .when(toggle_ring, |this| this.focus_ring_style(window, cx))
                .on_click(set_expanded(true))
                .children(edges)
        });

        let front_id = front.id.clone();
        let on_front_dismiss = dismiss(0, front.id.clone());
        // The front card takes the pointer where it covers the edges.
        let card = notice_card(
            &self.id,
            front,
            true,
            look,
            &dismiss_focus[0],
            on_front_dismiss,
            cx,
        )
        .occlude();
        // A notice that has just come to the front rises into place.
        let card = if animate {
            card.with_animation(
                ElementId::Name(front_id),
                Animation::new(ENTER),
                |this, time| {
                    let eased = 1. - (1. - time).powi(3);
                    this.opacity(0.4 + 0.6 * eased).top(px(8. * (1. - eased)))
                },
            )
            .into_any_element()
        } else {
            card.into_any_element()
        };

        root.pb(PEEK * behind as f32)
            .children(peeks)
            .child(card)
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(notices: &[Notice]) -> Vec<&str> {
        notices.iter().map(|notice| notice.id.as_ref()).collect()
    }

    #[test]
    fn dismissed_notices_stay_gone() {
        let notices = vec![
            Notice::new("a", "First"),
            Notice::new("b", "Second"),
            Notice::new("c", "Third"),
        ];
        let left = remaining(notices, &["a".into(), "c".into()]);
        assert_eq!(ids(&left), ["b"]);
    }

    #[test]
    fn the_show_more_control_counts_what_is_behind() {
        assert_eq!(show_more_words(1), "Show 1 more notice");
        assert_eq!(show_more_words(2), "Show 2 more notices");
    }

    #[test]
    fn order_is_kept() {
        let notices = vec![Notice::new("a", "First"), Notice::new("b", "Second")];
        assert_eq!(ids(&remaining(notices, &[])), ["a", "b"]);
    }
}
