use super::*;

#[test]
fn legacy_value_conversions_and_clamping_are_preserved() {
    assert_eq!(SliderValue::from(5.), SliderValue::Single(5.));
    assert_eq!(SliderValue::from((2., 8.)), SliderValue::Range(2., 8.));
    assert_eq!(SliderValue::from(2.0..8.0), SliderValue::Range(2., 8.));
    assert_eq!(
        SliderValue::Range(-1., 12.).clamp(0., 10.),
        SliderValue::Range(0., 10.)
    );
}

#[test]
fn legacy_linear_state_keeps_percentage_and_range_ordering() {
    let state = SliderState::new()
        .min(0.)
        .max(200.)
        .default_value((50., 150.));
    assert_eq!(state.value(), SliderValue::Range(50., 150.));
    assert_eq!(state.percentage(), 0.25..0.75);
}

#[test]
fn legacy_logarithmic_state_keeps_mapping() {
    let state = SliderState::new()
        .min(1.)
        .max(1000.)
        .scale(SliderScale::Logarithmic)
        .default_value(10.);
    let percentage = state.percentage().end;
    assert!((percentage - (1. / 3.)).abs() < 0.0001);
}

#[gpui::test]
fn a_track_without_room_keeps_the_value(cx: &mut gpui::TestAppContext) {
    let cx = cx.add_empty_window();
    let state = cx.new(|_| SliderState::new().step(0.).default_value(40.));
    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state.update_value_by_position(
                Axis::Horizontal,
                gpui::point(px(0.), px(0.)),
                false,
                window,
                cx,
            );
            assert_eq!(state.value(), SliderValue::Single(40.));
        });
    });
}

#[gpui::test]
fn a_disabled_thumb_marks_its_node_disabled(cx: &mut gpui::TestAppContext) {
    struct Thumb {
        state: Entity<SliderState>,
        disabled: bool,
    }

    impl Render for Thumb {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            SliderThumb::new(&self.state)
                .role(Role::Slider)
                .disabled(self.disabled)
        }
    }

    for disabled in [false, true] {
        let (_, cx) = cx.add_window_view(|_, cx| Thumb {
            state: cx.new(|_| SliderState::new()),
            disabled,
        });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let thumb = crate::test_support::snapshots(window)
                .into_iter()
                .find(|node| node.role() == Some(Role::Slider))
                .expect("a thumb node");
            assert_eq!(thumb.disabled(), disabled.then_some(true));
        });
    }
}

#[gpui::test]
fn a_slider_takes_focus_on_its_own_node(cx: &mut gpui::TestAppContext) {
    struct Focusable {
        state: Entity<SliderState>,
        focus: FocusHandle,
    }

    impl Render for Focusable {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Slider::new(&self.state).track_focus(&self.focus)
        }
    }

    let (view, cx) = cx.add_window_view(|_, cx| Focusable {
        state: cx.new(|_| SliderState::new()),
        focus: cx.focus_handle(),
    });
    cx.update(|window, cx| {
        let focus = view.read(cx).focus.clone();
        focus.focus(window, cx);
        window.draw(cx).clear(cx);
        let slider = crate::test_support::snapshots(window)
            .into_iter()
            .find(|node| node.role() == Some(Role::Slider))
            .expect("a slider node");
        assert_eq!(slider.focused(), Some(true));
    });
}

#[test]
fn keys_map_to_steps() {
    let key = |key: &'static str, axis, rtl| {
        key_delta(&Keystroke::parse(key).unwrap(), axis, rtl, 5., 100.)
    };
    for axis in [Axis::Horizontal, Axis::Vertical] {
        assert_eq!(key("right", axis, false), Some(5.));
        assert_eq!(key("left", axis, false), Some(-5.));
        assert_eq!(key("up", axis, false), Some(5.));
        assert_eq!(key("down", axis, false), Some(-5.));
        assert_eq!(key("pageup", axis, false), Some(50.));
        assert_eq!(key("pagedown", axis, false), Some(-50.));
        assert_eq!(key("home", axis, false), Some(-100.));
        assert_eq!(key("end", axis, false), Some(100.));
        assert_eq!(key("a", axis, false), None);
        assert_eq!(key("ctrl-right", axis, false), None);
        assert_eq!(key("shift-home", axis, false), None);
    }
    // Right to left turns only a horizontal slider's left and right.
    assert_eq!(key("right", Axis::Horizontal, true), Some(-5.));
    assert_eq!(key("left", Axis::Horizontal, true), Some(5.));
    assert_eq!(key("up", Axis::Horizontal, true), Some(5.));
    assert_eq!(key("right", Axis::Vertical, true), Some(5.));
}

