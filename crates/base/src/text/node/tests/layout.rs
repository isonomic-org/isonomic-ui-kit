use super::*;

#[test]
fn custom_inline_inherits_marks_and_resolves_link_references() {
    use gpui::{Empty, TestApp};
    let mut app = TestApp::new();
    let mut window = app.open_window(|_, _| Empty);
    window.update(|_, _, cx| {
        cx.set_global(crate::Theme::default());
        let mut node_cx = NodeContext::default();
        let mut mark = TextMark::default().bold();
        mark.italic = true;
        mark.strikethrough = true;
        mark.link = Some(LinkMark {
            identifier: Some("ref".into()),
            ..Default::default()
        });
        node_cx.link_refs.insert(
            "ref".into(),
            LinkMark {
                url: "https://example.com".into(),
                ..Default::default()
            },
        );
        let paragraph = Paragraph {
            children: vec![
                InlineNode::custom(MarkdownNode::new("test", ()).text("x"))
                    .marks(vec![(0..1, mark)]),
            ],
            ..Default::default()
        };
        let items = paragraph.inline_flow_items(None, &[], &[], &node_cx, cx);
        let InlineFlowItem::Object { style, link, .. } = &items[0] else {
            panic!()
        };
        assert_eq!(style.font_weight, Some(FontWeight::BOLD));
        assert_eq!(style.font_style, Some(FontStyle::Italic));
        assert!(style.strikethrough.is_some());
        assert_eq!(link.as_ref().unwrap().url.as_ref(), "https://example.com");
    });
}

#[test]
fn table_column_uses_prepared_inline_metrics_after_resource_update() {
    use crate::text::InlineElement;
    use crate::text::inline::test_draw::in_prepaint;
    use gpui::{Image, ImageFormat, TestApp};
    let mut app = TestApp::new();
    let width = Arc::new(std::sync::atomic::AtomicUsize::new(400));
    let render_width = width.clone();
    let mut node_cx = NodeContext::default();
    node_cx.markdown_extensions = Arc::new(MarkdownExtensions::default().plugin(
        crate::text::markdown_ext::TestInlinePlugin::new("test").render_with(move |_, _, _, _| {
            Some(
                InlineElement::new(
                    gpui::img(Arc::new(Image::from_bytes(
                        ImageFormat::Svg,
                        b"<svg/>".to_vec(),
                    )))
                    .w(px(
                        render_width.load(std::sync::atomic::Ordering::Relaxed) as f32
                    ))
                    .h(px(20.)),
                )
                .with_baseline(px(15.)),
            )
        }),
    ));
    let table = table_of(
        vec![
            vec![plain_cell("ordinary text")],
            vec![TableCell {
                children: Paragraph {
                    children: vec![InlineNode::custom(MarkdownNode::new("test", ()).text("x"))],
                    ..Default::default()
                },
                width: None,
            }],
        ],
        vec![],
    );
    in_prepaint(&mut app, move |window, cx| {
        let mut cached = None;
        for expected in [400, 600, 10, 400] {
            width.store(expected, std::sync::atomic::Ordering::Relaxed);
            let measured = measure_table_columns(&table, 1, &node_cx, window, cx)[0];
            let current = cached_column_widths(&table);
            assert_eq!(
                measured,
                current.widths[0].max(expected as f32 + CELL_PAD_PX)
            );
            assert_eq!(current.custom_cells, vec![(1, 0)]);
            if let Some(cached) = cached.replace(current.clone()) {
                assert!(Arc::ptr_eq(&cached, &current));
            }
        }
    });
}

#[test]
fn blockquote_typography_reaches_nested_table_measurement() {
    use crate::text::inline::test_draw::in_prepaint;
    use crate::text::inline::test_fonts::{BODY, MONO, WideMonoTextSystem};
    use gpui::TestApp;

    let quote = BlockNode::Blockquote {
        children: vec![BlockNode::Table(table_of(
            vec![vec![plain_cell("0123456789")]],
            vec![],
        ))],
        span: None,
    };
    let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
    in_prepaint(&mut app, move |window, cx| {
        cx.set_global(crate::Theme::default());
        window.with_text_style(
            Some(
                StyleRefinement::default()
                    .font_family(BODY)
                    .text_size(px(15.))
                    .text,
            ),
            |window| {
                for (refinement, expected_width) in [
                    (StyleRefinement::default(), 94.),
                    (
                        StyleRefinement::default()
                            .font_family(MONO)
                            .text_size(px(30.))
                            .font_weight(FontWeight::BOLD),
                        199.,
                    ),
                ] {
                    let node_cx = NodeContext {
                        style: Arc::new(TextViewStyle::default().with_blockquote_style(refinement)),
                        body_font_size: px(15.),
                        ..Default::default()
                    };
                    quote.render_block(NodeRenderOptions::default(), &node_cx, window, cx);
                    let BlockNode::Blockquote { children, .. } = &quote else {
                        unreachable!()
                    };
                    let BlockNode::Table(table) = &children[0] else {
                        unreachable!()
                    };
                    // Ten glyphs at the table's 14px size, plus 24px cell padding.
                    assert_eq!(cached_column_widths(table).widths, vec![expected_width]);
                }
            },
        );
    });
}

