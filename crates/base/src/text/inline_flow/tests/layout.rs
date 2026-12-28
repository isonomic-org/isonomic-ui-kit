use super::*;

#[test]
fn atomic_objects_wrap_and_share_a_baseline_at_multiple_font_sizes() {
    use super::super::super::inline::test_draw::in_prepaint;
    use super::super::super::inline::test_fonts::{BODY, WideMonoTextSystem};
    use gpui::TestApp;
    let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
    in_prepaint(&mut app, |window, cx| {
        for scale in [1., 1.5, 2.] {
            let style = TextStyle {
                font_family: BODY.into(),
                font_size: px(16. * scale).into(),
                ..Default::default()
            };
            let items = vec![
                MeasureItem::Text {
                    text: "中文 ".into(),
                    links: vec![],
                    highlights: vec![],
                },
                MeasureItem::Object {
                    text: "x²".into(),
                    id: 0,
                    renderer: Arc::new(|_, _, _| None),
                    style: Default::default(),
                },
                MeasureItem::Object {
                    text: "y²".into(),
                    id: 1,
                    renderer: Arc::new(|_, _, _| None),
                    style: Default::default(),
                },
                MeasureItem::Text {
                    text: " English".into(),
                    links: vec![],
                    highlights: vec![],
                },
            ];
            for width in [1., 30., 80., 500.] {
                let layout = layout_flow(
                    &items,
                    &[None, None, None, None],
                    &style,
                    Some(px(width)),
                    window,
                    cx,
                );
                let objects: Vec<_> = layout
                    .fragments
                    .iter()
                    .filter_map(|fragment| match fragment {
                        PositionedFragment::Object { origin, object, .. } => Some((origin, object)),
                        _ => None,
                    })
                    .collect();
                assert_eq!(objects.len(), 2);
                for (origin, object) in &objects {
                    assert!(object.metrics.size.width <= px(width));
                    assert!(origin.y >= px(0.));
                    assert!(origin.y + object.metrics.size.height <= layout.size.height);
                }
                if width == 500. {
                    assert_eq!(
                        objects[0].0.y + objects[0].1.metrics.baseline,
                        objects[1].0.y + objects[1].1.metrics.baseline
                    );
                }
            }
        }
    });
}

#[test]
fn inline_image_before_it_loads_keeps_a_compact_square() {
    let measured = image_size(None, None, None, px(20.), px(16.));

    assert_eq!(measured, size(px(15.), px(15.)));
}

#[test]
fn inline_image_wider_than_the_wrap_is_narrowed_to_it() {
    use super::super::super::inline::test_fonts::{BODY, WideMonoTextSystem};
    use gpui::{AbsoluteLength, Empty, TestApp};

    let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
    let mut window = app.open_window(|_, _| Empty);
    let style = TextStyle {
        font_family: BODY.into(),
        font_size: AbsoluteLength::Pixels(px(10.)),
        ..Default::default()
    };
    let items = vec![MeasureItem::Image {
        source: SharedUri::from("https://example.com/photo.png").into(),
        width: None,
        height: None,
    }];
    let image_sizes = vec![Some(size(px(200.), px(60.)))];

    let layout = window.update(|_, window, cx| {
        layout_flow(&items, &image_sizes, &style, Some(px(100.)), window, cx)
    });

    let image = layout
        .fragments
        .iter()
        .find_map(|fragment| match fragment {
            PositionedFragment::Image { size, .. } => Some(*size),
            _ => None,
        })
        .expect("the image is laid out as a fragment");
    assert_eq!(image, size(px(100.), px(30.)));
    assert!(
        layout.size.width <= px(100.),
        "flow width {:?} exceeds wrap width {:?}",
        layout.size.width,
        px(100.)
    );
}

