use super::*;

#[test]
fn inline_image_without_explicit_size_is_drawn_at_its_intrinsic_size() {
    let intrinsic_size = size(px(160.), px(40.));

    let measured = image_size(None, None, Some(intrinsic_size), px(20.), px(16.));

    assert_eq!(measured, intrinsic_size);
}

#[test]
fn inline_code_style_keeps_equal_size_prose_separate_and_measures_its_box() {
    use super::super::super::inline::test_fonts::{BODY, MONO, WideMonoTextSystem};
    use gpui::{Empty, HighlightStyle, TestApp, rems};
    let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
    let mut window = app.open_window(|_, _| Empty);
    for rem_size in [px(14.), px(28.)] {
        window.update(|_, window, cx| {
            window.set_rem_size(rem_size);
            let text_style = TextStyle {
                font_family: BODY.into(),
                font_size: rem_size.into(),
                ..Default::default()
            };
            let code_style = StyleRefinement::default()
                .text_size(rems(1.))
                .px(rems(0.25))
                .py(rems(0.125))
                .bg(gpui::red())
                .border_1()
                .border_color(gpui::blue())
                .rounded(rems(0.25));
            let highlight = InlineHighlight {
                font_family: Some(MONO.into()),
                font_size_scale: Some(0.875),
                code_style: Some(code_style.clone()),
                style: HighlightStyle {
                    background_color: Some(gpui::green()),
                    ..Default::default()
                },
            };
            let items = vec![MeasureItem::Text {
                text: "before code after".into(),
                links: vec![],
                highlights: vec![(7..11, highlight)],
            }];
            let layout = layout_flow(&items, &[None], &text_style, None, window, cx);
            assert_eq!(layout.fragments.len(), 3);
            for fragment in &layout.fragments {
                let PositionedFragment::Text {
                    text,
                    size,
                    font_size,
                    code_background,
                    ..
                } = fragment
                else {
                    panic!("expected text");
                };
                assert_eq!(*font_size, rem_size);
                if text.as_ref() == "code" {
                    let code = code_background.as_ref().expect("code box");
                    assert_eq!(code.style.background, code_style.background);
                    assert_eq!(code.style.border_color, Some(gpui::blue()));
                    assert_eq!(code.style.corner_radii, code_style.corner_radii);
                    assert_eq!(code.bounds.size.width, size.width);
                    assert_eq!(
                        size.width,
                        WideMonoTextSystem::width_of("code", MONO, rem_size)
                            + rem_size * 0.5
                            + px(2.)
                    );
                } else {
                    assert!(code_background.is_none());
                    assert_eq!(
                        size.width,
                        WideMonoTextSystem::width_of(text, BODY, rem_size)
                    );
                }
            }
            // The same insets must be included by wrapping, not just drawing.
            let wrap_width = WideMonoTextSystem::width_of("before ", BODY, rem_size)
                + WideMonoTextSystem::width_of("code", MONO, rem_size)
                + rem_size * 0.5
                + px(1.);
            let wrapped = layout_flow(&items, &[None], &text_style, Some(wrap_width), window, cx);
            assert!(wrapped.size.height > layout.size.height);
            assert!(wrapped.size.width <= wrap_width);
            let reconstructed = wrapped
                .fragments
                .iter()
                .filter_map(|fragment| match fragment {
                    PositionedFragment::Text { text, .. } => Some(text.as_ref()),
                    _ => None,
                })
                .collect::<String>();
            assert_eq!(reconstructed, "before code after");
        });
    }
}

#[test]
fn inline_code_size_is_relative_and_uses_the_native_body_baseline() {
    use super::super::super::inline::test_fonts::{BODY, MONO, WideMonoTextSystem};
    use gpui::{Empty, TestApp};

    let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
    let mut window = app.open_window(|_, _| Empty);
    // These are the 16px body size and the example-markdown preview's
    // 1.25x/1.5x inherited text-size zooms.
    for body_size in [16., 20., 24.] {
        let style = TextStyle {
            font_family: BODY.into(),
            font_size: AbsoluteLength::Pixels(px(body_size)),
            ..Default::default()
        };
        let items = vec![MeasureItem::Text {
            text: "a code z".into(),
            links: vec![],
            highlights: vec![(
                2..6,
                InlineHighlight {
                    font_family: Some(MONO.into()),
                    font_size_scale: Some(0.875),
                    ..Default::default()
                },
            )],
        }];
        window.update(|_, window, cx| {
            let layout = layout_flow(&items, &[None], &style, None, window, cx);
            let text_fragments = layout
                .fragments
                .iter()
                .filter_map(|fragment| match fragment {
                    PositionedFragment::Text {
                        text,
                        font_size,
                        origin,
                        size,
                        ..
                    } => Some((text.as_ref(), *font_size, origin.y, *size)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(text_fragments.len(), 3);
            assert_eq!(text_fragments[0].1, px(body_size));
            assert_eq!(text_fragments[1].0, "code");
            assert_eq!(text_fragments[1].1, px(body_size * 0.875));
            // The code run's box stays inside the line, so whatever it
            // paints over its box cannot reach a neighboring line.
            assert!(text_fragments[1].2 >= Pixels::ZERO);
            assert!(text_fragments[1].2 + text_fragments[1].3.height <= layout.size.height);
            assert_eq!(
                text_fragments[1].3.width,
                WideMonoTextSystem::width_of("code", MONO, px(body_size * 0.875))
                    + px(INLINE_CODE_PADDING * 2.)
            );

            // GPUI paints shaped lines with positive `LineLayout::descent`.
            // Derive the ordinary body glyph baseline directly from that
            // native-compatible shaped line, rather than `baseline_offset`,
            // whose FontMetrics descent is intentionally signed.
            let body_runs = text_runs(1, &style, &[]);
            let body_line = shape_line("a".into(), px(body_size), &body_runs, window);
            let body_line_height = plain_line_height(&style, window.rem_size(), window);
            let plain_body_baseline =
                (body_line_height - body_line.ascent - body_line.descent) / 2. + body_line.ascent;
            // The smaller code run fits inside the body line, so the
            // line must be exactly as tall as a plain one.
            assert_eq!(
                layout.size.height, body_line_height,
                "{body_size}px line height"
            );
            let mut painted_glyph_baseline = |fragment: &(&str, Pixels, Pixels, Size<Pixels>)| {
                let runs = if fragment.0 == "code" {
                    text_runs(
                        fragment.0.len(),
                        &style,
                        &[(
                            0..fragment.0.len(),
                            InlineHighlight {
                                font_family: Some(MONO.into()),
                                font_size_scale: Some(0.875),
                                ..Default::default()
                            },
                        )],
                    )
                } else {
                    text_runs(fragment.0.len(), &style, &[])
                };
                let shaped = shape_line(fragment.0.into(), fragment.1, &runs, window);
                fragment.2
                    + (fragment.3.height - shaped.ascent - shaped.descent) / 2.
                    + shaped.ascent
            };

            // `origin` is passed unchanged to Inline::paint_origin, so this
            // checks the first body glyph's painted row position, not only
            // the enclosing paragraph height. It must agree with a normal
            // body line and with the adjacent inline-code glyph baseline.
            assert_eq!(
                text_fragments[0].2,
                Pixels::ZERO,
                "{body_size}px body origin"
            );
            assert_eq!(
                painted_glyph_baseline(&text_fragments[0]),
                plain_body_baseline,
                "{body_size}px body glyph baseline"
            );
            assert_eq!(
                painted_glyph_baseline(&text_fragments[1]),
                plain_body_baseline,
                "{body_size}px code glyph baseline"
            );
        });
    }
}
