// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Verification code field: boxes for a one-time code, one digit each, that fill as you type or paste and report the code when every box is full.
//!
//! Typing a digit fills the next box, Backspace empties the last one, and
//! pasting drops in every digit from the clipboard, ignoring spaces and
//! dashes. Boxes can be split into groups, such as 3 and 3. While the owner
//! checks the code the boxes lock; a wrong code shows its message and the
//! boxes clear for another go. A resend link counts down before it opens.
//!
//! With a [`heading`](VerificationCodeField::heading) the field is a whole
//! card: an icon, the heading, who the code went to, the boxes, the resend
//! line and an optional footer.

use std::time::Duration;

use crate::common::{ease_out, readable};
use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, ThemeStyled as _, h_flex, look,
    v_flex,
};
use isonomic_ui::{
    Animation, AnimationExt as _, App, Context, EventEmitter, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, MouseUpEvent,
    ParentElement as _, Render, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, container_query, div, prelude::FluentBuilder as _, px,
};

const CELL_MAX: f32 = 48.;
const CELL_HEIGHT: f32 = 1.18;

struct Slots {
    cell: f32,
    gap: f32,
    separator: f32,
    count: usize,
    breaks: usize,
}

impl Slots {
    fn width(&self) -> f32 {
        self.cell * self.count as f32
            + self.gap * (self.count + self.breaks - 1) as f32
            + self.separator * self.breaks as f32
    }
}

fn slot_layout(width: f32, count: usize, breaks: usize) -> Slots {
    let narrow = width <= 360.;
    let mut slots = Slots {
        cell: 0.,
        gap: if narrow { 6. } else { 8. },
        separator: if narrow { 8. } else { 10. },
        count,
        breaks,
    };
    // Budget a separator and its outer gap for each group boundary.
    // Shrink the spaces too when accommodating a long code on a narrow card.
    let spaces = slots.width();
    if spaces > width * 0.4 {
        let scale = width * 0.4 / spaces;
        slots.gap *= scale;
        slots.separator *= scale;
    }
    // Snap a single advance so all cells stay the same width on fractional layouts.
    slots.cell = ((width - slots.width()) / count as f32)
        .clamp(0., CELL_MAX)
        .floor();
    slots
}

/// The code after `incoming` is typed or pasted: digits only, at most `len` of them.
pub fn accept_digits(current: &str, incoming: &str, len: usize) -> String {
    current
        .chars()
        .chain(incoming.chars())
        .filter(|c| c.is_ascii_digit())
        .take(len)
        .collect()
}

/// The resend link's words for `seconds` left.
pub fn resend_label(seconds: u32) -> String {
    if seconds == 0 {
        "Resend code".into()
    } else {
        format!("Resend in {}:{:02}", seconds / 60, seconds % 60)
    }
}

/// What the field reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodeEvent {
    /// Every box is full.
    Complete(String),
    /// The resend link was clicked.
    Resend,
}

/// Boxes for a one-time code.
pub struct VerificationCodeField {
    focus: FocusHandle,
    resend_focus: FocusHandle,
    /// Whether the pointer is held down on the boxes: the box the next digit
    /// goes in then darkens, wherever on the row the press landed.
    held: bool,
    code: String,
    len: usize,
    groups: Vec<usize>,
    checking: bool,
    error: Option<SharedString>,
    resend_in: Option<u32>,
    heading: Option<SharedString>,
    sent_to: Option<SharedString>,
    icon: Icon,
    footer: Option<SharedString>,
}

impl EventEmitter<CodeEvent> for VerificationCodeField {}

impl Focusable for VerificationCodeField {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl VerificationCodeField {
    /// Create boxes for a code of `len` digits.
    pub fn new(len: usize, cx: &mut Context<Self>) -> Self {
        let len = len.max(1);
        Self {
            focus: cx.focus_handle().tab_stop(true),
            resend_focus: cx.focus_handle().tab_stop(true),
            held: false,
            code: String::new(),
            len,
            groups: vec![len],
            checking: false,
            error: None,
            resend_in: None,
            heading: None,
            sent_to: None,
            icon: Icon::new(CatalogIcon::Email),
            footer: None,
        }
    }

    /// Split the boxes into groups, such as `[3, 3]`.
    pub fn groups(mut self, groups: Vec<usize>) -> Self {
        if groups.iter().sum::<usize>() == self.len {
            self.groups = groups;
        }
        self
    }

