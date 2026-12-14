// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::theme::ActiveTheme;
use gpui::{
    AnyElement, App, Entity, FocusHandle, Focusable, InteractiveElement as _, Pixels,
    StatefulInteractiveElement as _, Window, div, px,
};
use gpui::{
    IntoElement, ParentElement, RenderOnce, SharedString, StyleRefinement, Styled,
    prelude::FluentBuilder as _,
};

use crate::{Disableable, Icon, IconName, Sizable, Size, StyleSized as _, StyledExt as _};

use super::{Input, InputState, input::input_style};
use isonomic_ui_base::NumberInput as BaseNumberInput;
pub use isonomic_ui_base::{NumberInputEvent, NumberStep, StepAction};
use rust_i18n::t;

/// A number input element with increment and decrement buttons.
#[derive(IntoElement)]
pub struct NumberInput {
    state: Entity<InputState>,
    placeholder: SharedString,
    size: Size,
    prefix: Option<AnyElement>,
    suffix: Option<AnyElement>,
    appearance: bool,
    focus_ring_enabled: bool,
    disabled: bool,
    invalid: bool,
    accessibility_label: Option<SharedString>,
    stepper: bool,
    style: StyleRefinement,
}

impl NumberInput {
    /// Create a new [`NumberInput`] element bind to the [`InputState`].
    pub fn new(state: &Entity<InputState>) -> Self {
        Self {
            state: state.clone(),
            size: Size::default(),
            placeholder: SharedString::default(),
            prefix: None,
            suffix: None,
            appearance: true,
            focus_ring_enabled: true,
            disabled: false,
            invalid: false,
            accessibility_label: None,
            stepper: true,
            style: StyleRefinement::default(),
        }
    }

    /// Mark the value wrong: the field's ring and fill turn to the danger
    /// colour, as on [`Input::invalid`]. Say what is wrong next to the field.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Set the placeholder text of the number input.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Set the prefix element of the number input.
    pub fn prefix(mut self, prefix: impl IntoElement) -> Self {
        self.prefix = Some(prefix.into_any_element());
        self
    }

    /// Set the suffix element of the number input.
    pub fn suffix(mut self, suffix: impl IntoElement) -> Self {
        self.suffix = Some(suffix.into_any_element());
        self
    }

    /// Set the appearance of the number input, if false will no border and background.
    pub fn appearance(mut self, appearance: bool) -> Self {
        self.appearance = appearance;
        self
    }

    /// Set the name a screen reader announces.
    ///
    /// A number input has no visible text of its own to be named by, so set
    /// this whenever it is shown without one, for example next to a separate
    /// label. This does not change what is displayed.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Set whether the increment and decrement buttons are rendered.
    ///
    /// The buttons are rendered by default. Up and Down keys continue to step the
    /// value when the buttons are omitted.
    pub fn stepper(mut self, stepper: bool) -> Self {
        self.stepper = stepper;
        self
    }
}

impl Disableable for NumberInput {
    fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl crate::FocusableExt for NumberInput {
    fn focus_ring(mut self, enabled: bool) -> Self {
        self.focus_ring_enabled = enabled;
        self
    }

    fn is_focus_ring_enabled(&self) -> bool {
        self.focus_ring_enabled
    }
}

impl Focusable for NumberInput {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.state.focus_handle(cx)
    }
}

impl Sizable for NumberInput {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}

