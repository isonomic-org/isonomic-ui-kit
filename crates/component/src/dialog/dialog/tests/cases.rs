use super::*;

/// The clamp must not touch a dialog that already fits: the default width
/// and the tenth-of-the-viewport top offset are the documented contract.
#[gpui::test]
fn a_dialog_that_fits_keeps_its_default_width_and_top_offset(cx: &mut TestAppContext) {
    let cx = window(cx, size(px(1000.), px(800.)));
    open(cx, |dialog, _, _| dialog.title("Fits").child("body"));

    let bounds = surface(cx, 0);
    assert_eq!(bounds.size.width, px(480.));
    assert_eq!(bounds.origin.x, px(260.));
    assert_eq!(bounds.origin.y, px(80.));
}

/// A dialog wider and taller than the window must shrink to the viewport
/// instead of running off both edges. It also gives up the usual top
/// offset so that space is available to its content, while its footer
/// remains inside the surface rather than clipped below it.
#[gpui::test]
fn a_dialog_larger_than_the_window_stays_inside_it(cx: &mut TestAppContext) {
    let viewport = size(px(400.), px(300.));
    let cx = window(cx, viewport);
    open(cx, |dialog, _, _| {
        dialog
            .w(px(800.))
            .title("Too big")
            .child(div().h(px(1000.)).child("tall body"))
            .footer(div().h(px(32.)).debug_selector(|| "footer-probe".into()))
    });

    let bounds = surface(cx, 0);
    let footer = cx.debug_bounds("footer-probe").unwrap();
    let margin = px(16.);
    assert!(
        bounds.origin.x >= margin && bounds.right() <= viewport.width - margin,
        "the dialog ran off the sides: {bounds:?}"
    );
    assert!(
        bounds.bottom() <= viewport.height - margin,
        "the dialog ran off the bottom: {bounds:?}"
    );
    assert_eq!(bounds.origin.y, margin);
    assert!(
        footer.bottom() <= bounds.bottom(),
        "the footer was clipped below the dialog: footer {footer:?}, dialog {bounds:?}"
    );
}

/// A field that is the first or last thing in a dialog draws its edge and
/// focus ring just outside its box. The dialog's clips must leave room
/// for that above and below, or the field shows only its two sides.
#[gpui::test]
fn a_first_or_last_field_keeps_room_for_its_ring(cx: &mut TestAppContext) {
    let cx = window(cx, size(px(1000.), px(800.)));
    open(cx, |dialog, _, _| {
        dialog
            .child(div().h(px(32.)).debug_selector(|| "first-field".into()))
            .child(div().h(px(32.)).debug_selector(|| "last-field".into()))
    });

    let first = cx.debug_bounds("first-field").unwrap();
    let last = cx.debug_bounds("last-field").unwrap();
    for clip in ["dialog-clip", "dialog-body-clip"] {
        let clip = cx.debug_bounds(clip).unwrap();
        assert!(
            clip.top() <= first.top() - FOCUS_RING_WIDTH,
            "{clip:?} cuts the top of {first:?}"
        );
        assert!(
            clip.bottom() >= last.bottom() + FOCUS_RING_WIDTH,
            "{clip:?} cuts the bottom of {last:?}"
        );
    }
}

/// `Dialog::button_props` overrides only the fields it sets.
#[gpui::test]
fn dialog_button_props_merge_with_what_the_dialog_already_carries(cx: &mut TestAppContext) {
    let cx = window(cx, size(px(400.), px(300.)));
    cx.update(|_, cx| {
        let dialog = Dialog::new(cx)
            .button_props(DialogButtonProps::default().cancel_text("Keep"))
            .button_props(DialogButtonProps::default().ok_text("Delete"))
            .button_props(DialogButtonProps::default().ok_variant(ButtonVariant::Danger));

        assert_eq!(dialog.button_props.ok_text.as_deref(), Some("Delete"));
        assert_eq!(dialog.button_props.cancel_text.as_deref(), Some("Keep"));
        assert_eq!(dialog.button_props.ok_variant, Some(ButtonVariant::Danger));
    });
}

