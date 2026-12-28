use super::*;

/// Replacing a document with one that happens to have the *same* block
/// count must still re-measure. `Document::render_root` only resets the
/// list when the count changes, so without an explicit re-measure every
/// cached height stays with the previous document and the scroll extent
/// keeps describing it.
#[gpui::test]
fn replacing_a_document_with_an_equal_block_count_remeasures(cx: &mut TestAppContext) {
    cx.update(crate::init);

    const BLOCKS: usize = 24;
    let short = document_of(BLOCKS, 1);
    let tall = document_of(BLOCKS, 60);

    let (root, cx) = cx.add_window_view(|_, cx| ScrollExtentTestRoot {
        text_view: cx.new(|cx| TextViewState::markdown(&short, cx)),
    });
    let cx: &mut VisualTestContext = cx;

    // The list is populated and measured during layout, so every
    // assertion below has to follow a real frame.
    let settle = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.run_until_parked();
    };
    settle(cx);

    let scroll_extent = |cx: &mut VisualTestContext| {
        root.read_with(cx, |root, cx| {
            root.text_view
                .read(cx)
                .list_state()
                .max_offset_for_scrollbar()
                .y
        })
    };

    let short_extent = scroll_extent(cx);

    root.update(cx, |root, cx| {
        root.text_view
            .update(cx, |state, cx| state.set_text(&tall, cx));
    });
    settle(cx);

    root.read_with(cx, |root, cx| {
        assert_eq!(
            root.text_view.read(cx).list_state().item_count(),
            BLOCKS,
            "the replacement must keep the block count, or the list resets and the bug cannot occur"
        );
    });

    let tall_extent = scroll_extent(cx);
    assert!(
        tall_extent > short_extent * 5.,
        "a much taller document must grow the scroll extent, but it went from \
             {short_extent:?} to {tall_extent:?}"
    );
}

#[gpui::test]
fn markdown_data_url_image_is_decoded_inline(cx: &mut TestAppContext) {
    use gpui::{Image, ImageFormat, ImageSource};

    // A 1x1 red PNG.
    const PNG_BASE64: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg==";

    cx.update(crate::init);
    let markdown = format!("Inline ![dot](data:image/png;base64,{PNG_BASE64}) image");
    let (_, cx) = cx.add_window_view(|_, cx| TextViewTestRoot::new(&markdown, cx));
    let cx: &mut VisualTestContext = cx;

    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));

    // `Image` keys the asset system by a hash of its bytes, so rebuilding it
    // from the same body finds the entry the text view's `img` registered
    // when it rendered — proof the body was decoded in place instead of
    // being fetched over HTTP.
    let bytes = data_url::DataUrl::process(&format!("data:image/png;base64,{PNG_BASE64}"))
        .unwrap()
        .decode_to_vec()
        .unwrap()
        .0;
    let image = Arc::new(Image::from_bytes(ImageFormat::Png, bytes));
    assert!(
        cx.update(|_, cx| ImageSource::Image(image).is_asset_cached(cx)),
        "the data URL image must be handed to GPUI as decoded bytes",
    );
}

