use super::*;

#[gpui::test]
fn custom_menu_item_preserves_mouse_event(cx: &mut gpui::TestAppContext) {
    use gpui::{Modifiers, MouseButton, MouseUpEvent};
    use std::cell::RefCell;

    cx.update(crate::init);
    let events = Rc::new(RefCell::new(Vec::new()));
    let (_, cx) = cx.add_window_view({
        let events = events.clone();
        move |_, cx| {
            PopupMenu::new(cx).item(
                PopupMenuItem::element(|_, _| {
                    div()
                        .debug_selector(|| "custom-menu-content".into())
                        .w(px(100.))
                        .h(px(20.))
                        .child("Custom")
                })
                .on_click(move |event, _, _| events.borrow_mut().push(event.clone())),
            )
        }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let position = cx.debug_bounds("custom-menu-content").unwrap().center();
    let modifiers = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    cx.simulate_mouse_down(position, MouseButton::Left, modifiers);
    cx.simulate_event(MouseUpEvent {
        position,
        button: MouseButton::Left,
        modifiers,
        click_count: 2,
    });
    cx.run_until_parked();
    let events = events.borrow();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].mouse_position(), Some(position));
    assert_eq!(events[0].modifiers(), modifiers);
    let ClickEvent::Mouse(event) = &events[0] else {
        panic!("expected the original mouse click");
    };
    assert_eq!(event.up.click_count, 2);
}

#[gpui::test]
fn popup_menu_item_a11y_label_uses_visible_label(cx: &mut gpui::TestAppContext) {
    let submenu = cx.update(|cx| cx.new(|cx| PopupMenu::new(cx)));

    assert_eq!(PopupMenuItem::new("Open").a11y_label(), Some("Open".into()));
    assert_eq!(
        PopupMenuItem::link("Docs", "https://example.com").a11y_label(),
        Some("Docs".into())
    );
    assert_eq!(
        PopupMenuItem::label("Recent files").a11y_label(),
        Some("Recent files".into())
    );
    assert_eq!(
        PopupMenuItem::submenu("More", submenu).a11y_label(),
        Some("More".into())
    );
    assert_eq!(PopupMenuItem::separator().a11y_label(), None);
    assert_eq!(PopupMenuItem::element(|_, _| div()).a11y_label(), None);
}
