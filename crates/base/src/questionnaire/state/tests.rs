use gpui::{
    AppContext as _, Context, Entity, IntoElement, Render, TestAppContext, VisualTestContext, div,
};

use super::*;

struct Harness {
    state: Entity<QuestionnaireState>,
    first_input: Entity<InputState>,
    second_input: Entity<InputState>,
    events: Vec<&'static str>,
    _subscription: Subscription,
}

fn event_name(event: &QuestionnaireEvent) -> &'static str {
    match event {
        QuestionnaireEvent::CurrentItemChanged { .. } => "current",
        QuestionnaireEvent::AnswerChanged(_) => "answer",
        QuestionnaireEvent::Completed(_) => "completed",
        QuestionnaireEvent::Submit(_) => "submit",
    }
}

fn harness(
    cx: &mut TestAppContext,
) -> (
    Entity<Harness>,
    Entity<QuestionnaireState>,
    Entity<InputState>,
    Entity<InputState>,
    &mut VisualTestContext,
) {
    cx.update(crate::init);
    let (harness, cx) = cx.add_window_view(Harness::new);
    let (state, first_input, second_input) = harness.read_with(cx, |harness, _| {
        (
            harness.state.clone(),
            harness.first_input.clone(),
            harness.second_input.clone(),
        )
    });
    (harness, state, first_input, second_input, cx)
}

/// Two single-answer items around a multiple-answer one; `rejected` fails
/// validation on the first item.
struct ChooseHarness {
    state: Entity<QuestionnaireState>,
    input: Entity<InputState>,
    events: Vec<&'static str>,
    _subscription: Subscription,
}

fn choose_harness(
    cx: &mut TestAppContext,
) -> (
    Entity<ChooseHarness>,
    Entity<QuestionnaireState>,
    &mut VisualTestContext,
) {
    cx.update(crate::init);
    let (harness, cx) = cx.add_window_view(|window, cx| {
        let input = cx.new(|cx| InputState::new(window, cx));
        let items = vec![
            QuestionnaireItemDefinition::new("first", "First")
                .with_choices([
                    QuestionnaireChoiceDefinition::new("a", "A"),
                    QuestionnaireChoiceDefinition::new("b", "B"),
                    QuestionnaireChoiceDefinition::new("rejected", "Rejected"),
                    QuestionnaireChoiceDefinition::new("off", "Off").with_disabled(true),
                ])
                .with_input(QuestionnaireInputDefinition::new(input.clone(), "Other"))
                .with_validator(|context| {
                    (!context.answer().choices().iter().any(|c| c == "rejected"))
                        .then_some(())
                        .ok_or_else(|| SharedString::from("Pick another answer"))
                }),
            QuestionnaireItemDefinition::new("second", "Second")
                .with_multiple(true)
                .with_choices([
                    QuestionnaireChoiceDefinition::new("x", "X"),
                    QuestionnaireChoiceDefinition::new("y", "Y"),
                ]),
            QuestionnaireItemDefinition::new("third", "Third").with_choices([
                QuestionnaireChoiceDefinition::new("c", "C"),
                QuestionnaireChoiceDefinition::new("d", "D"),
            ]),
        ];
        let state = cx.new(|cx| QuestionnaireState::new(items, cx).unwrap());
        let subscription = cx.subscribe(&state, |this: &mut ChooseHarness, _, event, _| {
            this.events.push(event_name(event));
        });
        ChooseHarness {
            state,
            input,
            events: Vec::new(),
            _subscription: subscription,
        }
    });
    let state = harness.read_with(cx, |harness, _| harness.state.clone());
    (harness, state, cx)
}

fn choose(cx: &mut VisualTestContext, state: &Entity<QuestionnaireState>, item: &str, value: &str) {
    cx.update(|window, cx| {
        state
            .update(cx, |state, cx| state.choose(item, value, window, cx))
            .unwrap();
    });
}

fn current(cx: &mut VisualTestContext, state: &Entity<QuestionnaireState>) -> SharedString {
    cx.read(|cx| state.read(cx).current_item().unwrap().clone())
}

fn wait_out_hold(cx: &mut VisualTestContext) {
    cx.executor().advance_clock(CHOICE_CONFIRM_DELAY);
    cx.run_until_parked();
}

fn count(cx: &mut VisualTestContext, harness: &Entity<ChooseHarness>, name: &str) -> usize {
    cx.read(|cx| {
        harness
            .read(cx)
            .events
            .iter()
            .filter(|event| **event == name)
            .count()
    })
}

mod cases;
mod layout;
mod state;
