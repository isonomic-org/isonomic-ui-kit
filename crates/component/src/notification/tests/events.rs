use super::*;

impl Render for TestRoot {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .child(self.list.clone())
            .child(div().track_focus(&self.other_focus))
    }
}

/// A stack's element id must not depend on how many other placements are
/// mounted: a changing id drops the element state of the whole subtree,
/// which replays each notification's enter animation.
#[gpui::test]
fn stack_element_id_survives_other_placements_disappearing(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_global(Theme::default()));
    let (root, cx) = cx.add_window_view(|window, cx| TestRoot {
        list: cx.new(|cx| NotificationList::new(window, cx)),
        other_focus: cx.focus_handle(),
    });
    cx.update(|window, _| window.activate_window());
    let list = root.read_with(cx, |root, _| root.list.clone());

    // The left stack is pushed first, so it owns the lower group index.
    list.update_in(cx, |list, window, cx| {
        list.push(
            Notification::info("left")
                .id::<FooKind>()
                .placement(Anchor::BottomLeft)
                .autohide(false),
            window,
            cx,
        );
        list.push(
            Notification::info("right").id::<BarKind>().autohide(false),
            window,
            cx,
        );
    });

    let right_id = |cx: &mut VisualTestContext| {
        list.read_with(cx, |list, cx| {
            list.grouped(cx)
                .into_iter()
                .find(|(anchor, _, _)| *anchor == Anchor::TopRight)
                .map(|(_, id, _)| id)
                .expect("the right stack is mounted")
        })
    };
    let before = right_id(cx);

    list.update_in(cx, |list, window, cx| {
        list.close(TypeId::of::<FooKind>(), window, cx);
    });
    flush_dismiss(cx);

    assert_eq!(right_id(cx), before);
}

#[gpui::test]
fn focus_pauses_autohide_and_present_phase_is_projected(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_global(Theme::default()));
    let (root, cx) = cx.add_window_view(|window, cx| TestRoot {
        list: cx.new(|cx| NotificationList::new(window, cx)),
        other_focus: cx.focus_handle(),
    });
    let list = root.read_with(cx, |root, _| root.list.clone());
    list.update_in(cx, |list, window, cx| {
        list.push(Notification::info("paused").id::<FooKind>(), window, cx);
    });

    cx.background_executor
        .advance_clock(NOTIFICATION_TRANSITION_DURATION);
    cx.run_until_parked();
    let note = list.read_with(cx, |list, _| {
        list.notifications
            .get(&NotificationId::from(TypeId::of::<FooKind>()))
            .unwrap()
            .clone()
    });
    assert_eq!(
        note.read_with(cx, |note, _| note.transition_status),
        ToastTransitionStatus::Present
    );

    let list_focus = list.read_with(cx, |list, _| list.focus_handle.clone());
    cx.update(|window, cx| {
        list_focus.focus(window, cx);
        window.draw(cx).clear(cx);
    });
    cx.background_executor.advance_clock(Duration::from_secs(5));
    cx.run_until_parked();
    assert_eq!(
        note.read_with(cx, |note, _| note.transition_status),
        ToastTransitionStatus::Present
    );

    let other_focus = root.read_with(cx, |root, _| root.other_focus.clone());
    cx.update(|window, cx| {
        other_focus.focus(window, cx);
        window.draw(cx).clear(cx);
    });
    assert!(!list.read_with(cx, |list, _| list.is_expanded()));
    cx.background_executor
        .advance_clock(Duration::from_secs(5) + Duration::from_millis(50));
    cx.run_until_parked();
    assert_eq!(
        note.read_with(cx, |note, _| note.transition_status),
        ToastTransitionStatus::Ending
    );
}