#[gpui::test]
fn inline_code_view_refinement_keeps_unspecified_style_properties(cx: &mut TestAppContext) {
    use super::super::{TextViewDefaults, TextViewStyle};
    struct StyledCode(Entity<TextViewState>);
    impl Render for StyledCode {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            TextView::new(&self.0)
                .inline_code_style(
                    StyleRefinement::default()
                        .border_1()
                        .border_color(gpui::blue()),
                )
                .into_any_element()
        }
    }
    cx.update(crate::init);
    cx.update(|cx| {
        cx.set_global(
            TextViewDefaults::default().with_style(
                TextViewStyle::default().with_inline_code_style(
                    StyleRefinement::default()
                        .text_size(rems(1.))
                        .bg(gpui::red()),
                ),
            ),
        )
    });
    let (root, cx) = cx.add_window_view(|_, cx| {
        StyledCode(cx.new(|cx| TextViewState::markdown("before `code` after", cx)))
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    root.read_with(cx, |root, cx| {
        let state = root.0.read(cx);
        let style = state.text_view_style.inline_code_style();
        assert_eq!(style.text.font_size, Some(rems(1.).into()));
        assert_eq!(style.background, Some(gpui::red().into()));
        assert_eq!(style.border_color, Some(gpui::blue()));
        assert_eq!(style.border_widths.left, Some(px(1.).into()));
    });
}

#[gpui::test]
fn inline_image_keeps_surrounding_text_on_same_line(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (content, cx) = cx.add_window_view(|_, cx| InlineImageTextViewTestRoot::new(cx));
    let cx: &mut VisualTestContext = cx;

    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    let inline_bounds = content.read_with(cx, |content, cx| {
        content.text_view.read(cx).selection_adapter.text_bounds()
    });

    assert_eq!(inline_bounds.len(), 2);
    assert_eq!(
        inline_bounds[0].top(),
        inline_bounds[1].top(),
        "text before and after an inline image should share a rendered line"
    );
    assert!(
        inline_bounds[1].left() - inline_bounds[0].right() > px(8.),
        "inline image should reserve horizontal space in the text layout"
    );
    assert!(
        inline_bounds[1].left() - inline_bounds[0].right() < px(40.),
        "unloaded inline image fallback should stay generic and compact"
    );
}

#[gpui::test]
fn fitted_lists_include_their_body_width(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (plain, _) = fitted_list_bounds("Hello world", 600., cx);
    for source in [
        "3. Hello world",
        "- Hello world",
        "- [ ] Hello world",
        "- [x] Hello world",
        "Intro\n\n- Hello world",
        "- Outer\n  - Hello world",
    ] {
        let (bubble, _) = fitted_list_bounds(source, 600., cx);
        assert!(
            bubble.size.width > plain.size.width,
            "the marker must leave room for the full body: {source:?}, {bubble:?}, {plain:?}"
        );
    }
}

#[gpui::test]
fn fitted_lists_wrap_their_body_within_the_available_width(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let body = "Visible text that wraps without being clipped. ".repeat(12);
    for width in [600., 180.] {
        for prefix in ["3. ", "- ", "- [ ] ", "- [x] ", "- Outer\n  - "] {
            let (bubble, rows) = fitted_list_bounds(&format!("{prefix}{body}"), width, cx);
            assert!(bubble.size.width <= px(width));
            assert!(rows.len() > 1, "the body must wrap: {prefix:?}, {width}");
        }
    }
}

#[test]
fn a_line_taller_than_the_budget_keeps_the_part_that_fits() {
    use super::super::line_safe_clip_bottom;
    use crate::text::state::LineSpan;

    // A heading line of 28px, in a box capped at one 26px body line.
    let heading = [LineSpan {
        top: px(70.),
        bottom: px(98.),
        line_height: px(28.),
    }];

    assert_eq!(line_safe_clip_bottom(&heading, px(96.), px(400.)), None);
}

#[test]
fn the_clip_does_not_stop_on_a_row_of_border_and_padding() {
    use super::super::line_safe_clip_bottom;
    use crate::text::state::LineSpan;

    // Two table rows, each one line of text, 9px of border and padding
    // between them.
    let rows = [
        LineSpan {
            top: px(100.),
            bottom: px(126.),
            line_height: px(26.),
        },
        LineSpan {
            top: px(135.),
            bottom: px(161.),
            line_height: px(26.),
        },
    ];

    // Leaving out the second row's text would strand the 9px it leads
    // with, so the clip goes back to the row above it.
    assert_eq!(
        line_safe_clip_bottom(&rows, px(148.), px(400.)),
        Some(px(126.))
    );
}

#[gpui::test]
fn max_lines_measures_overflow_inside_a_sized_page(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (root, cx) = cx.add_window_view(|_, cx| {
        let text_view = cx.new(|cx| {
            TextViewState::markdown(
                "first\n\nsecond\n\nthird\n\nfourth\n\nfifth\n\nsixth\n\nseventh",
                cx,
            )
        });
        ClampedPageRoot {
            text_view,
            max_lines: 3,
        }
    });
    let cx: &mut VisualTestContext = cx;

    assert!(root.read_with(cx, |root, cx| root.text_view.read(cx).is_clamped()));
}

#[gpui::test]
fn max_lines_clamps_overflowing_content(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (root, cx) = cx.add_window_view(|_, cx| {
        MaxLinesTestRoot::new(
            "first\n\nsecond\n\nthird\n\nfourth\n\nfifth\n\nsixth",
            2,
            cx,
        )
    });
    let cx: &mut VisualTestContext = cx;

    assert!(root.read_with(cx, |root, cx| root.text_view.read(cx).is_clamped()));
}

#[gpui::test]
fn max_lines_leaves_short_content_unclamped(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (root, cx) = cx.add_window_view(|_, cx| MaxLinesTestRoot::new("only line", 3, cx));
    let cx: &mut VisualTestContext = cx;

    assert!(!root.read_with(cx, |root, cx| root.text_view.read(cx).is_clamped()));
}

#[gpui::test]
fn max_lines_disables_links_hidden_by_the_clamp(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (_, cx) = cx.add_window_view(|_, cx| {
        MaxLinesTestRoot::new(
            "first\n\nsecond\n\nthird\n\n[hidden](https://example.com)",
            2,
            cx,
        )
    });
    let cx: &mut VisualTestContext = cx;

    // Click far below the clamped box, where the link would sit unclamped.
    cx.simulate_click(point(px(10.), px(150.)), Modifiers::default());

    assert_eq!(cx.opened_url(), None);
}

#[test]
fn ordered_markdown_list_start_reaches_layout_marker() {
    use crate::text::inline::test_fonts::{WideMonoTextSystem, record_shaped_lines};
    use gpui::TestApp;

    struct MarkdownRoot {
        text_view: Entity<TextViewState>,
    }

    impl Render for MarkdownRoot {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(400.)).child(TextView::new(&self.text_view))
        }
    }

    #[derive(Clone, Copy)]
    enum Format {
        Markdown,
        Html,
    }

    fn shaped_markers(format: Format, source: &str) -> Vec<String> {
        let (_, shaped_lines) = record_shaped_lines(|| {
            let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
            app.update(crate::init);
            let mut window = app.open_window(|_, cx| MarkdownRoot {
                text_view: cx.new(|cx| match format {
                    Format::Markdown => TextViewState::markdown(source, cx),
                    Format::Html => TextViewState::html(source, cx),
                }),
            });
            window.draw();
            app.run_until_parked();
            window.draw();
        });

        let mut markers = shaped_lines
            .into_iter()
            .filter(|line| line.len() <= 3 && line.ends_with('.'))
            .collect::<Vec<_>>();
        markers.dedup();
        markers
    }

    let starts_at_one = "1. one\n2. two";
    assert_eq!(
        shaped_markers(Format::Markdown, starts_at_one),
        ["1.", "2."]
    );
    assert_eq!(
        shaped_markers(Format::Html, "<ol><li>one</li><li>two</li></ol>"),
        ["1.", "2."]
    );

    assert_eq!(
        shaped_markers(Format::Markdown, "3. hello\n4. world"),
        ["3.", "4."]
    );

    let nested_starts_at_four = "1. outer\n\n   4. nested\n   5. again";
    assert_eq!(
        shaped_markers(Format::Markdown, nested_starts_at_four),
        ["1.", "D.", "E."]
    );

    let nested_starts_at_zero = "1. outer\n\n   0. zero";
    assert_eq!(
        shaped_markers(Format::Markdown, nested_starts_at_zero),
        ["1.", "0."]
    );
}

