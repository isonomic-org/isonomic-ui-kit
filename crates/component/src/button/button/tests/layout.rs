use super::*;

#[gpui::test]
fn disabled_legacy_button_keeps_existing_pointer_blocking(cx: &mut gpui::TestAppContext) {
    use std::{cell::Cell, rc::Rc};

    use gpui::{Context, Modifiers, Render, point};

    struct Harness(Rc<Cell<usize>>, Rc<Cell<usize>>);

    impl Render for Harness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let button_clicks = self.0.clone();
            let parent_clicks = self.1.clone();
            div()
                .id("disabled-button-parent")
                .tab_group()
                .size(px(100.))
                .on_click(move |_, _, _| parent_clicks.set(parent_clicks.get() + 1))
                .child(
                    Button::new("disabled-legacy")
                        .disabled(true)
                        .size_full()
                        .on_click(move |_, _, _| button_clicks.set(button_clicks.get() + 1)),
                )
        }
    }

    cx.update(crate::init);
    let button_clicks = Rc::new(Cell::new(0));
    let parent_clicks = Rc::new(Cell::new(0));
    let (_, cx) = cx.add_window_view({
        let button_clicks = button_clicks.clone();
        let parent_clicks = parent_clicks.clone();
        move |_, _| Harness(button_clicks, parent_clicks)
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
    cx.update(|window, cx| window.focus_next(cx));
    cx.simulate_keystrokes("enter space");

    assert_eq!(button_clicks.get(), 0);
    assert_eq!(parent_clicks.get(), 0);
    cx.update(|window, cx| assert!(window.focused(cx).is_none()));
}

#[gpui::test]
fn enabled_button_delegates_pointer_enter_and_space_once(cx: &mut gpui::TestAppContext) {
    use std::{cell::Cell, rc::Rc};

    use gpui::{
        ClickEvent, Context, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, Render, point,
    };

    struct Harness(Rc<Cell<usize>>, Rc<Cell<usize>>);

    impl Render for Harness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let clicks = self.0.clone();
            let keyboard_clicks = self.1.clone();
            div().tab_group().size(px(100.)).child(
                Button::new("enabled-legacy")
                    .size_full()
                    .on_click(move |event, _, _| {
                        clicks.set(clicks.get() + 1);
                        if matches!(event, ClickEvent::Keyboard(_)) {
                            keyboard_clicks.set(keyboard_clicks.get() + 1);
                        }
                    }),
            )
        }
    }

    cx.update(crate::init);
    let clicks = Rc::new(Cell::new(0));
    let keyboard_clicks = Rc::new(Cell::new(0));
    let (_, cx) = cx.add_window_view({
        let clicks = clicks.clone();
        let keyboard_clicks = keyboard_clicks.clone();
        move |_, _| Harness(clicks, keyboard_clicks)
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
    cx.update(|window, cx| window.focus_next(cx));
    cx.update(|window, cx| {
        assert!(window.focused(cx).is_some());
        window.draw(cx).clear(cx);
    });
    for key in ["enter", "space"] {
        let keystroke = Keystroke::parse(key).unwrap();
        cx.simulate_event(KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        cx.simulate_event(KeyUpEvent { keystroke });
    }

    assert_eq!(clicks.get(), 3);
    assert_eq!(keyboard_clicks.get(), 2);
}

/// a right or middle press focused the button and left its focus
/// ring showing. The press must still reach the parent, where a context menu
/// listens.
#[gpui::test]
fn non_left_press_does_not_focus_button(cx: &mut gpui::TestAppContext) {
    use std::{cell::Cell, rc::Rc};

    use gpui::{Context, Modifiers, MouseDownEvent, MouseUpEvent, Render, point};

    struct Harness {
        focus_handle: FocusHandle,
        parent_presses: Rc<Cell<usize>>,
    }

    impl Render for Harness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let parent_presses = self.parent_presses.clone();
            div()
                .size(px(100.))
                .on_mouse_down(MouseButton::Right, move |_, _, _| {
                    parent_presses.set(parent_presses.get() + 1)
                })
                .on_mouse_down(MouseButton::Middle, {
                    let parent_presses = self.parent_presses.clone();
                    move |_, _, _| parent_presses.set(parent_presses.get() + 1)
                })
                .child(
                    Button::new("non-left")
                        .size_full()
                        .track_focus(&self.focus_handle),
                )
        }
    }

    cx.update(crate::init);
    let parent_presses = Rc::new(Cell::new(0));
    let (view, cx) = cx.add_window_view({
        let parent_presses = parent_presses.clone();
        move |_, cx| Harness {
            focus_handle: cx.focus_handle(),
            parent_presses,
        }
    });
    let focus_handle = cx.update(|_, cx| view.read(cx).focus_handle.clone());
    cx.update(|window, cx| window.draw(cx).clear(cx));

    let position = point(px(10.), px(10.));
    for button in [MouseButton::Right, MouseButton::Middle] {
        cx.simulate_event(MouseDownEvent {
            button,
            position,
            modifiers: Modifiers::default(),
            click_count: 1,
            first_mouse: false,
        });
        cx.simulate_event(MouseUpEvent {
            button,
            position,
            modifiers: Modifiers::default(),
            click_count: 1,
        });
        cx.update(|window, _| {
            assert!(
                !focus_handle.is_focused(window),
                "a {button:?} press must not focus the button"
            )
        });
    }
    assert_eq!(parent_presses.get(), 2);
}