/// Line breaking must see the width of an inline code span in its own
/// family. With a body-font-only wrapper the span below is measured at
/// half its shaped width, the line is kept whole, and the flow reports a
/// width past `wrap_width`.
#[test]
fn inline_code_near_the_wrap_width_does_not_overflow_the_flow() {
    use super::super::super::inline::test_fonts::{BODY, MONO, WideMonoTextSystem};
    use gpui::{AbsoluteLength, Empty, HighlightStyle, TestApp};

    let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
    let mut window = app.open_window(|_, _| Empty);

    let font_size = px(10.);
    let text_style = TextStyle {
        font_family: SharedString::from(BODY),
        font_size: AbsoluteLength::Pixels(font_size),
        ..Default::default()
    };
    let lead = SharedString::from("See ");
    let tail_text = " with code_span_here end";
    let code = tail_text.find("code_span_here").unwrap();
    let code_range = code..code + "code_span_here".len();
    let code_highlight = InlineHighlight {
        style: HighlightStyle::default(),
        font_family: Some(SharedString::from(MONO)),
        font_size_scale: None,
        code_style: None,
    };
    let items = vec![
        MeasureItem::Text {
            text: lead,
            links: vec![],
            highlights: vec![],
        },
        MeasureItem::Image {
            source: SharedUri::from("https://example.com/badge.png").into(),
            width: None,
            height: None,
        },
        MeasureItem::Text {
            text: SharedString::from(tail_text),
            links: vec![],
            highlights: vec![(code_range, code_highlight)],
        },
    ];
    let image_size = size(px(10.), px(10.));
    let image_sizes = vec![None, Some(image_size), None];
    // Body text, the image and the mono span fill the wrap width exactly;
    // the trailing "end" only fits if the span is under-measured.
    let wrap_width = WideMonoTextSystem::width_of("See  with  ", BODY, font_size)
        + image_size.width
        + WideMonoTextSystem::width_of("code_span_here", MONO, font_size);

    let layout = window.update(|_, window, cx| {
        layout_flow(
            &items,
            &image_sizes,
            &text_style,
            Some(wrap_width),
            window,
            cx,
        )
    });

    assert!(
        layout.size.width <= wrap_width,
        "flow width {:?} exceeds wrap width {:?}",
        layout.size.width,
        wrap_width
    );
    let mono_fragment_width = layout
        .fragments
        .iter()
        .find_map(|fragment| match fragment {
            PositionedFragment::Text { text, size, .. } if text.contains("code_span_here") => {
                Some(size.width)
            }
            _ => None,
        })
        .expect("the code span is laid out as a text fragment");
    assert!(
        mono_fragment_width >= WideMonoTextSystem::width_of("code_span_here", MONO, font_size),
        "the code span fragment is shaped in the mono family"
    );
    // The image sits vertically centred in its line, so line membership is
    // read off the text fragments only.
    let text_lines = layout
        .fragments
        .iter()
        .filter_map(|fragment| match fragment {
            PositionedFragment::Text { text, origin, .. } => Some((text.trim(), origin.y)),
            PositionedFragment::Image { .. } | PositionedFragment::Object { .. } => None,
        })
        .collect::<Vec<_>>();
    let first_y = text_lines[0].1;
    assert!(
        text_lines
            .iter()
            .any(|(text, y)| text.contains("code_span_here") && *y == first_y),
        "the span stays on the first line: {text_lines:?}"
    );
    assert!(
        text_lines
            .iter()
            .any(|(text, y)| *text == "end" && *y > first_y),
        "the trailing word wraps to a second line: {text_lines:?}"
    );
}
#[test]
fn long_inline_code_wraps_in_mixed_flow() {
    use super::super::super::inline::test_fonts::{BODY, MONO, WideMonoTextSystem};
    use gpui::{Empty, TestApp};
    let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
    let mut window = app.open_window(|_, _| Empty);
    let style = TextStyle {
        font_family: BODY.into(),
        font_size: AbsoluteLength::Pixels(px(10.)),
        ..Default::default()
    };
    for text in [
        "one two three four five six",
        "very_long_unbroken_identifier",
        "你好世界你好世界你好世界",
        "e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}e\u{301}",
    ] {
        let items = vec![
            MeasureItem::Image {
                source: SharedUri::from("https://example.com/icon.png").into(),
                width: None,
                height: None,
            },
            MeasureItem::Text {
                text: text.into(),
                links: vec![],
                highlights: vec![(
                    0..text.len(),
                    InlineHighlight {
                        font_family: Some(MONO.into()),
                        ..Default::default()
                    },
                )],
            },
        ];
        let image_sizes = vec![Some(size(px(10.), px(10.))), None];
        let layout = window.update(|_, window, cx| {
            layout_flow(&items, &image_sizes, &style, Some(px(100.)), window, cx)
        });
        assert!(layout.size.width <= px(100.), "{text:?}: {:?}", layout.size);
        let reconstructed: String = layout
            .fragments
            .iter()
            .filter_map(|fragment| match fragment {
                PositionedFragment::Text { text, .. } => Some(text.as_ref()),
                _ => None,
            })
            .collect();
        assert_eq!(reconstructed, text);
    }
}

