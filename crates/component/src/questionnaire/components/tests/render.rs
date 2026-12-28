use super::*;

impl Render for QuestionnaireHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Questionnaire::new(&self.state)
            .size(px(480.))
            .child(
                QuestionnaireItem::new(&self.state, "choice")
                    .child(
                        QuestionnaireChoices::new(&self.state, "choice")
                            .child(QuestionnaireChoice::new(&self.state, "choice", "alpha")),
                    )
                    .child(QuestionnaireInput::new(&self.state, "choice")),
            )
            .child(
                QuestionnaireItem::new(&self.state, "first")
                    .child(
                        QuestionnaireChoices::new(&self.state, "first")
                            .child(QuestionnaireChoice::new(&self.state, "first", "alpha"))
                            .child(QuestionnaireChoice::new(&self.state, "first", "beta")),
                    )
                    .child(QuestionnaireInput::new(&self.state, "first")),
            )
            .child(
                QuestionnaireItem::new(&self.state, "second")
                    .child(QuestionnaireInput::new(&self.state, "second")),
            )
            .child(
                QuestionnaireActions::new(&self.state)
                    .child(QuestionnairePrevious::new(&self.state))
                    .child(
                        QuestionnaireSkip::new(&self.state)
                            .when(self.override_skip_margin, |this| this.ml(px(0.))),
                    )
                    .child(QuestionnaireNext::new(&self.state))
                    .child(QuestionnaireSubmit::new(&self.state)),
            )
    }
}

impl Render for ScaleHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let part_size = self.part_size;
        Questionnaire::new(&self.state)
            .with_size(self.root_size)
            .size(px(480.))
            .child(
                QuestionnaireItem::new(&self.state, "scale")
                    .when_some(part_size, |this, size| this.with_size(size))
                    .child(
                        QuestionnaireChoices::new(&self.state, "scale")
                            .when_some(part_size, |this, size| this.with_size(size))
                            .child(
                                div()
                                    .id("scale-choice")
                                    .debug_selector(|| "scale-choice".to_string())
                                    .child(
                                        QuestionnaireChoice::new(&self.state, "scale", "alpha")
                                            .when_some(part_size, |this, size| {
                                                this.with_size(size)
                                            }),
                                    ),
                            ),
                    ),
            )
    }
}

impl Render for ChooseHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let state = &self.state;
        let choice = |item: &'static str, value: &'static str| {
            div()
                .id(SharedString::from(format!("choice-{item}-{value}")))
                .debug_selector(move || format!("choice-{item}-{value}"))
                .child(QuestionnaireChoice::new(state, item, value))
        };
        Questionnaire::new(state)
            .size(px(480.))
            .child(
                QuestionnaireItem::new(state, "first").child(
                    QuestionnaireChoices::new(state, "first")
                        .child(choice("first", "alpha"))
                        .child(choice("first", "beta")),
                ),
            )
            .child(
                QuestionnaireItem::new(state, "second").child(
                    QuestionnaireChoices::new(state, "second")
                        .child(choice("second", "x"))
                        .child(choice("second", "y")),
                ),
            )
            .child(
                QuestionnaireItem::new(state, "third")
                    .child(
                        QuestionnaireChoices::new(state, "third").child(choice("third", "omega")),
                    )
                    .child(QuestionnaireInput::new(state, "third")),
            )
    }
}