/// A button keeps the application's focus handle, so focus the application
/// gives it shows on the button and activates it from the keyboard.
#[cfg(feature = "test-support")]
#[gpui::test]
fn caller_owned_focus_handle_drives_focus_and_keyboard_activation(cx: &mut gpui::TestAppContext) {
    use std::{cell::Cell, rc::Rc};

    use gpui::{Context, KeyDownEvent, KeyUpEvent, Keystroke, Render};

    struct Harness {
        focus_handle: FocusHandle,
        clicks: Rc<Cell<usize>>,
    }

    impl Render for Harness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let clicks = self.clicks.clone();
            div().size(px(100.)).child(
                Button::new("details")
                    .label("Details")
                    .track_focus(&self.focus_handle)
                    .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
            )
        }
    }

    cx.update(crate::init);
    let clicks = Rc::new(Cell::new(0));
    let (view, cx) = cx.add_window_view({
        let clicks = clicks.clone();
        move |_, cx| Harness {
            focus_handle: cx.focus_handle(),
            clicks,
        }
    });
    let focus_handle = cx.update(|_, cx| view.read(cx).focus_handle.clone());
    cx.update(|window, cx| {
        focus_handle.focus(window, cx);
        window.draw(cx).clear(cx);
    });

    let button = cx.update(|window, _| {
        isonomic_ui_base::test_support::find(window, &[], &ElementId::from("details"))
            .expect("button is painted")
    });
    assert_eq!(button.focused(), Some(true));

    let keystroke = Keystroke::parse("enter").unwrap();
    cx.simulate_event(KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(KeyUpEvent { keystroke });
    assert_eq!(clicks.get(), 1);
}

