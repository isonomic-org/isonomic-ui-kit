use super::*;

#[test]
fn accessibility_steps_move_only_the_stepped_thumb() {
    assert_eq!(
        step_thumb(SliderValue::Range(20., 60.), false, 1., 0., 100., 1.),
        SliderValue::Range(20., 61.)
    );
    assert_eq!(
        step_thumb(SliderValue::Range(20., 20.), false, -1., 0., 100., 1.),
        SliderValue::Range(20., 20.),
        "the end never passes the start"
    );
    assert_eq!(
        step_thumb(SliderValue::Single(99.5), false, 1., 0., 100., 1.),
        SliderValue::Single(100.)
    );
    assert_eq!(
        step_thumb(SliderValue::Range(20., 60.), true, -1., 0., 100., 1.),
        SliderValue::Range(19., 60.)
    );
    assert_eq!(
        step_thumb(SliderValue::Range(60., 60.), true, 1., 0., 100., 1.),
        SliderValue::Range(60., 60.),
        "the start never passes the end"
    );
}

impl Render for Holder {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

#[gpui::test]
fn accessibility_set_value_moves_the_reported_thumb(cx: &mut gpui::TestAppContext) {
    let (state, cx) = sized(SliderState::new().step(5.).default_value((20., 60.)), cx);
    let events = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    cx.update(|_, cx| {
        let events = events.clone();
        cx.subscribe(&state, move |_, event: &SliderEvent, _| {
            events.borrow_mut().push(match event {
                SliderEvent::Change(value) => ("change", *value),
                SliderEvent::Release(value) => ("release", *value),
            });
        })
        .detach();
    });
    let set = |target, cx: &mut gpui::VisualTestContext| {
        state.update_in(cx, |state, window, cx| {
            state.handle_accessibility_set_value(
                Some(&ActionData::NumericValue(target)),
                window,
                cx,
            );
        });
    };
    set(72., cx);
    set(72., cx);
    set(f64::NAN, cx);
    set(10., cx);
    assert_eq!(
        &*events.borrow(),
        &[
            ("change", SliderValue::Range(20., 70.)),
            ("release", SliderValue::Range(20., 70.)),
            ("change", SliderValue::Range(20., 20.)),
            ("release", SliderValue::Range(20., 20.)),
        ]
    );
}
