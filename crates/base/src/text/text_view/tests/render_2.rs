use super::*;

#[gpui::test]
fn inline_plugin_reuses_render_and_preserves_native_child_events(cx: &mut TestAppContext) {
    use std::sync::Mutex;
    struct ControlPlugin(Arc<Mutex<Vec<String>>>);
    impl crate::text::MarkdownPlugin for ControlPlugin {
        fn name(&self) -> &str {
            "control"
        }
        fn parse(
            &self,
            node: &markdown::mdast::Node,
            _: &crate::text::MarkdownParseContext<'_>,
        ) -> Option<crate::text::MarkdownNode> {
            let markdown::mdast::Node::Link(link) = node else {
                return None;
            };
            let label = link.url.strip_prefix("control:")?;
            Some(crate::text::MarkdownNode::new("control", ()).text(label.to_string()))
        }
        fn render(
            &self,
            node: &crate::text::MarkdownNode,
            _: &mut Window,
            _: &mut gpui::App,
        ) -> impl IntoElement {
            let clicks = self.0.clone();
            let label = node.as_text().to_string();
            div()
                .id("same-control-id")
                .w(px(60.))
                .h(px(24.))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, _, _| clicks.lock().unwrap().push(label.clone()))
                .child(node.as_text().to_string())
        }
    }
    struct Root {
        view: Entity<TextViewState>,
        clicks: Arc<Mutex<Vec<String>>>,
    }
    impl Render for Root {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(300.))
                .child(crate::TextSelectionLayer)
                .child(TextView::new(&self.view).plugin(ControlPlugin(self.clicks.clone())))
        }
    }
    cx.update(crate::init);
    let clicks = Arc::new(Mutex::new(Vec::new()));
    let captured = clicks.clone();
    let (root, cx) = cx.add_window_view(move |_, cx| Root {
        view: cx.new(|cx| TextViewState::markdown("[one](control:one)[two](control:two)", cx)),
        clicks,
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
    });
    let bounds = root.read_with(cx, |root, cx| {
        root.view.read(cx).selection_adapter.text_bounds()
    });
    assert_eq!(bounds.len(), 2);
    for bounds in bounds {
        cx.simulate_click(bounds.center(), Modifiers::default());
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
    }
    assert_eq!(*captured.lock().unwrap(), vec!["one", "two"]);
}

/// Text in a right-aligned or centered column is selected where it is
/// painted: a drag over it selects it, and the highlight covers it.
#[gpui::test]
fn table_drag_selects_aligned_cell_text_where_it_is_painted(cx: &mut TestAppContext) {
    const SELECTION: u32 = 0xf020b0;

    struct AlignedTableRoot {
        text_view: Entity<TextViewState>,
    }

    impl Render for AlignedTableRoot {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            // The underline is painted under the glyphs, so it shows
            // where the text is drawn.
            div()
                .w(px(520.))
                .underline()
                .child(crate::TextSelectionLayer)
                .child(
                    TextView::new(&self.text_view).style(
                        TextViewStyle::default().with_selection(gpui::rgb(SELECTION).into()),
                    ),
                )
        }
    }

    cx.update(crate::init);
    let (root, cx) = cx.add_window_view(|_, cx| AlignedTableRoot {
        text_view: cx.new(|cx| {
            TextViewState::markdown(
                "| Quarterly revenue | Review status |\n| ---: | :---: |\n| 42 | ok |",
                cx,
            )
        }),
    });
    let cx: &mut VisualTestContext = cx;
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));

    let mut underlines = cx.update(|window, _| {
        let scale_factor = window.scale_factor();
        window
            .painted_underlines()
            .into_iter()
            .map(|underline| underline.bounds.map(|value| px(value.0 / scale_factor)))
            .collect::<Vec<_>>()
    });
    underlines.sort_by(|a, b| {
        (a.top(), a.left())
            .partial_cmp(&(b.top(), b.left()))
            .expect("finite bounds")
    });
    let [right_head, center_head, right, center] = underlines[..] else {
        panic!("expected one underline per cell, got {underlines:?}");
    };
    // The body text is narrower than its header, so it is drawn at the
    // end or in the middle of its column.
    assert!((right.right() - right_head.right()).abs() < px(1.));
    assert!(right.left() > right_head.left() + px(1.));
    assert!((center.center().x - center_head.center().x).abs() < px(1.));
    assert!(center.left() > center_head.left() + px(1.));

    for (underline, expected) in [(right, "42"), (center, "ok")] {
        // A few pixels above the underline is inside the text's line.
        let y = underline.top() - px(4.);
        let start = point(underline.left() + px(0.1), y);
        let end = point(underline.right() - px(0.1), y);
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
        cx.update(|window, cx| window.draw(cx).clear(cx));

        let selected = root.read_with(cx, |root, cx| root.text_view.read(cx).selected_text());
        let copied = cx.update(|window, cx| crate::TextSelection::selected_text(window, cx));
        assert_eq!(selected.trim(), expected);
        assert_eq!(copied.trim(), expected);
        let highlights = cx.update(|window, _| {
            let selection: gpui::Background = gpui::rgb(SELECTION).into();
            let scale_factor = window.scale_factor();
            window
                .painted_quads()
                .into_iter()
                .filter(|quad| quad.background == selection)
                .map(|quad| quad.bounds.map(|value| px(value.0 / scale_factor)))
                .collect::<Vec<_>>()
        });
        assert!(
            highlights.iter().any(|highlight| {
                highlight.left() <= underline.left() + px(1.)
                    && highlight.right() >= underline.right() - px(1.)
                    && highlight.top() <= y
                    && highlight.bottom() >= underline.bottom()
            }),
            "the highlight {highlights:?} must cover the text above {underline:?}"
        );
    }
}