#[gpui::test]
fn loading_button_keeps_existing_pointer_blocking(cx: &mut gpui::TestAppContext) {
    use std::{cell::Cell, rc::Rc};

    use gpui::{Context, Modifiers, Render, point};

    struct Harness(Rc<Cell<usize>>, Rc<Cell<usize>>);

    impl Render for Harness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let button_clicks = self.0.clone();
            let parent_clicks = self.1.clone();
            div()
                .id("loading-button-parent")
                .tab_group()
                .size(px(100.))
                .on_click(move |_, _, _| parent_clicks.set(parent_clicks.get() + 1))
                .child(
                    Button::new("loading-legacy")
                        .loading(true)
                        .size_full()
                        .on_click(move |_, _, _| button_clicks.set(button_clicks.get() + 1)),
                )
        }
    }

    cx.update(crate::init);
    let button_clicks = Rc::new(Cell::new(0));
    let parent_clicks = Rc::new(Cell::new(0));
    let (_, cx) = cx.add_window_view({
        let button_clicks = button_clicks.clone();
        let parent_clicks = parent_clicks.clone();
        move |_, _| Harness(button_clicks, parent_clicks)
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
    cx.update(|window, cx| window.focus_next(cx));
    cx.simulate_keystrokes("enter space");

    assert_eq!(button_clicks.get(), 0);
    assert_eq!(parent_clicks.get(), 0);
    cx.update(|window, cx| assert!(window.focused(cx).is_some()));
}

/// A button paints an open popup the way it paints a selection, but the
/// two states are stored apart, so a caller can read back which one it set
/// and a later design can tell them apart visually.
#[test]
fn an_open_trigger_is_stored_apart_from_a_selected_one() {
    let open = Button::new("trigger").open(true);
    assert!(open.is_open());
    assert!(!open.is_selected());
    assert!(open.shows_selected_style());

    let selected = Button::new("trigger").selected(true);
    assert!(selected.is_selected());
    assert!(!selected.is_open());
    assert!(selected.shows_selected_style());

    assert!(!Button::new("trigger").shows_selected_style());
}

#[test]
fn only_popup_triggers_expose_expansion_and_collapse() {
    assert_eq!(Button::new("save").open, None);
    assert_eq!(Button::new("tab").selected(true).open, None);
    let trigger = Button::new("menu").open(false);
    assert_eq!(trigger.open, Some(false));
    assert!(!trigger.shows_selected_style());
    let trigger = trigger.open(true);
    assert_eq!(trigger.open, Some(true));
    assert_eq!(trigger.toggled, None);
    assert!(trigger.shows_selected_style());
}

#[test]
fn selected_trigger_presentation_does_not_imply_toggled_accessibility() {
    let selected = Button::new("menu-trigger").selected(true);
    assert!(selected.selected);
    assert_eq!(selected.toggled, None);

    let selected_toggle = Button::new("explicit-toggle").selected(true).toggled(true);
    assert!(selected_toggle.selected);
    assert_eq!(selected_toggle.toggled, Some(true));
}

#[gpui::test]
fn test_outline_selected_uses_outline_active_style(cx: &mut gpui::TestAppContext) {
    cx.update(crate::init);
    let window = cx.add_empty_window();
    window.update(|_, cx| {
        let variant = ButtonVariant::Danger;
        let active_style = variant.active(true, cx);
        let selected_style = variant.selected(true, cx);

        assert_eq!(selected_style.bg, active_style.bg);
        assert_eq!(selected_style.border, active_style.border);
        assert_eq!(selected_style.fg, cx.theme().danger);
        assert_ne!(selected_style.bg, cx.theme().tokens.danger_active.into());
    });
}

#[gpui::test]
fn test_outline_primary_keeps_original_depth(cx: &mut gpui::TestAppContext) {
    cx.update(crate::init);
    let window = cx.add_empty_window();
    window.update(|_, cx| {
        let config = serde_json::from_value::<crate::ThemeConfig>(serde_json::json!({
            "name": "Outline Depth",
            "mode": "light",
            "colors": {
                "primary.background": "linear-gradient(180deg, #111827, #020617)",
                "primary.hover.background": "linear-gradient(180deg, #1F2937, #111827)",
                "primary.active.background": "linear-gradient(180deg, #020617, #000000)"
            }
        }))
        .unwrap();
        crate::Theme::global_mut(cx).apply_config(&std::rc::Rc::new(config));

        assert_eq!(
            ButtonVariant::Primary.normal(true, cx).bg,
            cx.theme().tokens.primary.background.opacity(0.1)
        );
        assert_eq!(
            ButtonVariant::Primary.hovered(true, cx).bg,
            cx.theme().tokens.primary_hover.background.opacity(0.2)
        );
        assert_eq!(
            ButtonVariant::Primary.active(true, cx).bg,
            cx.theme().tokens.primary_active.background.opacity(0.4)
        );
    });
}

#[gpui::test]
fn test_outline_buttons_use_semantic_gradient_tokens(cx: &mut gpui::TestAppContext) {
    cx.update(crate::init);
    let window = cx.add_empty_window();
    window.update(|_, cx| {
        let config = serde_json::from_value::<crate::ThemeConfig>(serde_json::json!({
            "name": "Outline Gradient",
            "mode": "light",
            "colors": {
                "primary.background": "linear-gradient(180deg, #111827, #020617)",
                "primary.hover.background": "linear-gradient(180deg, #1F2937, #111827)",
                "primary.active.background": "linear-gradient(180deg, #020617, #000000)",
                "button.primary.background": "linear-gradient(180deg, #FFFFFF, #E5E7EB)",
                "button.primary.hover.background": "linear-gradient(180deg, #F9FAFB, #E5E7EB)",
                "button.primary.active.background": "linear-gradient(180deg, #E5E7EB, #D1D5DB)",
                "danger.background": "linear-gradient(180deg, #EF4444, #DC2626)",
                "danger.hover.background": "linear-gradient(180deg, #F87171, #EF4444)",
                "danger.active.background": "linear-gradient(180deg, #DC2626, #B91C1C)",
                "button.danger.background": "linear-gradient(180deg, #FEF2F2, #FEE2E2)",
                "button.danger.hover.background": "linear-gradient(180deg, #FEE2E2, #FECACA)",
                "button.danger.active.background": "linear-gradient(180deg, #FECACA, #FCA5A5)"
            }
        }))
        .unwrap();
        crate::Theme::global_mut(cx).apply_config(&std::rc::Rc::new(config));

        assert_eq!(
            ButtonVariant::Primary.normal(true, cx).bg,
            cx.theme().tokens.primary.background.opacity(0.1)
        );
        assert_eq!(
            ButtonVariant::Danger.normal(true, cx).bg,
            cx.theme().tokens.danger.background.opacity(0.1)
        );
        assert_eq!(
            ButtonVariant::Danger.hovered(true, cx).bg,
            cx.theme().tokens.danger_hover.background.opacity(0.2)
        );
        assert_eq!(
            ButtonVariant::Danger.active(true, cx).bg,
            cx.theme().tokens.danger_active.background.opacity(0.4)
        );
        assert_eq!(
            ButtonVariant::Primary.normal(false, cx).bg,
            cx.theme().tokens.button_primary.into()
        );
        assert_eq!(
            ButtonVariant::Danger.normal(false, cx).bg,
            linear_gradient(
                180.,
                linear_color_stop(crate::try_parse_color("#FEF2F2").unwrap(), 0.),
                linear_color_stop(crate::try_parse_color("#FEE2E2").unwrap(), 1.)
            )
        );
    });
}
