use super::*;

#[test]
fn test_notification_builder() {
    let note = Notification::new()
        .title("title")
        .message("message")
        .with_type(NotificationType::Success)
        .placement(Anchor::BottomLeft)
        .delivery(NotificationDelivery::System)
        .autohide(false);
    assert_eq!(note.title, Some("title".into()));
    assert_eq!(note.message, Some("message".into()));
    assert!(matches!(note.type_, Some(NotificationType::Success)));
    assert_eq!(note.placement, Some(Anchor::BottomLeft));
    assert_eq!(note.delivery, Some(NotificationDelivery::System));
    assert!(!note.autohide);

    assert_eq!(Notification::new().delivery, None);
    assert_eq!(
        Notification::new().system().delivery,
        Some(NotificationDelivery::System)
    );
    assert_eq!(
        Notification::new().in_app_and_system().delivery,
        Some(NotificationDelivery::InAppAndSystem)
    );
}

#[test]
fn notification_delivery_includes() {
    assert!(NotificationDelivery::InApp.includes_in_app());
    assert!(!NotificationDelivery::InApp.includes_system());
    assert!(!NotificationDelivery::System.includes_in_app());
    assert!(NotificationDelivery::System.includes_system());
    assert!(NotificationDelivery::InAppAndSystem.includes_in_app());
    assert!(NotificationDelivery::InAppAndSystem.includes_system());
}

#[test]
fn system_tag_is_stable_and_namespaced() {
    let by_type = NotificationId::from(TypeId::of::<FooKind>());
    assert_eq!(
        by_type.system_tag(),
        NotificationId::from(TypeId::of::<FooKind>()).system_tag()
    );
    assert!(by_type.system_tag().starts_with(SYSTEM_TAG_PREFIX));

    let key1 = NotificationId::from((TypeId::of::<FooKind>(), ElementId::from(1usize)));
    let key2 = NotificationId::from((TypeId::of::<FooKind>(), ElementId::from(2usize)));
    assert_ne!(key1.system_tag(), key2.system_tag());
    assert_ne!(by_type.system_tag(), key1.system_tag());

    // Default (uuid) ids never collide, so they never replace each other.
    assert_ne!(
        Notification::new().id.system_tag(),
        Notification::new().id.system_tag()
    );
}

/// A notification sliding in at the top never passes over the title
/// bar, where it would take the clicks meant for the bar's buttons.
#[gpui::test]
fn a_notification_sliding_in_stays_clear_of_the_title_bar(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_global(Theme::default()));
    let (root, cx) = cx.add_window_view(|window, cx| TestRoot {
        list: cx.new(|cx| NotificationList::new(window, cx)),
        other_focus: cx.focus_handle(),
    });
    let list = root.read_with(cx, |root, _| root.list.clone());
    list.update_in(cx, |list, window, cx| {
        list.push(
            Notification::info("Update ready").autohide(false),
            window,
            cx,
        );
    });
    // The first frame of the slide, where the card is highest.
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let card = cx
        .debug_bounds("notification-card")
        .expect("the card is drawn");
    assert!(card.top() >= crate::TITLE_BAR_HEIGHT, "{card:?}");
}

#[gpui::test]
fn per_notification_placement_stacks_by_anchor(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_global(Theme::default()));
    let (root, cx) = cx.add_window_view(|window, cx| TestRoot {
        list: cx.new(|cx| NotificationList::new(window, cx)),
        other_focus: cx.focus_handle(),
    });
    cx.update(|window, _| window.activate_window());
    let list = root.read_with(cx, |root, _| root.list.clone());

    list.update_in(cx, |list, window, cx| {
        list.push(
            Notification::info("default")
                .id::<FooKind>()
                .autohide(false),
            window,
            cx,
        );
        list.push(
            Notification::info("bottom")
                .id::<BarKind>()
                .placement(Anchor::BottomLeft)
                .autohide(false),
            window,
            cx,
        );
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));

    let anchors = |list: &NotificationList| list.stacks.iter().map(|(a, _)| *a).collect::<Vec<_>>();
    assert_eq!(
        list.read_with(cx, |list, _| anchors(list)),
        [Anchor::TopRight, Anchor::BottomLeft]
    );

    // Dismissing the overridden notification prunes its stack.
    list.update_in(cx, |list, window, cx| {
        list.close(TypeId::of::<BarKind>(), window, cx);
    });
    flush_dismiss(cx);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(
        list.read_with(cx, |list, _| anchors(list)),
        [Anchor::TopRight]
    );
}

#[gpui::test]
fn closing_toast_stays_mounted_until_its_transition_finishes(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_global(Theme::default()));
    let (root, cx) = cx.add_window_view(|window, cx| TestRoot {
        list: cx.new(|cx| NotificationList::new(window, cx)),
        other_focus: cx.focus_handle(),
    });
    cx.update(|window, _| window.activate_window());
    let list = root.read_with(cx, |root, _| root.list.clone());

    list.update_in(cx, |list, window, cx| {
        list.push(
            Notification::info("closing")
                .id::<FooKind>()
                .autohide(false),
            window,
            cx,
        );
        list.close(TypeId::of::<FooKind>(), window, cx);
    });

    cx.background_executor
        .advance_clock(NOTIFICATION_EXIT_DURATION - Duration::from_millis(1));
    cx.run_until_parked();
    assert_eq!(ids(&list, cx).len(), 1);

    cx.background_executor
        .advance_clock(Duration::from_millis(1));
    cx.run_until_parked();
    assert!(ids(&list, cx).is_empty());
}