    /// Show the field as a card under this heading, such as "Check your
    /// email".
    pub fn heading(mut self, heading: impl Into<SharedString>) -> Self {
        self.heading = Some(heading.into());
        self
    }

    /// Say where the code went, under the card's heading.
    pub fn sent_to(mut self, address: impl Into<SharedString>) -> Self {
        self.sent_to = Some(address.into());
        self
    }

    /// The card's icon: an envelope unless set.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = icon.into();
        self
    }

    /// A quiet line along the bottom of the card.
    pub fn footer(mut self, footer: impl Into<SharedString>) -> Self {
        self.footer = Some(footer.into());
        self
    }

    /// The digits typed so far.
    pub fn code(&self) -> &str {
        &self.code
    }

    /// Fill the boxes, as from a link in the message. Anything but digits is
    /// dropped, and nothing is reported.
    pub fn set_code(&mut self, code: &str, cx: &mut Context<Self>) {
        self.code = accept_digits("", code, self.len);
        self.error = None;
        cx.notify();
    }

    /// Lock the boxes while the code is checked.
    pub fn set_checking(&mut self, checking: bool, cx: &mut Context<Self>) {
        self.checking = checking;
        cx.notify();
    }

    /// Show why the code was refused and clear the boxes, or clear the message.
    pub fn set_error(&mut self, error: Option<SharedString>, cx: &mut Context<Self>) {
        if error.is_some() {
            self.code.clear();
        }
        self.error = error;
        self.checking = false;
        cx.notify();
    }

    /// Show the resend link, counting down from `seconds`. `None` hides it.
    pub fn set_resend_in(&mut self, seconds: Option<u32>, cx: &mut Context<Self>) {
        self.resend_in = seconds;
        cx.notify();
    }

    fn take(&mut self, incoming: &str, cx: &mut Context<Self>) {
        let next = accept_digits(&self.code, incoming, self.len);
        if next == self.code {
            return;
        }
        self.code = next;
        self.error = None;
        if self.code.len() == self.len {
            cx.emit(CodeEvent::Complete(self.code.clone()));
        }
        cx.notify();
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.checking {
            return;
        }
        let keys = &event.keystroke;
        if (keys.modifiers.platform || keys.modifiers.control) && keys.key == "v" {
            if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                self.take(&text, cx);
            }
            cx.stop_propagation();
            return;
        }
        match keys.key.as_str() {
            "backspace" => {
                self.code.pop();
                self.error = None;
                cx.notify();
                cx.stop_propagation();
            }
            "escape" => {
                if !self.code.is_empty() || self.error.is_some() {
                    self.code.clear();
                    self.error = None;
                    cx.notify();
                    cx.stop_propagation();
                }
            }
            _ => {
                if let Some(ch) = keys.key_char.as_deref() {
                    self.take(ch, cx);
                }
            }
        }
    }
}

impl VerificationCodeField {
    fn let_go(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.held {
            self.held = false;
            cx.notify();
        }
    }
}