#[gpui::test]
fn a_focused_slider_steps_on_keys_and_reports_each_step(cx: &mut gpui::TestAppContext) {
    struct Focusable {
        state: Entity<SliderState>,
        focus: FocusHandle,
        disabled: bool,
    }

    impl Render for Focusable {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Slider::new(&self.state)
                .track_focus(&self.focus)
                .disabled(self.disabled)
        }
    }

    let (view, cx) = cx.add_window_view(|_, cx| Focusable {
        state: cx.new(|_| SliderState::new().step(5.).default_value(50.)),
        focus: cx.focus_handle(),
        disabled: false,
    });
    let state = view.read_with(cx, |view, _| view.state.clone());
    let events = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    cx.update(|window, cx| {
        let events = events.clone();
        cx.subscribe(&state, move |_, event: &SliderEvent, _| {
            events.borrow_mut().push(match event {
                SliderEvent::Change(value) => ("change", value.end()),
                SliderEvent::Release(value) => ("release", value.end()),
            });
        })
        .detach();
        view.read(cx).focus.clone().focus(window, cx);
        window.draw(cx).clear(cx);
    });

    for (key, value) in [
        ("right", 55.),
        ("left", 50.),
        ("up", 55.),
        ("down", 50.),
        ("pageup", 100.),
        ("pagedown", 50.),
        ("home", 0.),
        ("end", 100.),
    ] {
        cx.simulate_keystrokes(key);
        assert_eq!(
            std::mem::take(&mut *events.borrow_mut()),
            [("change", value), ("release", value)],
            "{key}"
        );
    }
    // At its end, with a modifier, or disabled, a key reports nothing.
    cx.simulate_keystrokes("end ctrl-left");
    view.update(cx, |view, cx| {
        view.disabled = true;
        cx.notify();
    });
    cx.simulate_keystrokes("home");
    assert!(events.borrow().is_empty());
    assert_eq!(state.read_with(cx, |state, _| state.value().end()), 100.);
}

#[test]
fn min_can_be_set_above_the_default_max_before_max() {
    let state = SliderState::new().min(150.).max(200.).default_value(175.);
    assert_eq!(state.value(), SliderValue::Single(175.));
    assert_eq!(state.percentage(), 0.0..0.5);

    let state = SliderState::new()
        .default_value((160., 180.))
        .min(150.)
        .max(200.);
    assert_eq!(state.percentage(), 0.2..0.6);
}

#[test]
fn dragging_snaps_from_min() {
    // Steps count from `min`: 3 + 5k, not multiples of 5.
    assert_eq!(snap_to_step(9.4, 3., 100., 5.), 8.);
    assert_eq!(snap_to_step(11., 3., 100., 5.), 13.);
    // A step past the end stays inside the range.
    assert_eq!(snap_to_step(99., 3., 100., 5.), 98.);
    assert_eq!(snap_to_step(100., 0., 99., 10.), 99.);
    // A step that is not a positive finite number leaves the value continuous.
    assert_eq!(snap_to_step(42.5, 0., 100., 0.), 42.5);
    assert_eq!(snap_to_step(42.5, 0., 100., -5.), 42.5);
    assert_eq!(snap_to_step(42.5, 0., 100., f32::NAN), 42.5);
    assert_eq!(snap_to_step(42.5, 0., 100., f32::INFINITY), 42.5);
}