/// Each stacked dialog steps down 16px; the deepest one must still end
/// above the bottom margin.
#[gpui::test]
fn stacked_dialogs_each_fit_the_window(cx: &mut TestAppContext) {
    let viewport = size(px(400.), px(300.));
    let cx = window(cx, viewport);
    open(cx, |dialog, _, _| {
        dialog.title("First").child(div().h(px(1000.)))
    });
    open(cx, |dialog, _, _| {
        dialog.title("Second").child(div().h(px(1000.)))
    });

    let first = surface(cx, 0);
    let second = surface(cx, 1);
    assert_eq!(second.origin.y, first.origin.y + px(16.));
    assert!(first.bottom() <= viewport.height - px(16.), "{first:?}");
    assert!(second.bottom() <= viewport.height - px(16.), "{second:?}");
    assert!(second.size.height < first.size.height);
}

#[gpui::test]
fn test_dialog_entrance_builder(cx: &mut TestAppContext) {
    cx.update(crate::init);
    cx.update(|cx| {
        assert_eq!(Dialog::new(cx).props.entrance, DialogEntrance::SlideDown);
        for entrance in [
            DialogEntrance::SlideDown,
            DialogEntrance::Fade,
            DialogEntrance::FadeSlide,
            DialogEntrance::None,
        ] {
            assert_eq!(Dialog::new(cx).entrance(entrance).props.entrance, entrance);
        }
    });
}

/// Closing keeps the dialog mounted until the entrance plays back out, and
/// the dialog stops counting as active before it leaves the screen.
#[gpui::test]
fn closing_plays_the_entrance_backwards_before_the_dialog_unmounts(cx: &mut TestAppContext) {
    let cx = window(cx, size(px(1000.), px(800.)));
    cx.update(|_, cx| cx.set_reduce_motion(false));
    open(cx, |dialog, _, _| {
        dialog.title("Closing").child("body").margin_top(px(300.))
    });

    cx.background_executor.advance_clock(*ANIMATION_DURATION);
    frame(cx);
    cx.update(|window, cx| window.close_dialog(cx));
    frame(cx);
    // The exit starts from the resting position and the dialog is already
    // logically inactive, though it still paints.
    cx.update(|window, cx| {
        assert_eq!(WindowState::read(window, cx).active_dialogs.len(), 1);
        assert!(!window.has_active_dialog(cx));
    });
    assert_eq!(surface(cx, 0).top(), px(300.));

    // Halfway through, the surface has slid up between rest and the top.
    cx.background_executor
        .advance_clock(*ANIMATION_DURATION / 2);
    frame(cx);
    cx.update(|window, cx| assert_eq!(WindowState::read(window, cx).active_dialogs.len(), 1));
    let halfway = surface(cx, 0).top();
    assert!(
        halfway > px(0.) && halfway < px(300.),
        "the closing dialog should slide back up: {halfway:?}"
    );

    // Once the transition finishes the dialog leaves the window state.
    cx.background_executor
        .advance_clock(*ANIMATION_DURATION / 2 + Duration::from_millis(1));
    frame(cx);
    cx.update(|window, cx| {
        assert!(WindowState::read(window, cx).active_dialogs.is_empty());
        assert!(!window.has_active_dialog(cx));
    });
    assert!(cx.debug_bounds("dialog-0").is_none());
}

#[gpui::test]
fn a_dialog_is_named_after_its_text_title(cx: &mut TestAppContext) {
    let cx = window(cx, size(px(1000.), px(800.)));
    open(cx, |dialog, _, _| dialog.title("Rename chat").child("body"));
    assert_eq!(spoken_names(cx), [Some("Rename chat".to_string())]);
    open(cx, |dialog, _, _| {
        dialog
            .title(String::from("Members"))
            .accessibility_label("Members of Design")
    });
    let mut names = spoken_names(cx);
    names.sort();
    assert_eq!(
        names,
        [
            Some("Members of Design".to_string()),
            Some("Rename chat".to_string())
        ]
    );
}