/// A line with inline code takes `InlineFlow` and a plain line takes the
/// ordinary text path; both must be the same height, or a list with one
/// code item is unevenly spaced. The fractional scale factor and
/// zooms give line heights that are not whole logical pixels.
#[test]
fn inline_code_line_is_as_tall_as_a_plain_line() {
    use crate::text::inline::test_fonts::{MONO, WideMonoTextSystem};
    use gpui::{TestApp, rems};

    struct LineRoot {
        plain: Entity<TextViewState>,
        code: Entity<TextViewState>,
        preview_zoom: f32,
    }

    impl Render for LineRoot {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(600.))
                .text_size(rems(self.preview_zoom))
                .child(TextView::new(&self.plain))
                .child(TextView::new(&self.code))
        }
    }

    let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
    app.update(|cx| {
        crate::init(cx);
        crate::Theme::global_mut(cx).tokens.typography.mono = MONO.into();
    });
    for scale_factor in [1.6, 2.] {
        for preview_zoom in [1., 1.25] {
            let mut window = app.open_window(|_, cx| LineRoot {
                plain: cx.new(|cx| TextViewState::markdown("plain body words", cx)),
                code: cx.new(|cx| TextViewState::markdown("plain `code` words", cx)),
                preview_zoom,
            });
            window.simulate_scale_factor_change(scale_factor);
            window.draw();
            app.run_until_parked();
            window.draw();
            let (plain, code) = window.read(|root, cx| {
                (
                    root.plain.read(cx).bounds().size.height,
                    root.code.read(cx).bounds().size.height,
                )
            });
            assert_eq!(code, plain, "scale {scale_factor}, zoom {preview_zoom}");
        }
    }
}

