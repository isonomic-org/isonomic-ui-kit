// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::{
    AnyElement, App, ElementId, Entity, Focusable, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, Pixels, RenderOnce, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder, px,
};

use super::input::input_style;
use super::state::sync_focused_input_registry;
use crate::StyleSized as _;
use crate::{ActiveTheme, Disableable, Icon, IconName, Sizable, Size, h_flex, v_flex};
use isonomic_ui_base::OtpInput as BaseOtpInput;
pub use isonomic_ui_base::{OtpEvent, OtpState};

/// A One Time Password (OTP) input element.
///
/// This can accept a fixed length number and can be masked.
///
/// Use case example:
///
/// - SMS OTP
/// - Authenticator OTP
#[derive(IntoElement)]
pub struct OtpInput {
    state: Entity<OtpState>,
    number_of_groups: usize,
    size: Size,
    focus_ring_enabled: bool,
    disabled: bool,
    accessibility_label: Option<SharedString>,
}

impl OtpInput {
    /// Create a new [`OtpInput`] element bind to the [`OtpState`].
    pub fn new(state: &Entity<OtpState>) -> Self {
        Self {
            state: state.clone(),
            number_of_groups: 2,
            size: Size::Medium,
            focus_ring_enabled: true,
            disabled: false,
            accessibility_label: None,
        }
    }

    /// Names the code field for assistive technology, e.g. "Verification
    /// code". Inside a form field with a text label the field's label is the
    /// default.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Set number of groups in the OTP Input.
    pub fn groups(mut self, n: usize) -> Self {
        self.number_of_groups = n;
        self
    }

    fn resolved_groups(length: usize, requested: usize) -> usize {
        requested.max(1).min(length.max(1))
    }
}
impl Disableable for OtpInput {
    fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}
impl crate::FocusableExt for OtpInput {
    fn focus_ring(mut self, enabled: bool) -> Self {
        self.focus_ring_enabled = enabled;
        self
    }

