use super::*;

#[test]
fn loading_buttons_say_they_are_busy() {
    assert_eq!(busy_description(None, false), None);
    assert_eq!(busy_description(None, true), Some("Busy".into()));
    assert_eq!(
        busy_description(Some("Saves the draft".into()), true),
        Some("Saves the draft, busy".into())
    );
    assert_eq!(
        busy_description(Some("Saves the draft".into()), false),
        Some("Saves the draft".into())
    );
}

/// A button's announced name is its label, unless it was given one — which
/// is the case an icon-only button and a row-shaped button both need.
#[test]
fn an_explicit_accessibility_label_replaces_the_visible_one() {
    let plain = Button::new("save").label("Save");
    assert_eq!(plain.accessibility_label, None);
    assert_eq!(plain.label.as_deref(), Some("Save"));

    let named = Button::new("row")
        .label("Save")
        .accessibility_label("Save the current document");
    assert_eq!(
        named.accessibility_label.as_deref(),
        Some("Save the current document"),
        "an explicit name must win over the visible label"
    );
    assert_eq!(
        named.label.as_deref(),
        Some("Save"),
        "and must not change what is drawn"
    );
}

#[gpui::test]
fn loading_button_without_callback_still_blocks_parent_activation(cx: &mut gpui::TestAppContext) {
    use std::{cell::Cell, rc::Rc};

    use gpui::{Context, Modifiers, Render, point};

    struct Harness(Rc<Cell<usize>>);

    impl Render for Harness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let parent_clicks = self.0.clone();
            div()
                .id("loading-without-callback-parent")
                .tab_group()
                .size(px(100.))
                .on_click(move |_, _, _| parent_clicks.set(parent_clicks.get() + 1))
                .child(
                    Button::new("loading-without-callback")
                        .loading(true)
                        .size_full(),
                )
        }
    }

    cx.update(crate::init);
    let parent_clicks = Rc::new(Cell::new(0));
    let (_, cx) = cx.add_window_view({
        let parent_clicks = parent_clicks.clone();
        move |_, _| Harness(parent_clicks)
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
    cx.update(|window, cx| window.focus_next(cx));
    cx.simulate_keystrokes("enter space");

    assert_eq!(parent_clicks.get(), 0);
    cx.update(|window, cx| assert!(window.focused(cx).is_some()));
}

#[gpui::test]
fn base_activation_is_preserved_and_blocked_while_loading(cx: &mut gpui::TestAppContext) {
    use gpui::{Context, Render, point};
    use std::{cell::Cell, rc::Rc};

    struct Harness {
        clicks: Rc<Cell<usize>>,
        loading: bool,
    }
    impl Render for Harness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let clicks = self.clicks.clone();
            div().tab_group().child(
                Button::new("close")
                    .with_base(
                        isonomic_ui_base::Button::new("close")
                            .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
                    )
                    .loading(self.loading)
                    .size(px(100.)),
            )
        }
    }

    cx.update(crate::init);
    let clicks = Rc::new(Cell::new(0));
    let (view, cx) = cx.add_window_view({
        let clicks = clicks.clone();
        move |_, _| Harness {
            clicks,
            loading: false,
        }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.simulate_click(point(px(10.), px(10.)), Default::default());
    assert_eq!(clicks.get(), 1);

    view.update(cx, |view, cx| {
        view.loading = true;
        cx.notify();
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.simulate_click(point(px(10.), px(10.)), Default::default());
    cx.update(|window, cx| window.focus_next(cx));
    cx.simulate_keystrokes("enter space");
    assert_eq!(clicks.get(), 1);
}

#[gpui::test]
fn test_button_builder(_cx: &mut gpui::TestAppContext) {
    let button = Button::new("complex-button")
        .label("Save Changes")
        .primary()
        .outline()
        .large()
        .tooltip("Click to save")
        .tooltip_show_delay(Duration::from_millis(100))
        .compact()
        .loading(false)
        .disabled(false)
        .selected(false)
        .tab_index(1)
        .tab_stop(true)
        .dropdown_caret(false)
        .rounded(ButtonRounded::Medium)
        .on_click(|_, _, _| {});

    assert_eq!(button.label, Some("Save Changes".into()));
    assert_eq!(button.variant, ButtonVariant::Primary);
    assert!(button.outline);
    assert_eq!(button.size, Size::Large);
    assert!(button.tooltip.is_some());
    assert_eq!(button.tooltip_show_delay, Some(Duration::from_millis(100)));
    assert!(button.compact);
    assert!(!button.loading);
    assert!(!button.disabled);
    assert!(!button.selected);
    assert_eq!(button.toggled, None);
    assert!(button.focus_handle.is_none());
    assert_eq!(button.tab_index, 1);
    assert!(button.tab_stop);
    assert!(!button.dropdown_caret);
    assert!(matches!(button.rounded, ButtonRounded::Medium));
}

/// A loading button must be as inert as a disabled one. `interactive` is what
/// gates the hover and active styling, the pointing-hand cursor and
/// the `mouse_down` handler, none of which depend on a listener being set.
#[gpui::test]
fn test_button_loading_is_not_interactive(_cx: &mut gpui::TestAppContext) {
    assert!(Button::new("test").interactive());
    assert!(!Button::new("test").loading(true).interactive());
    assert!(!Button::new("test").disabled(true).interactive());
    assert!(
        !Button::new("test")
            .loading(true)
            .disabled(true)
            .interactive()
    );

    // Loading gates hovering even when an `on_hover` listener is set.
    let loading = Button::new("test").loading(true).on_hover(|_, _, _| {});
    assert!(!loading.hoverable());
}

/// `selected` is styling only; the toggle state must be opted into, so that
/// ordinary buttons are not announced as toggle buttons.
#[gpui::test]
fn test_button_variant_methods(_cx: &mut gpui::TestAppContext) {
    // Test variant check methods
    assert!(ButtonVariant::Link.is_link());
    assert!(ButtonVariant::Text.is_text());
    assert!(ButtonVariant::Ghost.is_ghost());

    // Test no_padding logic
    assert!(ButtonVariant::Link.no_padding());
    assert!(ButtonVariant::Text.no_padding());
    assert!(!ButtonVariant::Ghost.no_padding());
}

#[gpui::test]
fn link_button_prepaints_its_child(cx: &mut gpui::TestAppContext) {
    use gpui::{Context, Render};

    struct LinkButtonHarness;

    impl Render for LinkButtonHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Button::new("link-button").link().child(
                div()
                    .debug_selector(|| "link-button-child".into())
                    .child("Visible link button"),
            )
        }
    }

    cx.update(crate::init);
    let (_, cx) = cx.add_window_view(|_, _| LinkButtonHarness);
    cx.update(|window, cx| window.draw(cx).clear(cx));

    let bounds = cx
        .debug_bounds("link-button-child")
        .expect("link button child must participate in layout and prepaint");
    assert!(bounds.size.width > px(0.));
    assert!(bounds.size.height > px(0.));
}

#[gpui::test]
fn base_slot_prepaints_complete_button_content(cx: &mut gpui::TestAppContext) {
    use gpui::{Context, Render};

    struct CompleteButtonHarness;

    impl Render for CompleteButtonHarness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .child(
                    Button::new("complete-button")
                        .icon(IconName::Plus)
                        .label("Create")
                        .child(
                            div()
                                .debug_selector(|| "button-custom-content".into())
                                .child("Details"),
                        )
                        .dropdown_caret(true),
                )
                .child(
                    Button::new("loading-button")
                        .icon(IconName::Plus)
                        .loading_icon(IconName::Loader)
                        .loading(true)
                        .label("Creating")
                        .dropdown_caret(true),
                )
        }
    }

    cx.update(crate::init);
    let (_, cx) = cx.add_window_view(|_, _| CompleteButtonHarness);
    cx.update(|window, cx| window.draw(cx).clear(cx));

    let bounds = cx
        .debug_bounds("button-custom-content")
        .expect("application content must prepaint through the Base child seam");
    assert!(bounds.size.width > px(0.));
    assert!(bounds.size.height > px(0.));
}