#[test]
fn block_surface_typography_reaches_nested_table_measurement() {
    use crate::text::MarkdownExtensions;
    use crate::text::inline::test_draw::in_prepaint;
    use crate::text::inline::test_fonts::{BODY, MONO, WideMonoTextSystem};
    use gpui::TestApp;

    let surface = BlockNode::Surface {
        name: "large".into(),
        children: vec![BlockNode::Table(table_of(
            vec![vec![plain_cell("0123456789")]],
            vec![],
        ))],
        span: None,
    };
    let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
    in_prepaint(&mut app, move |window, cx| {
        cx.set_global(crate::Theme::default());
        window.with_text_style(
            Some(
                StyleRefinement::default()
                    .font_family(BODY)
                    .text_size(px(15.))
                    .text,
            ),
            |window| {
                let node_cx = NodeContext {
                    body_font_size: px(15.),
                    markdown_extensions: Arc::new(MarkdownExtensions::default().block_surface(
                        "large",
                        |_, _| {
                            div()
                                .font_family(MONO)
                                .text_size(px(30.))
                                .font_weight(FontWeight::BOLD)
                        },
                    )),
                    ..Default::default()
                };
                surface.render_block(NodeRenderOptions::default(), &node_cx, window, cx);
                let BlockNode::Surface { children, .. } = &surface else {
                    unreachable!()
                };
                let BlockNode::Table(table) = &children[0] else {
                    unreachable!()
                };
                // The same as a blockquote with this text style.
                assert_eq!(cached_column_widths(table).widths, vec![199.]);
            },
        );
    });
}

#[test]
fn table_columns_cache_preserves_plain_widths_and_clones() {
    use crate::text::inline::test_draw::in_prepaint;
    use crate::text::inline::test_fonts::{BODY, WideMonoTextSystem, record_shaped_lines};
    use gpui::{Refineable as _, TestApp, TextStyle};

    let long = "é界".repeat(2048);
    let table = table_of(
        vec![
            vec![plain_cell(&format!(" \t{long} \nshort\n ")), plain_cell("")],
            vec![plain_cell("short")],
            vec![],
            vec![plain_cell(""), plain_cell("a\nabcdefghijklmnop")],
        ],
        vec![],
    );
    let uncached = table.clone();
    let node_cx = NodeContext::default();
    let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
    let (table, node_cx, cached) = in_prepaint(&mut app, move |window, cx| {
        window.set_rem_size(px(20.));
        let style = TextStyle {
            font_family: BODY.into(),
            font_size: rems(1.).into(),
            ..Default::default()
        };
        let cached = window.with_text_style(Some(style.subtract(&Default::default())), |window| {
            let (widths, shaped) =
                record_shaped_lines(|| measure_table_columns(&table, 2, &node_cx, window, cx));
            assert_eq!(widths, vec![40960. + CELL_PAD_PX + CELL_BORDER_PX, 184.]);
            assert!(shaped.iter().any(|line| line == &long));
            assert_eq!(
                table, uncached,
                "derived widths do not change table equality"
            );
            assert!(uncached.column_widths_cache.0.lock().unwrap().is_none());

            let cached = cached_column_widths(&table);
            let cloned = table.clone();
            for same in [&table, &cloned] {
                let (again, shaped) =
                    record_shaped_lines(|| measure_table_columns(same, 2, &node_cx, window, cx));
                assert_eq!(again, widths);
                assert!(shaped.is_empty());
                assert!(Arc::ptr_eq(&cached, &cached_column_widths(same)));
            }

            // A different column count changes which cells draw borders.
            assert_eq!(
                measure_table_columns(&cloned, 3, &node_cx, window, cx),
                vec![widths[0], widths[1] + CELL_BORDER_PX, CELL_MIN_PX]
            );
            assert!(!Arc::ptr_eq(&cached, &cached_column_widths(&cloned)));
            assert!(Arc::ptr_eq(&cached, &cached_column_widths(&table)));
            assert!(measure_table_columns(&Table::default(), 0, &node_cx, window, cx).is_empty());
            cached
        });
        (table, node_cx, cached)
    });
    // A parsed table can be rendered in another window. Do not reuse a
    // pixel-width cache from a different window's text system.
    in_prepaint(&mut app, move |window, cx| {
        window.set_rem_size(cached.rem_size);
        window.with_text_style(
            Some(cached.text_styles.body.subtract(&Default::default())),
            |window| {
                measure_table_columns(&table, 2, &node_cx, window, cx);
                assert!(!Arc::ptr_eq(&cached, &cached_column_widths(&table)));
            },
        );
    });
}