impl Styled for NumberInput {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The names of the step buttons: after the control's own name, such as
/// "Decrease Quantity", or the bare action without one.
fn step_button_labels(name: Option<&SharedString>) -> (SharedString, SharedString) {
    match name {
        Some(name) => (
            t!("Input.DecreaseNamed", name = name).into(),
            t!("Input.IncreaseNamed", name = name).into(),
        ),
        None => (t!("Input.Decrement").into(), t!("Input.Increment").into()),
    }
}

impl RenderOnce for NumberInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focused = self.state.read(cx).focus_handle(cx).is_focused(window) && !self.disabled;
        let invalid = self.invalid && !self.disabled;
        let (bg, _) = input_style(self.disabled, cx);
        let bg = if invalid {
            super::input::invalid_fill(cx)
        } else {
            bg
        };
        // The frame is a field: a hairline ring that firms under the pointer
        // and steps to a full pixel with the caret in it. Fields show no halo.
        let (fade, on_hover) = crate::look::tracked_hover(
            ("number-input", self.state.entity_id()),
            self.appearance && !self.disabled,
            window,
            cx,
        );
        let frame_shadow = crate::look::surface::field_for(
            fade,
            focused && self.focus_ring_enabled,
            invalid,
            self.disabled,
            cx,
        );
        // Ghost steppers: muted ink at rest, the hover wash under the pointer.
        let button_foreground = crate::look::ink::icon(cx);
        let button_hover = crate::look::ink::wash(cx);
        let button_active = crate::look::ink::wash_strong(cx);
        let button_size = self.size;
        let frame_radius = self.size.field_radius(cx.theme().radius);
        let step = step_button_size(self.size);
        let base_state = self.state.clone();
        let accessibility_label =
            crate::form::resolve_accessible_name(self.accessibility_label, None, cx);
        let (decrement_label, increment_label) = step_button_labels(accessibility_label.as_ref());
        // Ghost step buttons in one group after the value: small squares with
        // their own corners, inside the frame.
        let step_button = move |this: isonomic_ui_base::Button, label, icon: IconName| {
            this.accessibility_label(label)
                .flex()
                .items_center()
                .justify_center()
                .size(step)
                .rounded(px(4.))
                .text_color(button_foreground)
                .hover(move |this| this.bg(button_hover))
                .active(move |this| this.bg(button_active))
                .child(Icon::new(icon).with_size(Size::Medium))
        };
        let content = BaseNumberInput::new(&base_state)
            .disabled(self.disabled)
            .stepper(self.stepper)
            .steps_after()
            .when_some(accessibility_label, |this, label| {
                this.accessibility_label(label)
            })
            .size_full()
            .when(self.stepper, |this| {
                this.decrement_button(move |this| {
                    step_button(this, decrement_label, IconName::Minus).ml_1()
                })
                .increment_button(move |this| {
                    step_button(this, increment_label, IconName::Plus).ml(px(2.))
                })
            })
            .input(
                Input::new(&self.state)
                    .appearance(false)
                    .with_size(button_size)
                    .h_full()
                    .disabled(self.disabled)
                    .gap_0()
                    .rounded_none()
                    .when_some(self.prefix, |this, prefix| this.prefix(prefix))
                    .when_some(self.suffix, |this, suffix| this.suffix(suffix)),
            );

        // The visual frame wraps the complete spinbutton. BaseNumberInput routes
        // application children into its text slot, so putting the ring on that
        // element would incorrectly surround only the editable middle region.
        div()
            .id(("number-input-frame", self.state.entity_id()))
            .debug_selector(|| "number-input-frame".into())
            .flex_1()
            .input_h(self.size)
            .rounded(frame_radius)
            .when(self.stepper, |this| this.pr_1())
            .when(self.appearance, |this| this.bg(bg).shadow(frame_shadow))
            .refine_style(&self.style)
            .on_hover(on_hover)
            .child(content)
    }
}

/// The side of a square step button: 24px, inside a frame of any shared
/// size but the smallest.
fn step_button_size(size: Size) -> Pixels {
    match size {
        Size::XSmall => px(16.),
        Size::Size(v) => v * 0.75,
        _ => px(24.),
    }
}

#[cfg(test)]
mod tests {
    use super::StepAction;
    use isonomic_ui_base::step_value;

    // `test_number_step` lives in `state::tests` because `NumberStep::value`
    // now needs a `Context<InputState>` to invoke the `by_value` closure.

    #[test]
    fn test_step_value() {
        fn some(value: &str) -> Option<String> {
            Some(value.to_string())
        }

        // Step from empty value
        assert_eq!(
            step_value("", StepAction::Increment, 1., None, None),
            some("1")
        );
        assert_eq!(
            step_value("", StepAction::Decrement, 1., None, None),
            some("-1")
        );
        // Invalid intermediate values are treated as 0
        assert_eq!(
            step_value("-", StepAction::Increment, 1., None, None),
            some("1")
        );
        assert_eq!(
            step_value("1", StepAction::Increment, 1., None, None),
            some("2")
        );
        assert_eq!(
            step_value("-2", StepAction::Increment, 1., None, None),
            some("-1")
        );

        // Avoid float precision issue, e.g. 0.1 + 0.2 != 0.30000000000000004
        assert_eq!(
            step_value("0.1", StepAction::Increment, 0.2, None, None),
            some("0.3")
        );
        assert_eq!(
            step_value("0.3", StepAction::Decrement, 0.1, None, None),
            some("0.2")
        );
        // Keep the fraction digits of the current value
        assert_eq!(
            step_value("1.25", StepAction::Increment, 1., None, None),
            some("2.25")
        );

        // Step from empty value always steps into the range
        assert_eq!(
            step_value("", StepAction::Increment, 1., Some(10.), None),
            some("10")
        );
        assert_eq!(
            step_value("", StepAction::Decrement, 1., Some(10.), None),
            some("10")
        );
        // Clamp to min/max
        assert_eq!(
            step_value("99.5", StepAction::Increment, 1., None, Some(100.)),
            some("100.0")
        );
        assert_eq!(
            step_value("1000", StepAction::Decrement, 1., None, Some(100.)),
            some("100")
        );
        // Keep the fraction digits of the clamped bound
        assert_eq!(
            step_value("1", StepAction::Decrement, 1., Some(0.25), None),
            some("0.25")
        );

        // Stepping must move the value in the pressed direction:
        // no-op at the boundary
        assert_eq!(
            step_value("10", StepAction::Decrement, 1., Some(10.), None),
            None
        );
        assert_eq!(
            step_value("100", StepAction::Increment, 1., None, Some(100.)),
            None
        );
        // Decrement on a below-min value (or Increment on an above-max value)
        // does nothing, instead of moving the value in the opposite direction
        assert_eq!(
            step_value("5", StepAction::Decrement, 1., Some(10.), None),
            None
        );
        assert_eq!(
            step_value("1000", StepAction::Increment, 1., None, Some(100.)),
            None
        );
    }
}