#[test]
fn accessibility_steps_land_on_the_step_grid() {
    assert_eq!(
        step_thumb(SliderValue::Single(33.), false, 10., 0., 100., 10.),
        SliderValue::Single(40.)
    );
    assert_eq!(
        step_thumb(SliderValue::Single(33.), false, -10., 0., 100., 10.),
        SliderValue::Single(20.)
    );
    assert_eq!(
        step_thumb(SliderValue::Single(33.), false, 0.5, 0., 100., 0.),
        SliderValue::Single(33.5),
        "a continuous slider does not snap"
    );
}

#[test]
fn a_continuous_slider_steps_by_a_hundredth_of_its_range() {
    for step in [0., -1., f32::NAN] {
        let state = SliderState::new().min(0.).max(200.).step(step);
        assert_eq!(state.accessibility_step(), 2., "step {step}");
    }
    assert_eq!(SliderState::new().step(5.).accessibility_step(), 5.);
}

#[test]
fn stepping_leaves_an_invalid_value_or_range_alone() {
    let nan = step_thumb(SliderValue::Single(f32::NAN), false, 1., 0., 100., 1.);
    assert!(nan.end().is_nan(), "a NaN value does not jump to max");
    assert_eq!(
        step_thumb(SliderValue::Single(50.), false, 1., 100., 0., 1.),
        SliderValue::Single(50.),
        "min above max"
    );
    assert_eq!(
        step_thumb(SliderValue::Range(60., 20.), true, 1., 0., 100., 1.),
        SliderValue::Range(60., 20.),
        "a reversed range"
    );
}

#[gpui::test]
fn a_drag_snaps_to_steps_counted_from_min(cx: &mut gpui::TestAppContext) {
    let (state, cx) = sized(SliderState::new().min(3.).max(103.).step(5.), cx);
    // 9 is between the steps 8 and 13, not next to 10.
    drag(&state, 6., false, cx);
    assert_eq!(
        state.read_with(cx, |state, _| state.value()),
        SliderValue::Single(8.)
    );
}

#[gpui::test]
fn a_right_to_left_slider_grows_from_the_right(cx: &mut gpui::TestAppContext) {
    let (state, cx) = sized(SliderState::new().step(25.), cx);
    cx.update(|_, cx| crate::LayoutDirection::Rtl.set_global(cx));
    // 30px from the left is 70px from the start edge on the right.
    drag(&state, 30., false, cx);
    assert_eq!(
        state.read_with(cx, |state, _| state.value()),
        SliderValue::Single(75.)
    );

    state.update_in(cx, |state, window, cx| {
        state.set_value((25., 75.), window, cx);
    });
    // The start thumb now sits on the right: a pointer near it moves it.
    let nearer_start = state.read_with(cx, |state, cx| {
        state.is_nearer_start(Axis::Horizontal, gpui::point(px(80.), px(0.)), cx)
    });
    assert!(nearer_start);
}

#[gpui::test]
fn a_dropped_thumb_stands_at_its_value(cx: &mut gpui::TestAppContext) {
    let (state, cx) = sized(SliderState::new().step(25.), cx);
    drag(&state, 30., false, cx);
    state.read_with(cx, |state, _| {
        assert_eq!(state.value(), SliderValue::Single(25.));
        assert_eq!(state.percentage(), 0.0..0.25);
    });

    state.update_in(cx, |state, window, cx| {
        state.set_value((25., 75.), window, cx);
    });
    drag(&state, 40., true, cx);
    drag(&state, 60., false, cx);
    state.read_with(cx, |state, _| {
        assert_eq!(state.value(), SliderValue::Range(50., 50.));
        assert_eq!(state.percentage(), 0.5..0.5);
    });
}

#[gpui::test]
fn a_zero_step_drags_continuously(cx: &mut gpui::TestAppContext) {
    for step in [0., -5., f32::NAN, f32::INFINITY] {
        let (state, cx) = sized(SliderState::new().step(step), cx);
        drag(&state, 30., false, cx);
        state.read_with(cx, |state, _| {
            let value = state.value().end();
            assert!((value - 30.).abs() < 1e-3, "step {step}: {value}");
            assert!((state.percentage().end - 0.3).abs() < 1e-5, "step {step}");
        });
    }
}