#[gpui::test]
fn close_with_id_and_element_id_removes_only_matching_key(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_global(Theme::default()));
    let (root, cx) = cx.add_window_view(|window, cx| TestRoot {
        list: cx.new(|cx| NotificationList::new(window, cx)),
        other_focus: cx.focus_handle(),
    });
    let list = root.read_with(cx, |r, _| r.list.clone());

    list.update_in(cx, |list, window, cx| {
        list.push(
            Notification::info("a").id1::<FooKind>(1).autohide(false),
            window,
            cx,
        );
        list.push(
            Notification::info("b").id1::<FooKind>(2).autohide(false),
            window,
            cx,
        );
        list.push(
            Notification::info("plain").id::<FooKind>().autohide(false),
            window,
            cx,
        );
    });

    list.update_in(cx, |list, window, cx| {
        list.close(
            (TypeId::of::<FooKind>(), ElementId::from(1usize)),
            window,
            cx,
        );
    });
    flush_dismiss(cx);

    let remaining = ids(&list, cx);
    assert_eq!(remaining.len(), 2);
    assert!(remaining.contains(&NotificationId::IdAndElementId(
        TypeId::of::<FooKind>(),
        ElementId::from(2usize),
    )));
    assert!(remaining.contains(&NotificationId::Id(TypeId::of::<FooKind>())));
}

#[gpui::test]
fn system_click_activates_window_closes_toast_and_fires_on_click(cx: &mut TestAppContext) {
    cx.update(|cx| {
        cx.set_global(Theme::default());
        init(cx);
        cx.set_app_identity("com.example.test", "Test");
    });
    let (root, cx) = cx.add_window_view(|window, cx| TestRoot {
        list: cx.new(|cx| NotificationList::new(window, cx)),
        other_focus: cx.focus_handle(),
    });
    let list = root.read_with(cx, |r, _| r.list.clone());

    let clicked = Rc::new(std::cell::Cell::new(false));
    let on_click_flag = clicked.clone();
    list.update_in(cx, |list, window, cx| {
        list.push(
            Notification::info("message")
                .title("Title")
                .id::<FooKind>()
                .delivery(NotificationDelivery::InAppAndSystem)
                .autohide(false)
                .on_click(move |_, _, _| on_click_flag.set(true)),
            window,
            cx,
        );
    });
    cx.run_until_parked();
    assert_eq!(ids(&list, cx).len(), 1);
    assert_eq!(cx.shown_system_notifications().len(), 1);

    cx.simulate_system_notification_response(SystemNotificationResponse {
        tag: NotificationId::Id(TypeId::of::<FooKind>()).system_tag(),
        action_id: None,
    });
    cx.run_until_parked();

    assert!(clicked.get(), "on_click should fire on system response");
    flush_dismiss(cx);
    assert!(
        ids(&list, cx).is_empty(),
        "the in-app counterpart should be closed"
    );
}

#[gpui::test]
fn explicit_close_retracts_system_notification_but_autohide_does_not(cx: &mut TestAppContext) {
    cx.update(|cx| {
        cx.set_global(Theme::default());
        init(cx);
        cx.set_app_identity("com.example.test", "Test");
    });
    let (root, cx) = cx.add_window_view(|window, cx| TestRoot {
        list: cx.new(|cx| NotificationList::new(window, cx)),
        other_focus: cx.focus_handle(),
    });
    cx.update(|window, _| window.activate_window());
    let list = root.read_with(cx, |r, _| r.list.clone());

    // Autohide expiry leaves the system notification in the center.
    list.update_in(cx, |list, window, cx| {
        list.push(
            Notification::info("auto")
                .id::<FooKind>()
                .delivery(NotificationDelivery::InAppAndSystem),
            window,
            cx,
        );
    });
    cx.run_until_parked();
    cx.background_executor.advance_clock(Duration::from_secs(6));
    cx.run_until_parked();
    flush_dismiss(cx);
    assert!(
        ids(&list, cx).is_empty(),
        "the toast should have autohidden"
    );
    assert!(
        cx.dismissed_system_notifications().is_empty(),
        "autohide must not retract the system notification"
    );

    // An explicit close retracts it.
    list.update_in(cx, |list, window, cx| {
        list.push(
            Notification::info("manual")
                .id::<BarKind>()
                .delivery(NotificationDelivery::InAppAndSystem)
                .autohide(false),
            window,
            cx,
        );
    });
    cx.run_until_parked();
    list.update_in(cx, |list, window, cx| {
        list.close(TypeId::of::<BarKind>(), window, cx);
    });
    flush_dismiss(cx);
    assert_eq!(
        cx.dismissed_system_notifications(),
        vec![NotificationId::Id(TypeId::of::<BarKind>()).system_tag()]
    );
}