impl Render for VerificationCodeField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (hover, on_hover) = look::tracked_hover(
            ("code-boxes-hover", cx.entity_id()),
            !self.checking,
            window,
            cx,
        );
        let theme = cx.theme();
        let line = theme.border;
        let ink = theme.foreground;
        let radius_lg = theme.radius_lg;
        let danger = readable(theme.danger, theme.background, cx);
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let (_, held) = isonomic_ui::component::press_fills(fill, cx);
        let link = theme.link;
        let radius = theme.radius;
        let focused = self.focus.is_focused(window);
        let digits: Vec<char> = self.code.chars().collect();
        let active = digits.len().min(self.len - 1);
        let error = self.error.clone();

        let carded = self.heading.is_some();
        let checking = self.checking;
        let invalid = error.is_some();
        // Keep the cell and its edge opaque while dimming the digits.
        let checking_ink = readable(ink.opacity(0.6), fill, cx);

        let row = h_flex()
            .id("code-boxes")
            .test_support()
            .track_focus(&self.focus)
            .cursor_text()
            .on_hover(on_hover)
            .role(Role::TextInput)
            .a11y_synthetic_children(move |tree| {
                let node = tree.parent_node();
                if checking {
                    node.set_read_only();
                    node.set_busy();
                }
                if invalid {
                    node.set_invalid(isonomic_ui::accesskit::Invalid::True);
                }
            })
            .aria_label(format!(
                "Verification code, {} of {} digits",
                digits.len(),
                self.len
            ))
            // Focus comes with the press, as in a text field, so the
            // box the next digit goes in lights up at once.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    window.focus(&this.focus, cx);
                    this.held = true;
                    cx.notify();
                }),
            )
            .capture_any_mouse_up(cx.listener(Self::let_go))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::let_go))
            .on_key_down(cx.listener(Self::key_down));
        let groups = self.groups.clone();
        let len = self.len;
        let pressed = self.held && !checking;
        let animate = !cx.reduce_motion();
        let separators = groups.len().saturating_sub(1);
        let aspect = slot_layout(f32::INFINITY, len, separators).width() / (CELL_MAX * CELL_HEIGHT);
        // Reserve the strip in the normal layout. Pick its gaps, separators
        // and cell sizes from the same frame's actual width, including resize.
        let slots = container_query(move |size, window, cx| {
            let layout = slot_layout(f32::from(size.width), len, separators);
            let side = px(layout.cell);
            let mut start = 0;
            let mut row = row.gap(px(layout.gap)).w(px(layout.width()));
            for (g, count) in groups.into_iter().enumerate() {
                if g > 0 {
                    row = row.child(
                        div()
                            .w(px(layout.separator))
                            .h(px(2.))
                            .flex_none()
                            .rounded_full_style(cx)
                            .bg(line),
                    );
                }
                for ix in start..start + count {
                    let here = focused && !checking && ix == active;
                    let digit = digits.get(ix).copied();
                    let cell = div()
                        .id(("code-box", ix))
                        .w(side)
                        .h(side * CELL_HEIGHT)
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(corner::xl(cx) * (layout.cell / CELL_MAX * 0.96))
                        .shadow(look::surface::field_for(hover, here, invalid, false, cx))
                        .bg(if pressed && ix == active { held } else { fill })
                        .when(!checking, |this| this.active(move |this| this.bg(held)))
                        .when(focused && ix == active, |this| {
                            this.focus_ring_style(window, cx)
                        })
                        .text_code_digit(side, 1.)
                        .when(checking, |this| this.text_color(checking_ink));
                    let cell = if let Some(digit) = digit {
                        let label = div().relative().child(digit.to_string());
                        if animate {
                            let ease = ease_out();
                            cell.child(label.with_animation(
                                ("digit-in", ix),
                                Animation::new(Duration::from_millis(280)),
                                move |label, time| {
                                    let t = ease.sample(time);
                                    label
                                        .opacity(t)
                                        .top(px(4. * (1. - t)))
                                        .text_code_digit(side, 0.7 + 0.3 * t)
                                },
                            ))
                        } else {
                            cell.child(label)
                        }
                    } else if here {
                        let caret = div()
                            .w(px(1.5))
                            .h(side * (CELL_HEIGHT * 0.4))
                            .rounded_full_style(cx)
                            .bg(if invalid { danger } else { ink });
                        if animate {
                            cell.child(caret.with_animation(
                                ("caret", ix),
                                Animation::new(Duration::from_millis(1100)).repeat(),
                                |caret, time| {
                                    caret.opacity(0.5 + 0.5 * (time * std::f32::consts::TAU).cos())
                                },
                            ))
                        } else {
                            cell.child(caret)
                        }
                    } else {
                        cell
                    };
                    row = row.child(cell);
                }
                start += count;
            }
            h_flex()
                .w_full()
                .when(carded, |this| this.justify_center())
                .child(row)
        });
        // Reserve height independently of the query. Applying the height cap
        // directly to an aspect-ratio query also shrinks its measured width.
        let strip = div()
            .relative()
            .w_full()
            .flex_none()
            .child(
                div()
                    .w_full()
                    .aspect_ratio(aspect)
                    .max_h(px(CELL_MAX * CELL_HEIGHT)),
            )
            .child(div().absolute().inset_0().child(slots));

        let resend = self.resend_in.map(|seconds| {
            let label = resend_label(seconds);
            if seconds == 0 && !checking {
                // Tab reaches the link and Enter or Space sends a new code,
                // so a sign-in can be finished without a pointer.
                div()
                    .id("resend")
                    .test_support()
                    .track_focus(&self.resend_focus)
                    .tab_stop(true)
                    .role(Role::Link)
                    .aria_label(label.clone())
                    .text_body()
                    .text_color(link)
                    .cursor_pointer()
                    .rounded(radius * 0.5)
                    .hover(|this| this.underline())
                    .active(|this| this.opacity(0.7))
                    .when(self.resend_focus.is_focused(window), |this| {
                        this.focus_ring_style(window, cx)
                    })
                    .child(label)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.code.clear();
                        // The link turns into a countdown, so keep focus on
                        // the boxes, where the new code is typed next.
                        window.focus(&this.focus, cx);
                        cx.emit(CodeEvent::Resend);
                        cx.notify();
                    }))
                    .into_any_element()
            } else {
                div()
                    .text_body()
                    .text_color(if carded { ink } else { quiet })
                    .child(label)
                    .into_any_element()
            }
        });

        let field = v_flex()
            .w_full()
            .gap_2()
            .when(carded, |this| this.items_center().gap(px(14.)))
            .child(strip)
            .when(self.checking, |this| {
                this.child(
                    div()
                        .id("checking-status")
                        .role(Role::Status)
                        .aria_label("Checking")
                        .a11y_synthetic_children(|tree| {
                            tree.parent_node()
                                .set_live(isonomic_ui::accesskit::Live::Polite)
                        })
                        .text_body()
                        .text_color(quiet)
                        .child("Checking\u{2026}"),
                )
            })
            .when_some(error, |this, error| {
                this.child(
                    h_flex()
                        .id("verification-error")
                        .role(Role::Alert)
                        .aria_label(error.clone())
                        .a11y_synthetic_children(|tree| {
                            tree.parent_node()
                                .set_live(isonomic_ui::accesskit::Live::Assertive)
                        })
                        .w_full()
                        .min_w_0()
                        .when(carded, |this| this.justify_center())
                        .gap_1()
                        .text_body()
                        .text_color(danger)
                        .child(Icon::new(IconName::CircleAlert).xsmall().flex_none())
                        .child(div().min_w_0().child(error)),
                )
            })
            .children(resend.map(|resend| {
                if carded {
                    h_flex()
                        .max_w_full()
                        .flex_wrap()
                        .justify_center()
                        .gap_1p5()
                        .text_body()
                        .text_color(quiet)
                        .child("Didn\u{2019}t get a code?")
                        .child(resend)
                        .into_any_element()
                } else {
                    resend
                }
            }));

        let Some(heading) = self.heading.clone() else {
            return field.into_any_element();
        };
        v_flex()
            .id("code-card")
            .w_full()
            .max_w(px(400.))
            .rounded(radius_lg)
            .bg(fill)
            .text_color(ink)
            .shadow(look::surface::resting(cx))
            .child(
                v_flex()
                    .items_center()
                    .gap_5()
                    .px_6()
                    .py_7()
                    .child(
                        v_flex()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .size(px(40.))
                                    .mb_2()
                                    .rounded(radius_lg)
                                    .bg(fill)
                                    .shadow(look::surface::resting(cx))
                                    .child(
                                        self.icon
                                            .clone()
                                            .size(px(18.))
                                            .text_color(look::ink::icon(cx)),
                                    ),
                            )
                            .child(div().text_title().child(heading))
                            .children(self.sent_to.clone().map(|address| {
                                h_flex()
                                    .flex_wrap()
                                    .justify_center()
                                    .gap_x_1()
                                    .text_body_large()
                                    .text_color(quiet)
                                    .child("We sent a code to")
                                    .child(div().font_medium().text_color(ink).child(address))
                            })),
                    )
                    .child(field),
            )
            .children(self.footer.clone().map(|footer| {
                div()
                    .flex()
                    .justify_center()
                    .px_4()
                    .py_2p5()
                    .border_t_1()
                    .border_color(look::ink::hairline(cx))
                    .text_body()
                    .text_color(quiet)
                    .child(footer)
            }))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_share_the_available_width_across_groups() {
        let phone = slot_layout(280., 6, 1);
        assert_eq!(phone.width(), 278.);
        assert_eq!(phone.cell, 39.);
        assert_eq!(slot_layout(352., 6, 1).width(), 332.);
        assert_eq!(slot_layout(328., 4, 0).width(), 210.);
        assert_eq!(slot_layout(400., 4, 0).width(), 216.);
        assert!(slot_layout(180., 12, 3).width() <= 180.01);
    }

    #[test]
    fn digits_fill_and_resend_counts_down() {
        assert_eq!(accept_digits("", "12 3-456", 6), "123456");
        assert_eq!(accept_digits("12", "34567890", 6), "123456");
        assert_eq!(accept_digits("12", "a", 6), "12");
        assert_eq!(resend_label(84), "Resend in 1:24");
        assert_eq!(resend_label(5), "Resend in 0:05");
        assert_eq!(resend_label(0), "Resend code");
    }
}