#[gpui::test]
fn an_alert_is_named_after_its_text_title(cx: &mut TestAppContext) {
    let cx = window(cx, size(px(1000.), px(800.)));
    cx.update(|window, cx| {
        window.open_alert_dialog(cx, |alert, _, _| alert.title("Delete the file?"))
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(spoken_names(cx), [Some("Delete the file?".to_string())]);
}

#[gpui::test]
fn zero_theme_duration_closes_fade_entrances_immediately(cx: &mut TestAppContext) {
    for entrance in [DialogEntrance::Fade, DialogEntrance::FadeSlide] {
        let cx = window(cx, size(px(1000.), px(800.)));
        cx.update(|_, cx| {
            cx.set_reduce_motion(false);
            crate::Theme::update(cx, |theme| theme.motion.duration_normal = Duration::ZERO);
        });
        open(cx, move |dialog, _, _| {
            dialog.title("Immediate").child("body").entrance(entrance)
        });
        cx.update(|window, cx| window.close_dialog(cx));
        cx.update(|window, cx| {
            assert!(WindowState::read(window, cx).active_dialogs.is_empty());
            assert!(!window.has_active_dialog(cx));
        });
    }
}

/// Opening a new dialog while the previous one is leaving keeps both
/// mounted for the exit: the new dialog owns focus and survives it.
#[gpui::test]
fn reopening_during_the_exit_keeps_the_new_dialog(cx: &mut TestAppContext) {
    let cx = window(cx, size(px(1000.), px(800.)));
    cx.update(|_, cx| cx.set_reduce_motion(false));
    open(cx, |dialog, _, _| dialog.title("First").child("body"));
    cx.background_executor.advance_clock(*ANIMATION_DURATION);
    frame(cx);
    cx.update(|window, cx| window.close_dialog(cx));
    frame(cx);

    open(cx, |dialog, _, _| dialog.title("Second").child("body"));
    cx.update(|window, cx| {
        let state = WindowState::read(window, cx);
        assert_eq!(state.active_dialogs.len(), 2);
        assert!(state.active_dialogs[0].closing);
        assert!(!state.active_dialogs[1].closing);
        assert!(
            state.active_dialogs[1].focus_handle().is_focused(window),
            "the reopened dialog owns focus while the old one leaves"
        );
    });

    cx.background_executor
        .advance_clock(*ANIMATION_DURATION + Duration::from_millis(1));
    frame(cx);
    // The old dialog is gone and the new one moves up to its layer.
    frame(cx);
    cx.update(|window, cx| {
        let state = WindowState::read(window, cx);
        assert_eq!(state.active_dialogs.len(), 1);
        assert!(!state.active_dialogs[0].closing);
        assert!(state.active_dialogs[0].focus_handle().is_focused(window));
        assert!(window.has_active_dialog(cx));
    });
    assert_eq!(surface(cx, 0).top(), px(80.));
    assert!(cx.debug_bounds("dialog-1").is_none());
}

/// A dialog opened while the previous one is leaving takes the place of a
/// lone dialog, rather than stacking on the closing one and snapping into
/// place when its exit ends.
#[gpui::test]
fn a_closing_dialog_does_not_offset_the_next_one(cx: &mut TestAppContext) {
    for body_height in [px(40.), px(1000.)] {
        let cx = window(cx, size(px(1000.), px(800.)));
        cx.update(|_, cx| cx.set_reduce_motion(false));
        open(cx, |dialog, _, _| dialog.title("First").child("body"));
        cx.background_executor.advance_clock(*ANIMATION_DURATION);
        frame(cx);
        cx.update(|window, cx| window.close_dialog(cx));
        frame(cx);

        open(cx, move |dialog, _, _| {
            dialog
                .title("Second")
                .child(div().h(body_height))
                .entrance(DialogEntrance::None)
        });
        let during_exit = surface(cx, 1);

        cx.background_executor
            .advance_clock(*ANIMATION_DURATION + Duration::from_millis(1));
        frame(cx);
        frame(cx);
        assert!(cx.debug_bounds("dialog-1").is_none());
        assert_eq!(during_exit, surface(cx, 0));
    }
}

/// Closing the top of a stack only removes that dialog: the one below stays
/// mounted and becomes the active dialog for the duration of the exit.
#[gpui::test]
fn closing_the_top_dialog_leaves_the_one_below_mounted(cx: &mut TestAppContext) {
    let cx = window(cx, size(px(1000.), px(800.)));
    cx.update(|_, cx| cx.set_reduce_motion(false));
    open(cx, |dialog, _, _| dialog.title("First").child("body"));
    open(cx, |dialog, _, _| dialog.title("Second").child("body"));

    cx.background_executor.advance_clock(*ANIMATION_DURATION);
    frame(cx);
    cx.update(|window, cx| window.close_dialog(cx));
    frame(cx);
    cx.update(|window, cx| {
        assert_eq!(WindowState::read(window, cx).active_dialogs.len(), 2);
        assert!(window.has_active_dialog(cx));
    });
    assert!(
        cx.debug_bounds("dialog-0").is_some(),
        "the lower dialog stays"
    );
    assert!(
        cx.debug_bounds("dialog-1").is_some(),
        "the closing dialog still paints its exit"
    );

    cx.background_executor
        .advance_clock(*ANIMATION_DURATION + Duration::from_millis(1));
    frame(cx);
    cx.update(|window, cx| {
        assert_eq!(WindowState::read(window, cx).active_dialogs.len(), 1);
        assert!(window.has_active_dialog(cx));
    });
    assert!(cx.debug_bounds("dialog-0").is_some());
    assert!(cx.debug_bounds("dialog-1").is_none());
}

#[gpui::test]
fn zero_theme_duration_displays_fade_entrances_immediately(cx: &mut TestAppContext) {
    for entrance in [DialogEntrance::Fade, DialogEntrance::FadeSlide] {
        let cx = window(cx, size(px(1000.), px(800.)));
        cx.update(|_, cx| {
            cx.set_reduce_motion(false);
            crate::Theme::update(cx, |theme| theme.motion.duration_normal = Duration::ZERO);
        });
        open(cx, move |dialog, _, _| {
            dialog
                .title("Immediate")
                .child("body")
                .entrance(entrance)
                .margin_top(px(300.))
        });
        assert_eq!(surface(cx, 0).top(), px(300.));
    }
}

#[gpui::test]
fn alert_dialog_uses_the_same_entrance(cx: &mut TestAppContext) {
    for entrance in [
        DialogEntrance::SlideDown,
        DialogEntrance::Fade,
        DialogEntrance::FadeSlide,
        DialogEntrance::None,
    ] {
        let cx = window(cx, size(px(1000.), px(800.)));
        cx.update(|window, cx| {
            let alert = crate::dialog::AlertDialog::new(cx)
                .title("Alert")
                .entrance(entrance);
            assert_eq!(alert.build_surface(window, cx).props.entrance, entrance);
            window.open_alert_dialog(cx, move |alert, _, _| {
                alert.title("Alert").entrance(entrance)
            });
        });
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(surface(cx, 0).top(), px(80.));
    }
}

/// Closing fades the surface itself, not only the layer: the base host
/// paints in a deferred pass, where ancestor opacity no longer applies.
#[gpui::test]
fn closing_fades_the_dialog_surface(cx: &mut TestAppContext) {
    let cx = window(cx, size(px(1000.), px(800.)));
    cx.update(|_, cx| cx.set_reduce_motion(false));
    open(cx, |dialog, _, _| {
        dialog
            .title("Fading")
            .child("body")
            .margin_top(px(300.))
            .entrance(DialogEntrance::Fade)
    });
    cx.background_executor.advance_clock(*ANIMATION_DURATION);
    frame(cx);
    cx.update(|window, cx| window.close_dialog(cx));
    frame(cx);
    assert_eq!(
        surface_alpha(cx),
        1.0,
        "the exit should start fully visible"
    );

    cx.background_executor
        .advance_clock(Duration::from_millis(90));
    frame(cx);
    let alpha = surface_alpha(cx);
    assert!(
        alpha > 0.0 && alpha < 1.0,
        "the closing surface should fade, but its background is {alpha}"
    );
}

#[gpui::test]
fn closing_during_entrance_reverses_from_the_current_sample(cx: &mut TestAppContext) {
    for entrance in [
        DialogEntrance::SlideDown,
        DialogEntrance::Fade,
        DialogEntrance::FadeSlide,
    ] {
        let cx = window(cx, size(px(1000.), px(800.)));
        cx.update(|_, cx| cx.set_reduce_motion(false));
        open(cx, move |dialog, _, _| {
            dialog
                .title("Interrupted")
                .child("body")
                .margin_top(px(300.))
                .entrance(entrance)
        });
        cx.background_executor
            .advance_clock(Duration::from_millis(40));
        frame(cx);
        let before = surface(cx, 0);
        let alpha = surface_alpha(cx);
        assert!(alpha > 0. && alpha < 1.);
        cx.update(|window, cx| window.close_dialog(cx));
        frame(cx);
        assert_eq!(surface(cx, 0), before, "{entrance:?} jumped on close");
        assert!((surface_alpha(cx) - alpha).abs() < 0.001);
        cx.background_executor
            .advance_clock(Duration::from_millis(20));
        frame(cx);
        assert!(surface_alpha(cx) < alpha);
        assert!(surface(cx, 0).top() <= before.top());
    }
}