#[gpui::test]
fn aligned_paragraphs_select_where_they_are_drawn(cx: &mut TestAppContext) {
    const SELECTION: u32 = 0xf020b0;
    const WIDTH: f32 = 520.;

    struct AlignedRoot {
        text_view: Entity<TextViewState>,
        align: super::super::super::ParagraphAlign,
    }

    impl Render for AlignedRoot {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(WIDTH))
                .underline()
                .child(crate::TextSelectionLayer)
                .child(
                    TextView::new(&self.text_view)
                        .style(TextViewStyle::default().with_selection(gpui::rgb(SELECTION).into()))
                        .paragraph_align(self.align),
                )
        }
    }

    use super::super::super::ParagraphAlign;
    cx.update(crate::init);
    for (align, direction) in [
        (ParagraphAlign::End, crate::LayoutDirection::Ltr),
        (ParagraphAlign::Center, crate::LayoutDirection::Ltr),
        (ParagraphAlign::Start, crate::LayoutDirection::Rtl),
    ] {
        cx.update(|cx| direction.set_global(cx));
        let (root, cx) = cx.add_window_view(|_, cx| AlignedRoot {
            text_view: cx.new(|cx| TextViewState::markdown("A short line", cx)),
            align,
        });
        let cx: &mut VisualTestContext = cx;
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));

        let underlines = cx.update(|window, _| {
            let scale_factor = window.scale_factor();
            window
                .painted_underlines()
                .into_iter()
                .map(|underline| underline.bounds.map(|value| px(value.0 / scale_factor)))
                .collect::<Vec<_>>()
        });
        let [underline] = underlines[..] else {
            panic!("expected one underline, got {underlines:?}");
        };
        match align {
            ParagraphAlign::Center => {
                assert!((underline.center().x - px(WIDTH / 2.)).abs() < px(1.));
            }
            _ => assert!(
                (underline.right() - px(WIDTH)).abs() < px(1.),
                "{underline:?}"
            ),
        }
        assert!(underline.left() > px(WIDTH / 4.), "{align:?} moves the row");

        let y = underline.top() - px(4.);
        let start = point(underline.left() + px(0.1), y);
        let end = point(underline.right() - px(0.1), y);
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
        cx.update(|window, cx| window.draw(cx).clear(cx));

        let selected = root.read_with(cx, |root, cx| root.text_view.read(cx).selected_text());
        let copied = cx.update(|window, cx| crate::TextSelection::selected_text(window, cx));
        assert_eq!(selected.trim(), "A short line", "{align:?} {direction:?}");
        assert_eq!(copied.trim(), "A short line", "{align:?} {direction:?}");
        let highlights = cx.update(|window, _| {
            let selection: gpui::Background = gpui::rgb(SELECTION).into();
            let scale_factor = window.scale_factor();
            window
                .painted_quads()
                .into_iter()
                .filter(|quad| quad.background == selection)
                .map(|quad| quad.bounds.map(|value| px(value.0 / scale_factor)))
                .collect::<Vec<_>>()
        });
        assert!(
            highlights.iter().any(|highlight| {
                highlight.left() <= underline.left() + px(1.)
                    && highlight.right() >= underline.right() - px(1.)
            }),
            "the highlight {highlights:?} must cover the text above {underline:?}"
        );
    }
    cx.update(|cx| crate::LayoutDirection::Ltr.set_global(cx));
}

