use super::*;

#[gpui::test]
fn table_cell_copy_excludes_following_blocks_in_a_scrollable_view(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (root, cx) = cx.add_window_view(|_, cx| CellSelectionTestRoot {
        text_view: cx.new(|cx| TextViewState::markdown(
            "| Header | Other |\n| --- | --- |\n| Cell A | Cell B |\n\nMiddle paragraph\n\nLast paragraph", cx)),
        scrollable: true,
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let rows = root.read_with(cx, |root, cx| {
        root.text_view.read(cx).selection_adapter.text_bounds()
    });
    assert_eq!(rows.len(), 6, "{rows:?}");
    let start = point(rows[2].left() + px(0.1), rows[2].center().y);
    let inside = point(rows[2].right() - px(0.1), rows[2].center().y);
    let end = point(rows[5].right() - px(0.1), rows[5].center().y);
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(inside, MouseButton::Left, Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    // The copy callback must constrain the logical block range even before paint.
    cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    for format in [SelectionFormat::Plain, SelectionFormat::Source] {
        root.update(cx, |root, cx| {
            root.text_view
                .update(cx, |state, cx| state.set_selection_format(format, cx))
        });
        let copied = cx.update(|window, cx| crate::TextSelection::selected_text(window, cx));
        assert_eq!(copied.trim(), "Cell A", "{format:?}");
    }
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let selected = root.read_with(cx, |root, cx| root.text_view.read(cx).selected_text());
    assert_eq!(selected.trim(), "Cell A");
}

#[gpui::test]
fn inline_html_image_after_newline_does_not_panic(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (_, cx) = cx.add_window_view(|_, cx| {
        TextViewTestRoot::new(
            "Hi\n[<img src=\"https://example.com/image.svg\">](https://google.com/)",
            cx,
        )
    });
    let cx: &mut VisualTestContext = cx;

    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

#[gpui::test]
fn scrolling_code_block_keeps_wheel_from_the_list(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let code = (0..50).map(|i| format!("line {i}\n")).collect::<String>();
    let tail = "Paragraph after the code.\n\n".repeat(20);
    let markdown = format!("```\n{code}```\n\n{tail}");

    // Scrolling must not depend on `code_block_actions`, which is what
    // gives a non-scrolling block its id.
    for actions in [false, true] {
        let (root, cx) = cx.add_window_view(|_, cx| ScrollingCodeRoot {
            text_view: cx.new(|cx| TextViewState::markdown(&markdown, cx)),
            actions,
        });
        let cx: &mut VisualTestContext = cx;
        let draw = |cx: &mut VisualTestContext| {
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
        };
        let step = px(20.);
        let wheel_at = |cx: &mut VisualTestContext, y: Pixels| {
            cx.simulate_event(gpui::ScrollEvent {
                position: point(px(20.), y),
                delta: gpui::ScrollDelta::Pixels(point(px(0.), -step)),
                ..Default::default()
            });
        };
        // The code block is first in the view, and painted lines are
        // clipped to its viewport: the first code line's bottom moves with
        // the code, the first line below the viewport moves with the list.
        let edges = |cx: &mut VisualTestContext| {
            let lines = root.read_with(cx, |root, cx| {
                root.text_view.read(cx).selection_adapter.text_bounds()
            });
            let paragraph = lines.iter().find(|line| line.top() >= CODE_HEIGHT).unwrap();
            (lines[0].bottom(), paragraph.top())
        };
        draw(cx);
        let (code_bottom, paragraph_top) = edges(cx);
        let action = cx.debug_bounds("code-action");

        // Over the code block: the code scrolls, the list and the pinned
        // actions stay put.
        wheel_at(cx, CODE_HEIGHT / 2.);
        draw(cx);
        assert_eq!(
            edges(cx),
            (code_bottom - step, paragraph_top),
            "actions: {actions}"
        );
        assert_eq!(cx.debug_bounds("code-action"), action);

        // Below the code block the list still scrolls. Only inequality
        // holds: once the paragraph moves into the code's band, `edges`
        // picks the next one down.
        wheel_at(cx, CODE_HEIGHT * 2.5);
        draw(cx);
        assert_ne!(edges(cx).1, paragraph_top, "actions: {actions}");
    }
}

#[test]
fn syntax_highlighting_is_opt_in() {
    let default_view = TextView::markdown("default-code", "```rust\nfn main() {}\n```");
    assert!(default_view.code_block_highlighter.is_none());

    let view = default_view.code_block_highlighter(|block| {
        vec![(
            0..block.code().len(),
            gpui::HighlightStyle {
                color: Some(gpui::rgb(0x3366ff).into()),
                ..Default::default()
            },
        )]
    });
    assert!(view.code_block_highlighter.is_some());
}

/// A table wider than its frame shrinks its widest column. A narrower
/// column keeps its content width rather than shrinking by the same
/// ratio and wrapping the end of its text onto a line of its own, in the
/// header and the body alike, and with the cell and frame refinements
/// the text renders with.
#[test]
fn table_keeps_narrow_columns_on_one_line_while_wide_ones_wrap() {
    use crate::text::inline::test_fonts::WideMonoTextSystem;
    use gpui::TestApp;
    use std::sync::Arc;

    const CELL_BACKGROUND: u32 = 0x11aa77;

    struct TableRoot {
        text_view: Entity<TextViewState>,
        width: Pixels,
        style: TextViewStyle,
    }

    impl Render for TableRoot {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(self.width)
                .child(TextView::new(&self.text_view).style(self.style.clone()))
        }
    }

    let short = "Operating revenue (USD)";
    let source = format!(
        "| {short} | Note |\n| --- | --- |\n| {short} | x |\n| 1 | {} |",
        "word ".repeat(30)
    );
    // Heights of the first column's cells, top to bottom.
    let first_column = |width: f32, style: TextViewStyle| {
        let mut app = TestApp::with_text_system(Arc::new(WideMonoTextSystem));
        app.update(crate::init);
        let cell = style.table_cell().clone().bg(gpui::rgb(CELL_BACKGROUND));
        let style = style.with_table_cell(cell);
        let mut window = app.open_window(|_, cx| TableRoot {
            text_view: cx.new(|cx| TextViewState::markdown(&source, cx)),
            width: px(width),
            style,
        });
        window.draw();
        app.run_until_parked();
        window.draw();
        window.update(|_, window, _| {
            let background: gpui::Background = gpui::rgb(CELL_BACKGROUND).into();
            let cells: Vec<_> = window
                .painted_quads()
                .into_iter()
                .filter(|quad| quad.background == background)
                .map(|quad| quad.bounds)
                .collect();
            let left = cells.iter().map(|bounds| bounds.origin.x).min().unwrap();
            let mut column: Vec<_> = cells
                .into_iter()
                .filter(|bounds| bounds.origin.x == left)
                .collect();
            column.sort_by_key(|bounds| bounds.origin.y);
            column
                .iter()
                .map(|bounds| bounds.size.height)
                .collect::<Vec<_>>()
        })
    };
    let scroll = || {
        let mut table = StyleRefinement::default();
        table.overflow.x = Some(gpui::Overflow::Scroll);
        TextViewStyle::default().with_table(table)
    };

    for (layout, style) in [("wrap", TextViewStyle::default()), ("scroll", scroll())] {
        let fits = first_column(4000., style.clone());
        let narrow = first_column(700., style);
        assert_eq!(fits.len(), 3, "{layout}: three rows");
        assert_eq!(fits[0], fits[2], "{layout}: the header fits on one line");
        assert_eq!(narrow[..2], fits[..2], "{layout}: the short column wraps");
    }

    let single_line = first_column(4000., TextViewStyle::default())[0];
    let padded = TextViewStyle::default().with_table_cell(StyleRefinement::default().px_4());
    assert_eq!(
        first_column(4000., padded)[0],
        single_line,
        "the cell padding refinement leaves the text its measured width"
    );
    let bold = TextViewStyle::default()
        .with_table(StyleRefinement::default().font_weight(gpui::FontWeight::BOLD));
    assert_eq!(
        first_column(4000., bold)[0],
        single_line,
        "the table text refinement is measured"
    );
}

#[gpui::test]
fn link_tooltip_follows_the_pointer_and_clears_on_exit(cx: &mut TestAppContext) {
    struct Preview;
    impl Render for Preview {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .debug_selector(|| "link-destination-preview".into())
                .w(px(180.))
                .h(px(24.))
                .child("/tmp/report.json")
        }
    }
    struct Root {
        view: Entity<TextViewState>,
        covered: bool,
    }
    impl Render for Root {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .relative()
                .child(
                    TextView::new(&self.view)
                        .w(px(160.))
                        .link_tooltip(|_, _, cx| cx.new(|_| Preview).into()),
                )
                .when(self.covered, |view| {
                    view.child(div().absolute().top_0().left_0().size_full().occlude())
                })
        }
    }
    cx.update(crate::init);
    let (root, cx) = cx.add_window_view(|_, cx| Root {
        covered: true,
        view: cx.new(|cx| {
            TextViewState::markdown("[preview destination with a label that wraps over several lines](file:///tmp/report.json)", cx)
        }),
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let rows = root.read_with(cx, |root, cx| {
        root.view.read(cx).selection_adapter.text_bounds()
    });
    assert!(rows.len() > 1, "the native link label wraps");
    let bounds = rows[0];
    let start = point(bounds.left() + px(2.), bounds.center().y);
    cx.update(|window, cx| window.simulate_mouse_move(start, cx));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(
        cx.debug_bounds("link-destination-preview").is_none(),
        "an occluded link cannot activate a preview"
    );
    root.update(cx, |root, cx| {
        root.covered = false;
        cx.notify();
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(
        cx.update(|window, cx| window.simulate_next_frame(cx)),
        1,
        "a new hover requests the frame that shows its preview",
    );
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let first = cx
        .debug_bounds("link-destination-preview")
        .expect("hovering a native link paints its destination preview");
    assert_eq!(
        cx.update(|window, cx| window.simulate_next_frame(cx)),
        0,
        "an idle preview does not request more frames",
    );
    cx.update(|window, cx| window.simulate_mouse_move(start + point(px(20.), px(0.)), cx));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let second = cx.debug_bounds("link-destination-preview").unwrap();
    assert_eq!(second.left() - first.left(), px(20.));
    assert_eq!(second.top(), first.top());
    cx.update(|window, cx| window.simulate_mouse_move(rows[1].center(), cx));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(cx.debug_bounds("link-destination-preview").is_some());
    root.update(cx, |root, cx| {
        root.covered = true;
        cx.notify();
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(
        cx.debug_bounds("link-destination-preview").is_none(),
        "covering an active link clears its preview"
    );
    root.update(cx, |root, cx| {
        root.covered = false;
        cx.notify();
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.simulate_mouse_move(point(bounds.right() + px(30.), bounds.center().y), cx)
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(cx.debug_bounds("link-destination-preview").is_none());
}

// Regression: markdown `TextView` items inside an outer `gpui::list` with
// `measure_all` must keep a stable total content height while scrolling.
// Before synchronous full-replace parsing, off-screen markdown views were
// first measured with empty content and the scrollbar thumb jittered as the
// total height grew during scrolling.
#[gpui::test]
fn outer_list_content_total_stable_while_scrolling(cx: &mut TestAppContext) {
    use gpui::{ListAlignment, ListState, list};

    const ITEMS: &[&str] = &[
        "# Heading\n\nA paragraph long enough to wrap across several lines and produce a non-trivial height.",
        "Short.",
        "Paragraph A\n\nParagraph B\n\nParagraph C with more words to increase the height.",
        "## Subheading\n\n- One\n- Two\n- Three\n\nClosing paragraph.",
        "Only one line.",
        "**Bold**: medium length text with `code` mixed with regular words.",
        "1. First\n2. Second\n3. Third\n\nA short closing paragraph.",
        "A long message with enough words to wrap across multiple lines, create a taller item, and verify that off-screen measurement matches visible measurement.",
    ];
    let n = 40usize;

    struct ListRoot {
        state: ListState,
    }
    impl Render for ListRoot {
        fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div().w(px(360.)).h(px(500.)).child(
                list(self.state.clone(), |ix, _w, _cx| {
                    div()
                        .w_full()
                        .child(TextView::markdown(
                            ("md", ix as u64),
                            ITEMS[ix % ITEMS.len()],
                        ))
                        .into_any_element()
                })
                .size_full(),
            )
        }
    }

    cx.update(crate::init);
    let state = ListState::new(n, ListAlignment::Top, px(2048.)).measure_all();
    let probe = state.clone();
    let (_view, cx) = cx.add_window_view(|_w, _cx| ListRoot { state });
    let cx: &mut VisualTestContext = cx;

    cx.run_until_parked();
    cx.update(|w, cx| {
        let _ = w.draw(cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        let _ = w.draw(cx);
    });

    let total =
        |p: &ListState| f32::from(p.max_offset_for_scrollbar().y + p.viewport_bounds().size.height);
    let mut totals = vec![total(&probe)];
    for _ in 0..20 {
        probe.scroll_by(px(150.));
        cx.update(|w, cx| {
            let _ = w.draw(cx);
        });
        cx.run_until_parked();
        totals.push(total(&probe));
    }
    let min = totals.iter().cloned().fold(f32::INFINITY, f32::min);
    let max = totals.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
    println!(
        "OUTER_LIST_PROBE min={min:.1} max={max:.1} delta={:.1}",
        max - min
    );
    assert!(
        (max - min) < 2.0,
        "list content total jittered while scrolling: min={min} max={max} totals={totals:?}"
    );
}