#[cfg(all(test, feature = "test-support"))]
mod interaction_tests {
    use super::*;
    use gpui::{Context, Render, TestAppContext, VisualTestContext};
    use isonomic_ui_base::test_support::{ElementSnapshot, find};

    struct Probe {
        state: Entity<InputState>,
        show_stepper: bool,
    }

    impl Render for Probe {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().child(
                NumberInput::new(&self.state).when(!self.show_stepper, |this| this.stepper(false)),
            )
        }
    }

    fn draw(cx: &mut VisualTestContext) {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    fn button(cx: &mut VisualTestContext, id: &'static str) -> Option<ElementSnapshot> {
        cx.update(|window, _| find(window, &[], &id.into()))
    }

    #[gpui::test]
    fn disabling_stepper_omits_buttons_and_keeps_keyboard_stepping(cx: &mut TestAppContext) {
        use gpui::AppContext as _;

        cx.update(crate::init);
        let (probe, mut cx) = cx.add_window_view(|window, cx| Probe {
            state: cx.new(|cx| InputState::new(window, cx).default_value("3")),
            show_stepper: true,
        });
        let state = probe.read_with(cx, |probe, _| probe.state.clone());
        draw(&mut cx);

        for id in ["decrement", "increment"] {
            assert!(
                button(&mut cx, id).is_some(),
                "{id} should exist by default"
            );
        }

        probe.update(cx, |probe, cx| {
            probe.show_stepper = false;
            cx.notify();
        });
        draw(&mut cx);

        for id in ["decrement", "increment"] {
            assert!(
                button(&mut cx, id).is_none(),
                "{id} should not be constructed"
            );
        }

        cx.update(|window, cx| {
            state.update(cx, |state, cx| state.focus(window, cx));
        });
        cx.simulate_keystrokes("up");
        draw(&mut cx);
        assert_eq!(
            state.read_with(cx, |state, _| state.value().to_string()),
            "4"
        );
    }

    /// The frame does not track the editor's focus handle (two painted
    /// elements tracking one focused handle both claim accessibility focus
    /// and abort debug builds), so a step button press must still leave the
    /// editor focused, step once, and keep arrow keys stepping.
    #[gpui::test]
    fn step_button_keeps_editor_focused_and_arrows_step(cx: &mut TestAppContext) {
        use gpui::{AppContext as _, Modifiers, MouseButton};

        cx.update(crate::init);
        let (probe, mut cx) = cx.add_window_view(|window, cx| Probe {
            state: cx.new(|cx| InputState::new(window, cx).default_value("3")),
            show_stepper: true,
        });
        let state = probe.read_with(cx, |probe, _| probe.state.clone());
        cx.update(|window, cx| {
            state.update(cx, |state, cx| state.focus(window, cx));
        });
        draw(&mut cx);

        let center = button(&mut cx, "increment").unwrap().bounds().center();
        cx.simulate_mouse_move(center, None, Modifiers::default());
        cx.simulate_mouse_down(center, MouseButton::Left, Modifiers::default());
        cx.update(|window, cx| {
            assert!(
                state.read(cx).focus_handle(cx).is_focused(window),
                "pressing the step button moved focus off the editor"
            );
        });
        cx.simulate_mouse_up(center, MouseButton::Left, Modifiers::default());
        draw(&mut cx);
        cx.update(|window, cx| {
            assert!(state.read(cx).focus_handle(cx).is_focused(window));
            assert_eq!(state.read(cx).value(), "4");
        });

        cx.simulate_keystrokes("up up down");
        draw(&mut cx);
        assert_eq!(
            state.read_with(cx, |state, _| state.value().to_string()),
            "5"
        );
    }
}