#[gpui::test]
fn test_primary_button_uses_gradient_background_tokens(cx: &mut gpui::TestAppContext) {
    cx.update(crate::init);
    let window = cx.add_empty_window();
    window.update(|_, cx| {
        let config = serde_json::from_value::<crate::ThemeConfig>(serde_json::json!({
            "name": "Gradient",
            "mode": "light",
            "colors": {
                "button.primary.background": "linear-gradient(135deg, #4F46E5, #06B6D4)",
                "button.primary.hover.background": "linear-gradient(145deg, #4338CA, #0891B2)",
                "button.primary.active.background": "linear-gradient(155deg, #3730A3, #0E7490)"
            }
        }))
        .unwrap();
        crate::Theme::global_mut(cx).apply_config(&std::rc::Rc::new(config));

        assert_eq!(
            ButtonVariant::Primary.normal(false, cx).bg,
            cx.theme().tokens.button_primary.into()
        );
        assert_eq!(
            ButtonVariant::Primary.hovered(false, cx).bg,
            cx.theme().tokens.button_primary_hover.into()
        );
        assert_eq!(
            ButtonVariant::Primary.active(false, cx).bg,
            cx.theme().tokens.button_primary_active.into()
        );
    });
}

#[test]
fn a_disabled_button_fades_to_forty_percent() {
    assert_eq!(body_opacity(true, false), 0.4);
    assert_eq!(body_opacity(true, true), 0.4);
    assert_eq!(body_opacity(false, false), 1.);
}

#[test]
fn a_loading_button_stays_at_full_strength() {
    assert_eq!(body_opacity(false, true), 1.);
}

#[gpui::test]
fn danger_buttons_fall_back_to_a_light_red_tint(cx: &mut gpui::TestAppContext) {
    cx.update(crate::init);
    let window = cx.add_empty_window();
    window.update(|_, cx| {
        let config = serde_json::from_value::<crate::ThemeConfig>(serde_json::json!({
            "name": "Danger Tint",
            "mode": "light",
            "colors": { "base.red": "#f04438", "danger.background": "#b42318" }
        }))
        .unwrap();
        crate::Theme::global_mut(cx).apply_config(&std::rc::Rc::new(config));
        let theme = cx.theme();
        let clear = gpui::transparent_black();
        assert_eq!(theme.button_danger, theme.red.mix_oklab(clear, 0.08));
        assert_eq!(theme.button_danger_hover, theme.red.mix_oklab(clear, 0.16));
        assert_eq!(theme.button_danger_active, theme.red.mix_oklab(clear, 0.22));
        assert_eq!(theme.button_danger_foreground, theme.danger);
    });
}