#[gpui::test]
fn lifecycle_clock_runs_only_while_a_notification_is_mounted(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_global(Theme::default()));
    let (root, cx) = cx.add_window_view(|window, cx| TestRoot {
        list: cx.new(|cx| NotificationList::new(window, cx)),
        other_focus: cx.focus_handle(),
    });
    cx.update(|window, _| window.activate_window());
    let list = root.read_with(cx, |root, _| root.list.clone());

    // A list that has never shown anything arms no timer.
    cx.background_executor.advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    assert!(!list.read_with(cx, |list, _| list.is_advancing));

    list.update_in(cx, |list, window, cx| {
        list.push(Notification::info("tick").id::<FooKind>(), window, cx);
    });
    assert!(list.read_with(cx, |list, _| list.is_advancing));

    // Autohide expiry plus the exit transition stops the clock with it.
    cx.background_executor
        .advance_clock(NOTIFICATION_TRANSITION_DURATION + Duration::from_secs(5));
    cx.run_until_parked();
    flush_dismiss(cx);
    assert!(ids(&list, cx).is_empty());
    assert!(!list.read_with(cx, |list, _| list.is_advancing));

    // A later notification restarts it.
    list.update_in(cx, |list, window, cx| {
        list.push(Notification::info("again").id::<BarKind>(), window, cx);
    });
    assert!(list.read_with(cx, |list, _| list.is_advancing));
    cx.background_executor
        .advance_clock(NOTIFICATION_TRANSITION_DURATION + Duration::from_secs(5));
    cx.run_until_parked();
    flush_dismiss(cx);
    assert!(ids(&list, cx).is_empty());
    assert!(!list.read_with(cx, |list, _| list.is_advancing));
}

#[gpui::test]
fn lifecycle_clock_rests_while_only_persistent_notifications_are_shown(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_global(Theme::default()));
    let (root, cx) = cx.add_window_view(|window, cx| TestRoot {
        list: cx.new(|cx| NotificationList::new(window, cx)),
        other_focus: cx.focus_handle(),
    });
    cx.update(|window, _| window.activate_window());
    let list = root.read_with(cx, |root, _| root.list.clone());

    list.update_in(cx, |list, window, cx| {
        list.push(
            Notification::info("first").id::<FooKind>().autohide(false),
            window,
            cx,
        );
        list.push(
            Notification::info("second").id::<BarKind>().autohide(false),
            window,
            cx,
        );
    });
    assert!(list.read_with(cx, |list, _| list.is_advancing));

    // Once both have entered, nothing is left to time.
    cx.background_executor
        .advance_clock(NOTIFICATION_TRANSITION_DURATION + NOTIFICATION_ADVANCE_INTERVAL);
    cx.run_until_parked();
    assert!(!list.read_with(cx, |list, _| list.is_advancing));
    assert_eq!(ids(&list, cx).len(), 2);

    // A programmatic close restarts the clock to finish the exit.
    list.update_in(cx, |list, window, cx| {
        list.close(TypeId::of::<FooKind>(), window, cx);
    });
    assert!(list.read_with(cx, |list, _| list.is_advancing));
    flush_dismiss(cx);
    assert_eq!(
        ids(&list, cx),
        [NotificationId::from(TypeId::of::<BarKind>())]
    );
    assert!(!list.read_with(cx, |list, _| list.is_advancing));

    // So does a dismiss requested by the notification itself.
    let note = list.read_with(cx, |list, _| list.notifications()[0].clone());
    note.update_in(cx, |note, window, cx| note.dismiss(window, cx));
    cx.run_until_parked();
    assert!(list.read_with(cx, |list, _| list.is_advancing));
    flush_dismiss(cx);
    assert!(ids(&list, cx).is_empty());
    assert!(!list.read_with(cx, |list, _| list.is_advancing));
}