#[gpui::test]
fn a_list_item_without_words_draws_its_marker(cx: &mut TestAppContext) {
    cx.update(crate::init);
    // "12" is a paragraph; "12." is an empty item of a numbered list.
    let paragraph = fitted_bubble("12", cx);
    let padding = px(32.);
    for source in ["12.", "7)", "-"] {
        let item = fitted_bubble(source, cx);
        assert!(
            item.size.width > padding,
            "{source:?} must draw its marker: {item:?}"
        );
        assert_eq!(
            item.size.height, paragraph.size.height,
            "{source:?} takes one line, as \"12\" does"
        );
    }
}

#[gpui::test]
fn list_item_renders_fenced_code_block_at_document_width(cx: &mut TestAppContext) {
    struct ListItemBlockRoot;

    impl Render for ListItemBlockRoot {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div().w(px(840.)).h(px(400.)).child(
                crate::h_resizable("markdown-width-test")
                    .child(crate::resizable_panel().child(div()))
                    .child(crate::resizable_panel().child(
                        TextView::markdown(
                            "list-with-code",
                            "1. List item\n   ```rust\n   nested code\n   ```\n\n```rust\ntop-level code\n```",
                        )
                        .code_block_actions(|code_block, _, _| {
                            let selector = if code_block.code().contains("nested") {
                                "nested-code-action"
                            } else {
                                "top-level-code-action"
                            };
                            div()
                                .debug_selector(move || selector.into())
                                .child("Copy")
                        })
                        .scrollable(true)
                        .p_5()
                        .flex_none(),
                    )),
            )
        }
    }

    cx.update(crate::init);
    let (_, cx) = cx.add_window_view(|_, _| ListItemBlockRoot);
    let cx: &mut VisualTestContext = cx;

    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    let nested_action = cx.debug_bounds("nested-code-action").unwrap();
    let top_level_action = cx.debug_bounds("top-level-code-action").unwrap();
    assert!(
        top_level_action.right() - nested_action.right() < px(32.),
        "nested code block should fill the list item's available width"
    );
}

#[gpui::test]
fn table_actions_render_below_the_table(cx: &mut TestAppContext) {
    for scroll in [false, true] {
        let (bounds, data) = draw_table_with_actions(cx, scroll);

        // Header plus two data rows are painted above the actions row.
        assert!(
            bounds.top() > px(40.),
            "actions should sit below the table (scroll: {scroll}), got {:?}",
            bounds.top()
        );
        assert_eq!(data.headers, vec!["Name", "Age"]);
        assert_eq!(data.rows, vec![vec!["Alice", "30"], vec!["Bob", "41"]]);
        assert_eq!(
            data.markdown,
            "| Name | Age |\n| :-- | --: |\n| Alice | 30 |\n| Bob | 41 |"
        );
        assert_eq!(data.span, Some(0..52));
    }
}

#[gpui::test]
fn heading_refinement_changes_rendered_heading_geometry(cx: &mut TestAppContext) {
    struct HeadingStyleRoot;

    impl Render for HeadingStyleRoot {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .flex()
                .items_start()
                .child(
                    div()
                        .debug_selector(|| "default-h1".into())
                        .child(TextView::markdown("default-h1-view", "# Heading")),
                )
                .child(div().debug_selector(|| "custom-h1".into()).child(
                    TextView::markdown("custom-heading-view", "# Heading").style(
                        TextViewStyle::default().with_heading(|level| {
                            if level == 1 {
                                StyleRefinement::default().pb(rems(2.))
                            } else {
                                StyleRefinement::default()
                            }
                        }),
                    ),
                ))
                .child(
                    div()
                        .debug_selector(|| "default-h2".into())
                        .child(TextView::markdown("default-h2-view", "## Heading")),
                )
                .child(div().debug_selector(|| "custom-h2".into()).child(
                    TextView::markdown("custom-h2-view", "## Heading").style(
                        TextViewStyle::default().with_heading(|level| {
                            if level == 1 {
                                StyleRefinement::default().pb(rems(2.))
                            } else {
                                StyleRefinement::default()
                            }
                        }),
                    ),
                ))
        }
    }

    cx.update(crate::init);
    let (_, cx) = cx.add_window_view(|_, _| HeadingStyleRoot);
    cx.update(|window, cx| window.draw(cx).clear(cx));

    let default_h1 = cx.debug_bounds("default-h1").unwrap();
    let custom_h1 = cx.debug_bounds("custom-h1").unwrap();
    let default_h2 = cx.debug_bounds("default-h2").unwrap();
    let custom_h2 = cx.debug_bounds("custom-h2").unwrap();
    assert!(custom_h1.size.height > default_h1.size.height);
    assert_eq!(custom_h2.size.height, default_h2.size.height);
}
