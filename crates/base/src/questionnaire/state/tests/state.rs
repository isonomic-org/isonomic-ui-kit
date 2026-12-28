use super::*;

impl Harness {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let first_input = cx.new(|cx| InputState::new(window, cx));
        let second_input = cx.new(|cx| InputState::new(window, cx).default_value("initial draft"));
        let items = vec![
            QuestionnaireItemDefinition::new("first", "First question")
                .with_required(true)
                .with_choices([
                    QuestionnaireChoiceDefinition::new("a", "A"),
                    QuestionnaireChoiceDefinition::new("b", "B"),
                ])
                .with_input(QuestionnaireInputDefinition::new(
                    first_input.clone(),
                    "Another answer",
                )),
            QuestionnaireItemDefinition::new("second", "Second question")
                .with_multiple(true)
                .with_choices([
                    QuestionnaireChoiceDefinition::new("x", "X"),
                    QuestionnaireChoiceDefinition::new("y", "Y"),
                ])
                .with_input(QuestionnaireInputDefinition::new(
                    second_input.clone(),
                    "Another answer",
                ))
                .with_validator(|context| {
                    (context.answer().freeform().map(SharedString::as_ref) == Some("valid"))
                        .then_some(())
                        .ok_or_else(|| SharedString::from("Use the valid answer"))
                }),
            QuestionnaireItemDefinition::new("disabled", "Disabled").with_disabled(true),
        ];
        let state = cx.new(|cx| {
            QuestionnaireState::new(items, cx)
                .unwrap()
                .with_shortcuts(QuestionnaireShortcutMode::Letters)
        });
        let subscription = cx.subscribe(&state, |this, _, event, _| {
            this.events.push(event_name(event));
        });
        Self {
            state,
            first_input,
            second_input,
            events: Vec::new(),
            _subscription: subscription,
        }
    }
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

impl Render for ChooseHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}
