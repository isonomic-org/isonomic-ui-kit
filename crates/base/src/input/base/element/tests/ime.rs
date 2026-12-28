use super::*;

impl Render for ScaledTextareaHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child(
            div()
                .w(px(240.))
                .child(crate::input::Textarea::new(&self.0)),
        )
    }
}

impl Render for DecorationHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.0.clone())
    }
}

impl Render for RevealHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let input = self.input.clone();
        let show_input = self.show_input;
        list(self.list.clone(), move |ix, _, _| {
            if ix == 0 {
                div().h(px(180.)).into_any_element()
            } else {
                div()
                    .when(show_input, |this| this.child(input.clone()))
                    .into_any_element()
            }
        })
        .size_full()
    }
}

impl Render for TextareaHarness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.0.clone())
    }
}

impl Render for NestedTextarea {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        crate::ScrollBounce::new(
            "outer",
            &self.1,
            div()
                .id("outer-viewport")
                .w(px(240.))
                .h(px(300.))
                .overflow_y_scroll()
                .track_scroll(&self.1)
                .child(div().h(px(100.)))
                .child(div().h(px(120.)).child(self.0.clone()))
                .child(div().h(px(600.))),
        )
        .enabled(true)
    }
}

#[test]
fn decoration_color_is_stable_across_compositions() {
    // Each syntax run contributes an active style id, so the ids in a
    // composition change with the number of runs before the decoration.
    // GPUI folds those ids from a `HashSet`; with a syntax color and a
    // decoration color over the same bytes, the winner depends on hash
    // order. Varying the run count changes the active id pair, and an
    // identical composition must always produce the same color.
    let syntax_style = HighlightStyle {
        color: Some(gpui::blue()),
        ..Default::default()
    };
    let decoration = HighlightStyle {
        color: Some(gpui::red()),
        ..Default::default()
    };

    for run_count in 1..=512 {
        let syntax = (0..run_count)
            .map(|ix| (ix..ix + 1, syntax_style))
            .collect::<Vec<_>>();
        let decorated_at = run_count - 1;
        let styles = compose_decorations(
            syntax,
            [(decorated_at..decorated_at + 1, decoration)],
            0..run_count,
        )
        .unwrap();
        let decorated = styles
            .iter()
            .find(|(range, _)| range.contains(&decorated_at))
            .expect("decorated run");
        assert_eq!(
            decorated.1.color,
            Some(gpui::red()),
            "run_count = {run_count}"
        );
    }
}

#[test]
fn test_split_runs_preserve_ime_underline_across_highlight_boundaries() {
    let underline = UnderlineStyle {
        thickness: px(1.),
        color: Some(gpui::black()),
        wavy: false,
    };

    let runs = [0..4, 4..10]
        .into_iter()
        .flat_map(|range| {
            split_run_for_ime_underline(
                TextStyle::default().to_run(range.len()),
                range,
                Some(2..7),
                Some(underline),
            )
        })
        .collect::<Vec<_>>();

    assert_eq!(
        runs.iter()
            .map(|run| (run.len, run.underline.is_some()))
            .collect::<Vec<_>>(),
        vec![(2, false), (2, true), (3, true), (3, false)]
    );
}

#[test]
fn test_split_run_applies_ime_underline_without_highlighting() {
    let underline = UnderlineStyle {
        thickness: px(1.),
        color: Some(gpui::black()),
        wavy: false,
    };

    let runs = split_run_for_ime_underline(
        TextStyle::default().to_run(10),
        0..10,
        Some(2..7),
        Some(underline),
    );

    assert_eq!(
        runs.iter()
            .map(|run| (run.len, run.underline.is_some()))
            .collect::<Vec<_>>(),
        vec![(2, false), (5, true), (3, false)]
    );
    assert!(
        split_run_for_ime_underline(TextStyle::default().to_run(0), 0..0, None, None).is_empty()
    );
}

#[test]
fn test_masked_ime_underline_splits_on_mask_char_boundaries() {
    let underline = UnderlineStyle {
        thickness: px(1.),
        color: Some(gpui::black()),
        wavy: false,
    };
    let text = Rope::from("abcdef");
    let mask_len = MASK_CHAR.len_utf8();

    assert_eq!(
        ime_marked_display_range(&text, Some(4..6), false),
        Some(4..6)
    );
    assert_eq!(ime_marked_display_range(&text, None, true), None);
    assert_eq!(
        ime_marked_display_range(&text, Some(4..6), true),
        Some(4 * mask_len..6 * mask_len)
    );

    let display_text = MASK_CHAR.to_string().repeat(text.chars().count());
    let runs = split_run_for_ime_underline(
        TextStyle::default().to_run(display_text.len()),
        0..display_text.len(),
        ime_marked_display_range(&text, Some(4..6), true),
        Some(underline),
    );

    let mut offset = 0;
    for run in &runs {
        assert!(display_text.is_char_boundary(offset));
        offset += run.len;
    }
    assert_eq!(offset, display_text.len());
}