#[test]
fn table_row_backgrounds_follow_the_frame_corner_radius() {
    use gpui::TestApp;

    const HEAD_BACKGROUND: u32 = 0x11aa77;
    const RADIUS: f32 = 8.;

    struct RoundedTableRoot {
        text_view: Entity<TextViewState>,
        scroll: bool,
    }

    impl Render for RoundedTableRoot {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let mut table = StyleRefinement::default();
            table.corner_radii.top_left = Some(px(RADIUS).into());
            table.corner_radii.top_right = Some(px(RADIUS).into());
            table.corner_radii.bottom_left = Some(px(RADIUS).into());
            table.corner_radii.bottom_right = Some(px(RADIUS).into());
            if self.scroll {
                table.overflow.x = Some(gpui::Overflow::Scroll);
            }
            let style = TextViewStyle::default()
                .with_code_background(gpui::rgb(HEAD_BACKGROUND).into())
                .with_table(table);
            div()
                .w(px(400.))
                .child(TextView::new(&self.text_view).style(style))
        }
    }

    for scroll in [false, true] {
        let mode = if scroll { "scroll" } else { "wrap" };
        let mut app = TestApp::new();
        app.update(crate::init);
        let mut window = app.open_window(|_, cx| RoundedTableRoot {
            text_view: cx
                .new(|cx| TextViewState::markdown("| a | b |\n| --- | --- |\n| 1 | 2 |", cx)),
            scroll,
        });
        window.draw();
        app.run_until_parked();
        window.draw();

        let (quad, scale) = window.update(|_, window, _| {
            let head: gpui::Background = gpui::rgb(HEAD_BACKGROUND).into();
            let quad = window
                .painted_quads()
                .into_iter()
                .find(|quad| quad.background == head)
                .unwrap_or_else(|| panic!("{mode}: the header background quad is painted"));
            (quad, window.scale_factor())
        });

        // GPUI clips children with a rectangular mask, so the header fill
        // must carry the frame radius itself, inset by the 1px border.
        let expected = px(RADIUS - 1.).scale(scale);
        assert_eq!(quad.corner_radii.top_left, expected, "{mode}: top left");
        assert_eq!(quad.corner_radii.top_right, expected, "{mode}: top right");
        let square = px(0.).scale(scale);
        assert_eq!(quad.corner_radii.bottom_left, square, "{mode}: bottom left");
        assert_eq!(
            quad.corner_radii.bottom_right, square,
            "{mode}: bottom right"
        );
    }
}