    fn is_focus_ring_enabled(&self) -> bool {
        self.focus_ring_enabled
    }
}
impl Sizable for OtpInput {
    fn with_size(mut self, size: impl Into<crate::Size>) -> Self {
        self.size = size.into();
        self
    }
}
impl RenderOnce for OtpInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        sync_focused_input_registry(self.state.clone(), window, cx);
        let accessibility_label =
            crate::form::resolve_accessible_name(self.accessibility_label.clone(), None, cx);
        // Each cell is a field: a hairline ring that firms under the pointer
        // and steps to a full pixel on the cell taking the next character.
        // Fields show no halo.
        let cell_count = self.state.read(cx).len();
        let cell_id = std::sync::Arc::new(ElementId::from(("otp-cell", self.state.entity_id())));
        let mut hovers: Vec<_> = (0..cell_count)
            .map(|ix| {
                Some(crate::look::tracked_hover(
                    ElementId::NamedChild(cell_id.clone(), ix.to_string().into()),
                    !self.disabled,
                    window,
                    cx,
                ))
            })
            .collect();
        let state = self.state.read(cx);
        let blink_show = state.cursor_visible(cx);
        let is_focused = state.focus_handle(cx).is_focused(window);

        let cursor_ix = state
            .value()
            .chars()
            .count()
            .min(state.len().saturating_sub(1));
        let number_of_groups = Self::resolved_groups(state.len(), self.number_of_groups);
        let mut groups: Vec<Vec<AnyElement>> = Vec::with_capacity(number_of_groups);
        let mut group_ix = 0;
        let group_items_count = state.len().div_ceil(number_of_groups).max(1);
        for _ in 0..number_of_groups {
            groups.push(vec![]);
        }

        let (bg, fg) = input_style(self.disabled, cx);

        for ix in 0..state.len() {
            let c = state.value().chars().nth(ix);
            if ix % group_items_count == 0 && ix != 0 {
                group_ix += 1;
            }

            let is_input_focused = ix == cursor_ix && is_focused;
            let focus_visible = is_input_focused && !self.disabled && self.focus_ring_enabled;
            // `hovers` is built from the same cell count, one per cell.
            let (fade, on_hover) = hovers[ix].take().expect("one hover per cell");
            let cell_shadow =
                crate::look::surface::field_for(fade, focus_visible, false, self.disabled, cx);

            groups[group_ix].push(
                h_flex()
                    .id(ix)
                    .bg(bg)
                    .text_color(fg)
                    .shadow(cell_shadow)
                    .on_hover(on_hover)
                    .items_center()
                    .justify_center()
                    .rounded(if cx.theme().radius > px(0.) {
                        cx.theme().radius + px(2.)
                    } else {
                        px(0.)
                    })
                    .map(|this| match self.size {
                        Size::Size(v) => this.text_size(v * 0.5),
                        size => this.input_text_size(size),
                    })
                    .map(|this| {
                        let (w, h) = cell_size(self.size);
                        this.w(w).h(h)
                    })
                    .when(!self.disabled, |this| {
                        this.on_mouse_down(MouseButton::Left, {
                            let state = self.state.clone();
                            move |_, window, cx| state.read(cx).focus_handle(cx).focus(window, cx)
                        })
                    })
                    .map(|this| match c {
                        Some(c) => {
                            if state.is_masked() {
                                this.child(
                                    Icon::new(IconName::Asterisk)
                                        .text_color(crate::look::ink::strong(cx))
                                        .when(self.disabled, |this| {
                                            this.text_color(cx.theme().muted_foreground)
                                        }),
                                )
                            } else {
                                this.child(c.to_string())
                            }
                        }
                        None => this.when(is_input_focused && blink_show, |this| {
                            this.child(
                                div()
                                    .h_4()
                                    .w_0()
                                    .border_l_1()
                                    .border_color(cx.theme().caret),
                            )
                        }),
                    })
                    .into_any_element(),
            );
        }

        BaseOtpInput::new(&self.state)
            .disabled(self.disabled)
            .when_some(accessibility_label, |this, label| {
                this.accessibility_label(label)
            })
            .child(
                v_flex()
                    .id(("otp-input", self.state.entity_id()))
                    .items_center()
                    .child(
                        // Groups of cells 8px apart, a short dash between groups.
                        h_flex().items_center().gap_2().children(
                            groups.into_iter().enumerate().flat_map(|(ix, inputs)| {
                                let dash = (ix > 0).then(|| {
                                    div()
                                        .debug_selector(move || format!("otp-dash-{ix}"))
                                        .w_2()
                                        .h(px(1.))
                                        .bg(crate::look::ink::faint_mark(cx))
                                        .into_any_element()
                                });
                                dash.into_iter().chain(std::iter::once(
                                    h_flex()
                                        .items_center()
                                        .gap_2()
                                        .children(inputs)
                                        .into_any_element(),
                                ))
                            }),
                        ),
                    ),
            )
    }
}

/// A cell's width and height: Medium sits between Small and Large in both.
fn cell_size(size: Size) -> (Pixels, Pixels) {
    match size {
        Size::XSmall | Size::Small => (px(24.), px(24.)),
        Size::Medium => (px(36.), px(40.)),
        Size::Large => (px(44.), px(44.)),
        Size::Size(v) => (v, v),
    }
}

#[cfg(test)]
mod tests {
    use super::{OtpInput, cell_size};
    use crate::Size;

    #[test]
    fn medium_cells_sit_between_small_and_large() {
        let (sw, sh) = cell_size(Size::Small);
        let (mw, mh) = cell_size(Size::Medium);
        let (lw, lh) = cell_size(Size::Large);
        assert!(sw < mw && mw < lw, "{sw:?} {mw:?} {lw:?}");
        assert!(sh < mh && mh < lh, "{sh:?} {mh:?} {lh:?}");
    }

    #[test]
    fn invalid_group_counts_are_safely_clamped() {
        assert_eq!(OtpInput::resolved_groups(6, 0), 1);
        assert_eq!(OtpInput::resolved_groups(6, 20), 6);
        assert_eq!(OtpInput::resolved_groups(0, 0), 1);
        assert_eq!(OtpInput::resolved_groups(5, 2), 2);
    }
}
