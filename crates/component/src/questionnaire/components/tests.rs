use super::*;
use gpui::{
    AppContext as _, Context, Element as _, Focusable as _, KeyDownEvent, Keystroke, Render,
    TestAppContext, VisualTestContext, accesskit, px,
};

use isonomic_ui_base::questionnaire::{
    QuestionnaireChoiceDefinition, QuestionnaireEvent, QuestionnaireInputDefinition,
    QuestionnaireItemDefinition, QuestionnaireShortcutMode,
};

struct QuestionnaireHarness {
    state: Entity<QuestionnaireState>,
    override_skip_margin: bool,
}

fn visual_harness(
    cx: &mut TestAppContext,
    items: Vec<QuestionnaireItemDefinition>,
    shortcuts: Option<QuestionnaireShortcutMode>,
) -> (&mut VisualTestContext, Entity<QuestionnaireState>) {
    cx.update(crate::init);
    let (view, cx) = cx.add_window_view(move |_, cx| {
        let state = cx.new(|cx| {
            let state = QuestionnaireState::new(items, cx).unwrap();
            match shortcuts {
                Some(shortcuts) => state.with_shortcuts(shortcuts),
                None => state,
            }
        });
        QuestionnaireHarness {
            state,
            override_skip_margin: false,
        }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let state = cx.update(|_, cx| view.read(cx).state.clone());
    cx.update(|window, cx| {
        let focus_handle = state.read(cx).focus_handle().clone();
        focus_handle.focus(window, cx);
    });
    (cx, state)
}

fn input_visual_harness(
    cx: &mut TestAppContext,
    multiple: bool,
) -> (&mut VisualTestContext, Entity<QuestionnaireState>) {
    cx.update(crate::init);
    let (view, cx) = cx.add_window_view(move |window, cx| {
        let input = cx.new(|cx| crate::input::InputState::new(window, cx));
        let state = cx.new(|cx| {
            QuestionnaireState::new(
                vec![
                    QuestionnaireItemDefinition::new("first", "First")
                        .with_required(true)
                        .with_multiple(multiple)
                        .with_choices([
                            QuestionnaireChoiceDefinition::new("alpha", "Alpha"),
                            QuestionnaireChoiceDefinition::new("beta", "Beta"),
                        ])
                        .with_input(QuestionnaireInputDefinition::new(input, "Other")),
                    QuestionnaireItemDefinition::new("second", "Second"),
                ],
                cx,
            )
            .unwrap()
        });
        QuestionnaireHarness {
            state,
            override_skip_margin: false,
        }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let state = cx.update(|_, cx| view.read(cx).state.clone());
    (cx, state)
}

fn actions_visual_harness(
    cx: &mut TestAppContext,
    override_skip_margin: bool,
) -> (&mut VisualTestContext, Entity<QuestionnaireState>) {
    cx.update(crate::init);
    let (view, cx) = cx.add_window_view(|_, cx| {
        let state = cx.new(|cx| {
            QuestionnaireState::new(
                vec![
                    QuestionnaireItemDefinition::new("first", "First").with_required(true),
                    QuestionnaireItemDefinition::new("second", "Second"),
                    QuestionnaireItemDefinition::new("third", "Third").with_required(true),
                ],
                cx,
            )
            .unwrap()
            .with_current_item("second")
            .unwrap()
        });
        QuestionnaireHarness {
            state,
            override_skip_margin,
        }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let state = cx.update(|_, cx| view.read(cx).state.clone());
    (cx, state)
}

fn focus_input(cx: &mut VisualTestContext, state: &Entity<QuestionnaireState>, item: &str) {
    cx.update(|window, cx| {
        let input = state.read(cx).input_state(item).unwrap();
        let focus_handle = input.read(cx).focus_handle(cx);
        focus_handle.focus(window, cx);
    });
}

fn simulate_key(cx: &mut VisualTestContext, key: &str, is_held: bool, simulate_ime: bool) {
    let os = cx.update(|_, cx| cx.platform_info().os);
    let mut keystroke = Keystroke::parse_with_os(key, os).unwrap();
    if simulate_ime {
        keystroke = keystroke.with_simulated_ime();
    }
    cx.simulate_event(KeyDownEvent {
        keystroke,
        is_held,
        prefer_character_input: false,
    });
}

struct ScaleHarness {
    state: Entity<QuestionnaireState>,
    root_size: Size,
    part_size: Option<Size>,
}

fn scale_harness(
    cx: &mut TestAppContext,
    root_size: Size,
    part_size: Option<Size>,
) -> gpui::Bounds<gpui::Pixels> {
    cx.update(crate::init);
    let (_view, cx) = cx.add_window_view(move |_, cx| {
        let state = cx.new(|cx| {
            QuestionnaireState::new(
                vec![
                    QuestionnaireItemDefinition::new("scale", "Scale")
                        .with_choice(QuestionnaireChoiceDefinition::new("alpha", "Alpha")),
                ],
                cx,
            )
            .unwrap()
        });
        ScaleHarness {
            state,
            root_size,
            part_size,
        }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.debug_bounds("scale-choice").expect("choice rendered")
}

/// A single-answer item, a multiple-answer item, then a last single-answer
/// item with a freeform input; each choice sits in a wrapper the test can
/// click by its debug selector.
struct ChooseHarness {
    state: Entity<QuestionnaireState>,
    submits: usize,
    _subscription: gpui::Subscription,
}

fn choose_harness(
    cx: &mut TestAppContext,
) -> (
    &mut VisualTestContext,
    Entity<ChooseHarness>,
    Entity<QuestionnaireState>,
) {
    cx.update(crate::init);
    let (view, cx) = cx.add_window_view(|window, cx| {
        let input = cx.new(|cx| crate::input::InputState::new(window, cx));
        let state = cx.new(|cx| {
            QuestionnaireState::new(
                vec![
                    QuestionnaireItemDefinition::new("first", "First").with_choices([
                        QuestionnaireChoiceDefinition::new("alpha", "Alpha"),
                        QuestionnaireChoiceDefinition::new("beta", "Beta"),
                    ]),
                    QuestionnaireItemDefinition::new("second", "Second")
                        .with_multiple(true)
                        .with_choices([
                            QuestionnaireChoiceDefinition::new("x", "X"),
                            QuestionnaireChoiceDefinition::new("y", "Y"),
                        ]),
                    QuestionnaireItemDefinition::new("third", "Third")
                        .with_choice(QuestionnaireChoiceDefinition::new("omega", "Omega"))
                        .with_input(QuestionnaireInputDefinition::new(input, "Other")),
                ],
                cx,
            )
            .unwrap()
            .with_shortcuts(QuestionnaireShortcutMode::Numbers)
        });
        let subscription = cx.subscribe(&state, |this: &mut ChooseHarness, _, event, _| {
            if matches!(event, QuestionnaireEvent::Submit(_)) {
                this.submits += 1;
            }
        });
        ChooseHarness {
            state,
            submits: 0,
            _subscription: subscription,
        }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let state = cx.update(|_, cx| view.read(cx).state.clone());
    cx.update(|window, cx| {
        let focus_handle = state.read(cx).focus_handle().clone();
        focus_handle.focus(window, cx);
    });
    (cx, view, state)
}

/// Past the hold a newly chosen single answer keeps before confirming.
fn wait_out_hold(cx: &mut VisualTestContext) {
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(200));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn click_choice(cx: &mut VisualTestContext, item: &str, value: &str) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let selector = Box::leak(format!("choice-{item}-{value}").into_boxed_str());
    let bounds = cx.debug_bounds(selector).expect("choice rendered");
    cx.simulate_click(bounds.center(), gpui::Modifiers::default());
}

fn press(cx: &mut VisualTestContext, key: &str) {
    let os = cx.update(|_, cx| cx.platform_info().os);
    let keystroke = Keystroke::parse_with_os(key, os).unwrap();
    cx.simulate_event(KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(gpui::KeyUpEvent { keystroke });
}

fn focus_choice(
    cx: &mut VisualTestContext,
    state: &Entity<QuestionnaireState>,
    item: &str,
    value: &str,
) {
    cx.update(|window, cx| {
        let focus_handle = state
            .read(cx)
            .choice_focus_handle(item, value)
            .unwrap()
            .clone();
        focus_handle.focus(window, cx);
    });
}

fn current(cx: &mut VisualTestContext, state: &Entity<QuestionnaireState>) -> SharedString {
    cx.update(|_, cx| state.read(cx).current_item().unwrap().clone())
}

fn choices(
    cx: &mut VisualTestContext,
    state: &Entity<QuestionnaireState>,
    item: &str,
) -> Vec<SharedString> {
    cx.update(|_, cx| state.read(cx).answer(item).unwrap().choices().to_vec())
}

mod cases;
mod render;