#[gpui::test]
fn an_accessibility_step_reports_a_change_then_a_release(cx: &mut gpui::TestAppContext) {
    let (state, cx) = sized(SliderState::new().default_value(99.), cx);
    let events = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    cx.update(|_, cx| {
        let events = events.clone();
        cx.subscribe(&state, move |_, event: &SliderEvent, _| {
            events.borrow_mut().push(match event {
                SliderEvent::Change(value) => ("change", value.end()),
                SliderEvent::Release(value) => ("release", value.end()),
            });
        })
        .detach();
    });
    let step = |delta: f32, cx: &mut gpui::VisualTestContext| {
        state.update_in(cx, |state, window, cx| {
            state.step_thumb(false, delta, window, cx)
        })
    };
    step(1., cx);
    assert_eq!(&*events.borrow(), &[("change", 100.), ("release", 100.)]);
    assert_eq!(state.read_with(cx, |state, _| state.value().end()), 100.);
    // At its end the step changes nothing and reports nothing.
    step(1., cx);
    assert_eq!(events.borrow().len(), 2);
    step(-1., cx);
    assert_eq!(events.borrow()[2..], [("change", 99.), ("release", 99.)]);
}

#[gpui::test]
fn an_accessibility_step_leaves_an_invalid_value_alone(cx: &mut gpui::TestAppContext) {
    let cases = [
        SliderState::new().default_value(f32::NAN),
        SliderState::new().default_value((60., 20.)),
    ];
    for state in cases {
        let (state, cx) = sized(state, cx);
        let before = state.read_with(cx, |state, _| state.value());
        let changes = std::rc::Rc::new(std::cell::Cell::new(0));
        cx.update(|_, cx| {
            let changes = changes.clone();
            cx.subscribe(&state, move |_, _: &SliderEvent, _| {
                changes.set(changes.get() + 1)
            })
            .detach();
        });
        for start in [false, true] {
            state.update_in(cx, |state, window, cx| {
                state.step_thumb(start, 1., window, cx)
            });
        }
        let after = state.read_with(cx, |state, _| state.value());
        assert_eq!(
            (after.start().to_bits(), after.end().to_bits()),
            (before.start().to_bits(), before.end().to_bits()),
            "{before:?} became {after:?}"
        );
        assert_eq!(changes.get(), 0, "{before:?} reported a change");
    }
}

#[gpui::test]
fn an_accessibility_step_keeps_a_range(cx: &mut gpui::TestAppContext) {
    let (state, cx) = sized(SliderState::new().default_value((20., 60.)), cx);
    let step = |start: bool, delta: f32, cx: &mut gpui::VisualTestContext| {
        state.update_in(cx, |state, window, cx| {
            state.step_thumb(start, delta, window, cx)
        });
        state.read_with(cx, |state, _| state.value())
    };
    assert_eq!(step(false, 1., cx), SliderValue::Range(20., 61.));
    assert_eq!(step(true, 5., cx), SliderValue::Range(25., 61.));
    assert_eq!(
        step(true, 100., cx),
        SliderValue::Range(61., 61.),
        "a thumb stops at the other"
    );
}

#[gpui::test]
fn a_continuous_slider_reports_a_usable_step(cx: &mut gpui::TestAppContext) {
    use gpui::{Element as _, accesskit, canvas};
    use std::{cell::Cell, rc::Rc};

    struct Probe(Rc<Cell<Option<f64>>>);

    impl Render for Probe {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let reported = self.0.clone();
            canvas(
                move |_, window, cx| {
                    let state = cx.new(|_| SliderState::new().step(0.));
                    let element = Slider::new(&state).render(window, cx).into_element();
                    let mut node = accesskit::Node::new(Role::Slider);
                    element.write_a11y_info(&mut node);
                    reported.set(node.numeric_value_step());
                },
                |_, _, _, _| {},
            )
        }
    }

    let reported = Rc::new(Cell::new(None));
    let (_, cx) = cx.add_window_view({
        let reported = reported.clone();
        move |_, _| Probe(reported)
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(reported.get(), Some(1.), "a hundredth of 0..100");
}

#[test]
#[should_panic(expected = "`min` must be greater than 0")]
fn legacy_logarithmic_validation_is_preserved() {
    let _ = SliderState::new().scale(SliderScale::Logarithmic);
}
