use super::*;

impl Render for InlineHoverCard {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .debug_selector(|| "inline-test-card".into())
            .w(px(120.))
            .h(px(40.))
            .child("Member profile")
    }
}

impl Render for InlineHoverTestRoot {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let builds = self.builds.clone();
        div()
            .pl(px(150.))
            .w(px(300.))
            .text_size(px(16.))
            .child(crate::TextSelectionLayer)
            .child(
                TextView::new(&self.view)
                    .selection_format(self.format)
                    .plugin(
                        crate::text::markdown_ext::TestInlinePlugin::new("mention")
                            .parse_with(|node, _| {
                                let markdown::mdast::Node::Link(link) = node else {
                                    return None;
                                };
                                let handle = link.url.strip_prefix("mention:")?;
                                Some(
                                    crate::text::MarkdownNode::new("mention", ())
                                        .text(format!("@{handle}")),
                                )
                            })
                            .render_with(move |_, _, _, _| {
                                let builds = builds.clone();
                                Some(crate::text::InlineElement::new(
                                    crate::HoverCard::new("mention-hover")
                                        .anchor(gpui::Anchor::TopCenter)
                                        .trigger(div().child("@member"))
                                        .content(move |_, _, cx| {
                                            builds.fetch_add(1, Ordering::Relaxed);
                                            div()
                                                .id("hover-content")
                                                .child(cx.new(|_| InlineHoverCard))
                                        }),
                                ))
                            }),
                    ),
            )
    }
}

impl Render for InlinePluginTestRoot {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let prepared_size = self.prepared_size.clone();
        div().w(self.width).text_size(self.font_size).child(crate::TextSelectionLayer).child(
            TextView::new(&self.text_view)
                .selection_format(if self.source_format { crate::text::SelectionFormat::Source }
                    else { crate::text::SelectionFormat::Plain })

                .plugin(crate::text::markdown_ext::TestInlinePlugin::new("math").parse_with(|node, _| {
                    let markdown::mdast::Node::InlineMath(math) = node else { return None };
                    Some(crate::text::MarkdownNode::new("math", ()).text(format!("{}²", math.value)))
                }).render_with(move |_, context, _, _| {
                    let value = prepared_size.as_ref()?.load(Ordering::Relaxed) as f32;
                    let image = Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Svg,
                        b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40\" height=\"40\"><path d=\"M0 0L40 40\" stroke=\"black\"/></svg>".to_vec()));
                    let unit = context.font_size() / 16.;
                    Some(crate::text::InlineElement::new(gpui::img(image).w(unit * value).h(unit * value)).with_baseline(unit * value * 0.75))
                })))
    }
}

impl Render for ScrollExtentTestRoot {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(400.))
            .h(px(200.))
            .overflow_hidden()
            .child(TextView::new(&self.text_view).scrollable(true))
    }
}

impl Render for StatelessMarkdownRoot {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.renders.fetch_add(1, Ordering::Relaxed);
        div().child(
            TextView::markdown(
                "stateless-markdown",
                include_str!("../../../../../../README.md"),
            )
            .markdown_block_parser(|_, _| None),
        )
    }
}

impl Render for TextViewTestRoot {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(160.))
            .child(
                div()
                    .h(px(24.))
                    .overflow_hidden()
                    .child(TextView::new(&self.text_view).selectable(true)),
            )
            .child(div().h(px(40.)).child("footer"))
    }
}

impl Render for TableSelectionTestRoot {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .debug_selector(|| "table-selection-root".into())
            .w(px(520.))
            .child(crate::TextSelectionLayer)
            .child(TextView::new(&self.text_view))
    }
}

impl Render for CellSelectionTestRoot {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(520.))
            .h(px(400.))
            .child(crate::TextSelectionLayer)
            .child(TextView::new(&self.text_view).scrollable(self.scrollable))
    }
}

impl Render for InlineImageTextViewTestRoot {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(420.))
            .child(TextView::new(&self.text_view).selectable(true))
    }
}

impl Render for FittedListTestRoot {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(self.width)
            .flex()
            .flex_col()
            .items_end()
            .text_size(px(16.))
            .child(crate::TextSelectionLayer)
            .child(
                div()
                    .debug_selector(|| "fitted-list".into())
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .max_w_full()
                    .p_4()
                    .child(TextView::new(&self.text_view).selectable(true)),
            )
    }
}

impl Render for ScrollingCodeRoot {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let mut code_block = StyleRefinement::default().max_h(CODE_HEIGHT);
        code_block.overflow.y = Some(Overflow::Scroll);

        div().w(px(320.)).h(px(200.)).child(
            TextView::new(&self.text_view)
                .style(TextViewStyle::default().with_code_block(code_block))
                .when(self.actions, |this| {
                    this.code_block_actions(|_, _, _| {
                        div().debug_selector(|| "code-action".into()).child("Copy")
                    })
                })
                .scrollable(true),
        )
    }
}

impl Render for TaskListTestRoot {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let container_clicks = self.container_clicks.clone();
        div()
            .id("task-list-container")
            .w(px(300.))
            .text_size(px(16.))
            .on_click(move |_, _, _| {
                container_clicks.fetch_add(1, Ordering::Relaxed);
            })
            .child(crate::TextSelectionLayer)
            .child(TextView::new(&self.text_view).when_some(
                self.toggles.clone(),
                |this, toggles| {
                    this.on_task_toggle(move |event, _, _| {
                        toggles.lock().unwrap().push(event.clone());
                    })
                },
            ))
    }
}

impl Render for MaxLinesTestRoot {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(200.))
            .child(TextView::new(&self.text_view).max_lines(self.max_lines))
    }
}

impl Render for ClampedPageRoot {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        use crate::{h_flex, v_flex};

        v_flex()
            .size_full()
            .p_4()
            .gap_4()
            .child(h_flex().max_w(px(480.)).gap_3().child("header"))
            .child(
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .gap_4()
                    .id("clamped-page-scroll")
                    .child(
                        v_flex()
                            .max_w(px(480.))
                            .p_3()
                            .gap_2()
                            .child(TextView::new(&self.text_view).max_lines(self.max_lines)),
                    )
                    .overflow_y_scroll(),
            )
    }
}

impl Render for ClippedTallTextViewTestRoot {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(200.))
            .child(crate::TextSelectionLayer)
            .child(
                div()
                    .h(px(40.))
                    .overflow_hidden()
                    .child(TextView::new(&self.text_view).selectable(true)),
            )
            // A tall blank footer so a drag can reach a y below the clipped
            // text; a press there proxy-anchors to the TextView above.
            .child(div().h(px(160.)))
    }
}