/// An oversized code word counts its insets once per line, not once per
/// character, so it fills each line instead of wrapping at about half.
/// Insets wider than a character make the wrapper overfill a line, which
/// `line_ranges` then shrinks back to fit.
#[test]
fn long_inline_code_word_fills_each_line() {
    use super::super::super::inline::test_fonts::{BODY, MONO, WideMonoTextSystem};
    use gpui::{Empty, TestApp};

    let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
    let mut window = app.open_window(|_, _| Empty);
    let font_size = px(10.);
    let style = TextStyle {
        font_family: BODY.into(),
        font_size: AbsoluteLength::Pixels(font_size),
        ..Default::default()
    };
    let text = "0123456789abcdefghijklmnopqrstuvwxyz0123";
    let char_width = WideMonoTextSystem::width_of("0", MONO, font_size);

    for (code_style, padding) in [
        (None, px(INLINE_CODE_PADDING * 2.)),
        (Some(StyleRefinement::default().px(px(12.))), px(24.)),
    ] {
        let items = vec![MeasureItem::Text {
            text: text.into(),
            links: vec![],
            highlights: vec![(
                0..text.len(),
                InlineHighlight {
                    font_family: Some(MONO.into()),
                    font_size_scale: Some(1.),
                    code_style,
                    ..Default::default()
                },
            )],
        }];
        let wrap_width = char_width * 9. + padding;

        let layout = window.update(|_, window, cx| {
            layout_flow(&items, &[None], &style, Some(wrap_width), window, cx)
        });

        let lines = layout
            .fragments
            .iter()
            .filter_map(|fragment| match fragment {
                PositionedFragment::Text { text, .. } => Some(text.as_ref()),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(
            lines,
            ["012345678", "9abcdefgh", "ijklmnopq", "rstuvwxyz", "0123"],
            "padding {padding:?}"
        );
        assert!(layout.size.width <= wrap_width, "{:?}", layout.size);
    }
}

#[test]
fn inline_code_line_is_as_tall_as_a_plain_line_when_glyphs_overflow_it() {
    use super::super::super::inline::test_fonts::{BODY, MONO, WideMonoTextSystem};
    use gpui::{Empty, TestApp};

    let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
    let mut window = app.open_window(|_, _| Empty);
    let style = TextStyle {
        font_family: BODY.into(),
        font_size: AbsoluteLength::Pixels(px(40.)),
        line_height: px(30.).into(),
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
    // The 40px glyphs are taller than the 30px line. A plain text line
    // keeps the line height and lets them overflow, so a line with
    // inline code must not grow to fit them.
    window.update(|_, window, cx| {
        let layout = layout_flow(&items, &[None], &style, None, window, cx);
        assert_eq!(layout.size.height, window.pixel_snap(px(30.)));
    });
}