#[gpui::test]
fn inactive_window_does_not_pause_autohide(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_global(Theme::default()));
    let (root, cx) = cx.add_window_view(|window, cx| TestRoot {
        list: cx.new(|cx| NotificationList::new(window, cx)),
        other_focus: cx.focus_handle(),
    });
    let list = root.read_with(cx, |root, _| root.list.clone());
    list.update_in(cx, |list, window, cx| {
        assert!(!window.is_window_active());
        list.push(Notification::info("background").id::<FooKind>(), window, cx);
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

    cx.background_executor
        .advance_clock(Duration::from_secs(5) + Duration::from_millis(50));
    cx.run_until_parked();
    assert_eq!(
        note.read_with(cx, |note, _| note.transition_status),
        ToastTransitionStatus::Ending
    );
}

#[gpui::test]
fn close_by_type_removes_id_and_all_id1_of_same_type(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_global(Theme::default()));
    let (root, cx) = cx.add_window_view(|window, cx| TestRoot {
        list: cx.new(|cx| NotificationList::new(window, cx)),
        other_focus: cx.focus_handle(),
    });
    let list = root.read_with(cx, |r, _| r.list.clone());

    list.update_in(cx, |list, window, cx| {
        list.push(
            Notification::info("plain").id::<FooKind>().autohide(false),
            window,
            cx,
        );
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
            Notification::info("bar").id::<BarKind>().autohide(false),
            window,
            cx,
        );
    });
    cx.run_until_parked();
    assert_eq!(ids(&list, cx).len(), 4);

    list.update_in(cx, |list, window, cx| {
        list.close_by_type(TypeId::of::<FooKind>(), window, cx);
    });
    flush_dismiss(cx);

    let remaining = ids(&list, cx);
    assert_eq!(
        remaining,
        vec![NotificationId::Id(TypeId::of::<BarKind>())],
        "only the BarKind notification should survive"
    );
}

#[gpui::test]
fn close_with_only_type_id_does_not_match_id1_entries(cx: &mut TestAppContext) {
    // The plain `close(TypeId)` form (used by the legacy code path) must keep
    // its narrow semantics: it only matches `NotificationId::Id`, not
    // `NotificationId::IdAndElementId`. The new `close_by_type` is the broad form.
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
    });

    list.update_in(cx, |list, window, cx| {
        list.close(TypeId::of::<FooKind>(), window, cx);
    });
    flush_dismiss(cx);

    assert_eq!(ids(&list, cx).len(), 1, "id1 entry should remain untouched");
}

#[gpui::test]
fn close_by_type_with_no_match_is_noop(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_global(Theme::default()));
    let (root, cx) = cx.add_window_view(|window, cx| TestRoot {
        list: cx.new(|cx| NotificationList::new(window, cx)),
        other_focus: cx.focus_handle(),
    });
    let list = root.read_with(cx, |r, _| r.list.clone());

    list.update_in(cx, |list, window, cx| {
        list.push(
            Notification::info("bar").id::<BarKind>().autohide(false),
            window,
            cx,
        );
    });

    list.update_in(cx, |list, window, cx| {
        list.close_by_type(TypeId::of::<FooKind>(), window, cx);
    });
    flush_dismiss(cx);

    assert_eq!(ids(&list, cx).len(), 1);
}

/// Applications may post their own system notifications; a response for
/// one of those must not be retracted or dispatched by the library.
#[gpui::test]
fn response_for_a_foreign_tag_is_ignored(cx: &mut TestAppContext) {
    cx.update(|cx| {
        init(cx);
        cx.set_app_identity("com.example.test", "Test");
    });
    cx.simulate_system_notification_response(SystemNotificationResponse {
        tag: "com.example.app/own-tag".into(),
        action_id: None,
    });
    cx.run_until_parked();
    assert!(cx.dismissed_system_notifications().is_empty());
}

#[gpui::test]
fn system_delivery_posts_to_center_without_in_app_toast(cx: &mut TestAppContext) {
    cx.update(|cx| {
        cx.set_global(Theme::default());
        init(cx);
        // The test platform drops posts until an identity is set,
        // mirroring Windows.
        cx.set_app_identity("com.example.test", "Test");
    });
    let (root, cx) = cx.add_window_view(|window, cx| TestRoot {
        list: cx.new(|cx| NotificationList::new(window, cx)),
        other_focus: cx.focus_handle(),
    });
    let list = root.read_with(cx, |r, _| r.list.clone());

    list.update_in(cx, |list, window, cx| {
        list.push(
            Notification::info("body text")
                .title("Title")
                .id::<FooKind>()
                .delivery(NotificationDelivery::System),
            window,
            cx,
        );
        // Message-only: the message becomes the system title.
        list.push(
            Notification::info("message only")
                .id::<BarKind>()
                .delivery(NotificationDelivery::System),
            window,
            cx,
        );
    });
    cx.run_until_parked();

    let shown = cx.shown_system_notifications();
    assert_eq!(shown.len(), 2);
    assert_eq!(
        shown[0].tag,
        NotificationId::Id(TypeId::of::<FooKind>()).system_tag()
    );
    assert_eq!(shown[0].title, "Title");
    assert_eq!(shown[0].body, "body text");
    assert_eq!(shown[1].title, "message only");
    assert_eq!(shown[1].body, "");
    assert!(ids(&list, cx).is_empty(), "no in-app toast should exist");

    // System-only notifications are still retractable through the
    // regular close path even though no toast entity exists.
    list.update_in(cx, |list, window, cx| {
        list.close(TypeId::of::<FooKind>(), window, cx);
    });
    assert_eq!(
        cx.dismissed_system_notifications(),
        vec![NotificationId::Id(TypeId::of::<FooKind>()).system_tag()]
    );
}