#[test]
fn table_columns_cache_tracks_typography() {
    use crate::text::inline::test_draw::in_prepaint;
    use crate::text::inline::test_fonts::{BODY, MONO, WideMonoTextSystem};
    use gpui::{Refineable as _, TestApp, TextStyle};

    let code = "0123456789";
    let mut paragraph = Paragraph::default();
    paragraph.push(InlineNode::new(code).marks(vec![(0..code.len(), TextMark::default().code())]));
    let table = table_of(
        vec![vec![
            plain_cell(code),
            TableCell {
                children: paragraph,
                width: None,
            },
        ]],
        vec![],
    );
    let base = TextStyle {
        font_family: BODY.into(),
        font_size: rems(1.).into(),
        ..Default::default()
    };
    let mut larger = base.clone();
    larger.font_size = rems(2.).into();
    let mut bold = base.clone();
    bold.font_weight = FontWeight::BOLD;
    let mut mono = base.clone();
    mono.font_family = MONO.into();
    let normal_code = HighlightStyle::default();
    let bold_code = HighlightStyle {
        font_weight: Some(FontWeight::BOLD),
        ..Default::default()
    };
    let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
    in_prepaint(&mut app, move |window, cx| {
        let mut previous = None;
        for (style, rem_size, family, inline_code, expected) in [
            (base.clone(), 20., MONO, normal_code, [125., 207.]),
            (base.clone(), 30., MONO, normal_code, [175., 294.5]),
            (larger, 20., MONO, normal_code, [225., 382.]),
            (bold, 20., MONO, normal_code, [175., 250.75]),
            (mono, 20., MONO, normal_code, [225., 207.]),
            (base.clone(), 20., MONO, normal_code, [125., 207.]),
            (base.clone(), 20., BODY, normal_code, [125., 119.5]),
            (base.clone(), 20., MONO, normal_code, [125., 207.]),
            (base, 20., MONO, bold_code, [125., 250.75]),
        ] {
            let mut theme = crate::Theme::default();
            theme.tokens.typography.mono = family.into();
            cx.set_global(theme);
            window.set_rem_size(px(rem_size));
            let node_cx = NodeContext {
                style: Arc::new(TextViewStyle::default().with_inline_code(inline_code)),
                ..Default::default()
            };
            window.with_text_style(Some(style.subtract(&Default::default())), |window| {
                let widths = measure_table_columns(&table, 2, &node_cx, window, cx);
                for (width, expected) in widths.iter().zip(expected) {
                    assert!((width - expected).abs() < 0.01, "{width} != {expected}");
                }
                let cached = cached_column_widths(&table);
                if let Some(previous) = previous.replace(cached.clone()) {
                    assert!(!Arc::ptr_eq(&previous, &cached));
                }
                assert_eq!(
                    measure_table_columns(&table, 2, &node_cx, window, cx),
                    widths
                );
                assert!(Arc::ptr_eq(&cached, &cached_column_widths(&table)));
            });
        }
    });
}

#[test]
fn table_columns_cache_is_rebuilt_for_reparsed_tables() {
    use crate::text::format::markdown;
    use crate::text::inline::test_draw::in_prepaint;
    use crate::text::inline::test_fonts::{BODY, WideMonoTextSystem};
    use gpui::{Refineable as _, TestApp, TextStyle};

    let mut node_cx = NodeContext::default();
    let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
    in_prepaint(&mut app, move |window, cx| {
        let style = TextStyle {
            font_family: BODY.into(),
            font_size: px(20.).into(),
            ..Default::default()
        };
        window.with_text_style(Some(style.subtract(&Default::default())), |window| {
            let mut previous = None;
            for (text, expected) in [("longer cell", 134.), ("x", CELL_MIN_PX)] {
                let source = format!("| h |\n| - |\n| {text} |\n");
                let document = markdown::parse(&source, &mut node_cx).unwrap();
                let BlockNode::Table(table) = &document.blocks[0] else {
                    panic!("expected a parsed table");
                };
                assert!(table.column_widths_cache.0.lock().unwrap().is_none());
                assert_eq!(
                    measure_table_columns(table, 1, &node_cx, window, cx),
                    vec![expected]
                );
                let cached = cached_column_widths(table);
                if let Some(previous) = previous.replace(cached.clone()) {
                    assert!(!Arc::ptr_eq(&previous, &cached));
                }
                assert_eq!(document.source.as_ref(), source);
            }
        });
    });
}
