use super::*;

impl Paragraph {
    /// `fade_key` names this paragraph's text for the streamed fade-in and
    /// for range highlights; the owning block supplies it because a heading
    /// or table cell paragraph carries no span of its own.
    pub(super) fn render(
        &self,
        fade_key: Option<TextLeafKey>,
        node_cx: &NodeContext,
        _window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let children = &self.children;
        let fades = node_cx.stream_fades(fade_key);
        let backgrounds = node_cx.range_backgrounds(fade_key);

        let row_align = self.row_align(node_cx, cx);
        if self.should_render_inline_flow() {
            return InlineFlow::new(
                self.element_id(fade_key),
                self.inline_flow_items(fade_key, fades, backgrounds, node_cx, cx),
                node_cx.link_click_handler.clone(),
            )
            .align(row_align)
            .editor_key(self.leaf_key())
            .into_any_element();
        }

        let has_image = children.iter().any(|child| child.image.is_some());
        // Text alone is one `Inline`, which needs no box of its own, and its
        // text, highlights and links are cached across frames.
        if !has_image {
            let (text, highlights, links) = self.plain_render(node_cx, cx);
            // An editor leaf is laid out even when empty, so the editor gets
            // a line box for the caret.
            if text.is_empty() && self.leaf_key().is_none() {
                return div().into_any_element();
            }
            let highlights = fade_highlights(highlights, &slice_fades(fades, 0, text.len()));
            let backgrounds = slice_backgrounds(backgrounds, 0, text.len());
            let reveal = node_cx.reveal_at(fade_key, 0, text.len());
            if let Ok(mut state) = self.state.lock() {
                state.set_text(text);
            }
            return Inline::new(
                self.state.clone(),
                links,
                highlights,
                node_cx.link_click_handler.clone(),
            )
            .align(row_align)
            .base_direction(self.direction)
            .range_backgrounds(backgrounds)
            .reveal(reveal)
            .into_any_element();
        }

        let mut child_nodes: Vec<AnyElement> = vec![];

        let mut text = String::new();
        let mut highlights: Vec<(Range<usize>, InlineHighlight)> = vec![];
        let mut links: Vec<(Range<usize>, LinkMark)> = vec![];
        let mut offset = 0;
        // Where `text` starts in the paragraph's whole rendered text, which
        // is the byte space the fade ranges use.
        let mut consumed = 0;

        for (ix, inline_node) in children.iter().enumerate() {
            let text_len = inline_node.text.len();
            text.push_str(&inline_node.text);

            if let Some(image) = &inline_node.image {
                if text.len() > 0 {
                    if let Ok(mut state) = inline_node.state.lock() {
                        state.set_text(text.clone().into());
                    }
                    child_nodes.push(
                        Inline::new(
                            inline_node.state.clone(),
                            links.clone(),
                            fade_highlights(
                                highlights.clone(),
                                &slice_fades(fades, consumed, consumed + text.len()),
                            ),
                            node_cx.link_click_handler.clone(),
                        )
                        .align(row_align)
                        .base_direction(self.direction)
                        .range_backgrounds(slice_backgrounds(
                            backgrounds,
                            consumed,
                            consumed + text.len(),
                        ))
                        .reveal(node_cx.reveal_at(fade_key, consumed, consumed + text.len()))
                        .into_any_element(),
                    );
                }
                let link_click_handler = node_cx.link_click_handler.clone();
                let image_link = image.link.as_ref().and_then(|link| node_cx.link(link, cx));
                child_nodes.push(
                    img(node_cx.image_source(image))
                        .id(ix)
                        .object_fit(ObjectFit::Contain)
                        .max_w(relative(1.))
                        .when_some(image.width, |this, width| this.w(width))
                        .when_some(image_link, |this, link| {
                            let link_click_handler = link_click_handler.clone();
                            let aux_link = link.clone();
                            let aux_link_click_handler = link_click_handler.clone();
                            this.cursor_pointer()
                                .on_click(move |event, window, cx| {
                                    crate::TextSelection::end(window, cx);
                                    cx.stop_propagation();
                                    handle_link_click(
                                        &link_click_handler,
                                        link.url.clone(),
                                        event.clone(),
                                        window,
                                        cx,
                                    );
                                })
                                .on_aux_click(move |event, window, cx| {
                                    crate::TextSelection::end(window, cx);
                                    cx.stop_propagation();
                                    handle_link_click(
                                        &aux_link_click_handler,
                                        aux_link.url.clone(),
                                        event.clone(),
                                        window,
                                        cx,
                                    );
                                })
                        })
                        .into_any_element(),
                );

                consumed += text.len();
                text.clear();
                links.clear();
                highlights.clear();
                offset = 0;
            } else {
                let mut node_highlights = vec![];
                for (range, style) in &inline_node.marks {
                    let inner_range = (offset + range.start)..(offset + range.end);
                    let mut highlight = mark_highlight(style, node_cx, cx);

                    if let Some(link_mark) = style.link.as_ref()
                        && let Some(link) = node_cx.link(link_mark, cx)
                    {
                        highlight.style.color = Some(node_cx.style.link());
                        highlight.style.underline = Some(link_underline(&node_cx.style));
                        links.push((inner_range.clone(), link));
                    }

                    node_highlights.push((inner_range, highlight));
                }

                append_node_highlights(&mut highlights, node_highlights);
                offset += text_len;
            }
        }

        // Add the last text node
        if text.len() > 0 {
            let text_end = consumed + text.len();
            let highlights = fade_highlights(highlights, &slice_fades(fades, consumed, text_end));
            if let Ok(mut state) = self.state.lock() {
                state.set_text(text.into());
            }
            child_nodes.push(
                Inline::new(
                    self.state.clone(),
                    links,
                    highlights,
                    node_cx.link_click_handler.clone(),
                )
                .align(row_align)
                .base_direction(self.direction)
                .range_backgrounds(slice_backgrounds(backgrounds, consumed, text_end))
                .reveal(node_cx.reveal_at(fade_key, consumed, text_end))
                .into_any_element(),
            );
        }

        // Text alone is one `Inline`, which needs no box of its own. Images
        // keep an identified box: an image's element state is its animation,
        // and the box scopes that state per paragraph.
        if !has_image {
            return child_nodes
                .pop()
                .unwrap_or_else(|| div().into_any_element());
        }

        div()
            .id(self.element_id(fade_key))
            .children(child_nodes)
            .into_any_element()
    }

    /// The element id of this paragraph when it needs one: an inline flow,
    /// whose objects are accessibility nodes, or an image, whose element
    /// state is its animation. The leaf key is unique per paragraph in a
    /// parsed Markdown document. The HTML parser records no spans, so its
    /// paragraphs fall back to an id derived from their own render state:
    /// sharing one name mounted every span-less flow under the same id, and
    /// the flows read each other's cached layout.
    pub(super) fn element_id(&self, fade_key: Option<TextLeafKey>) -> ElementId {
        match fade_key {
            Some(key) => ElementId::from(key),
            None => ElementId::NamedInteger(
                "p".into(),
                Arc::as_ptr(&self.state) as *const () as usize as u64,
            ),
        }
    }

    pub(super) fn should_render_inline_flow(&self) -> bool {
        let images = self
            .children
            .iter()
            .filter(|child| child.image.is_some())
            .count();
        let has_text = self.children.iter().any(|child| !child.text.is_empty());
        // An editor leaf with an image always uses the flow, which reports
        // its pieces to the editor (an image-only paragraph would otherwise
        // take the plain image path, which reports nothing).
        if images > 0 && self.leaf_key().is_some() {
            return true;
        }
        // Images are inline content: several of them share a line, as words
        // do, even with nothing between them. The plain path stacks them.
        self.children.iter().any(|child| child.custom.is_some())
            || images > 1
            || (images > 0 && has_text)
            || self
                .children
                .iter()
                .any(|child| child.marks.iter().any(|(_, mark)| mark.code))
    }
}

impl BlockNode {
    /// `task_toggle` is the view's task toggle handler with the event a click
    /// on the item's checkbox reports, when the checkbox should be clickable.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_list_item_row(
        content: AnyElement,
        ix: usize,
        options: NodeRenderOptions,
        checked: Option<bool>,
        task_toggle: Option<(Arc<TaskToggleHandlerFn>, TaskToggleEvent)>,
        style: &TextViewStyle,
        line_height: Pixels,
        indent: Pixels,
        rtl: bool,
    ) -> Div {
        h_flex()
            .w_full()
            .min_w_0()
            .relative()
            .items_start()
            .content_start()
            // The marker stands on the side the item's text starts.
            .when(rtl, |this| this.flex_row_reverse())
            .when(!options.todo && checked.is_none(), |this| {
                // The marker hangs in an indent column, right-aligned against
                // the text like an outside list marker, and steps back in
                // color so the item text leads.
                this.child(
                    div()
                        .flex_none()
                        .min_w(indent)
                        .map(|this| {
                            if rtl {
                                this.pl(indent * 0.3).text_left()
                            } else {
                                this.pr(indent * 0.3).text_right()
                            }
                        })
                        .text_color(style.muted_foreground())
                        .refine_style(&style.list_style_for(options.ordered))
                        .child(drawn_marker(
                            list_item_prefix(
                                ix,
                                options.list_start,
                                options.ordered,
                                options.depth,
                            )
                            .trim_end(),
                            rtl,
                        )),
                )
            })
            .when_some(checked, |this, checked| {
                // Todo list checkbox
                let check_svg = if style.is_dark() {
                    CHECK_SVG_DARK
                } else {
                    CHECK_SVG_LIGHT
                };
                this.child(
                    div()
                        .flex()
                        .map(|this| if rtl { this.ml_2() } else { this.mr_2() })
                        .h(line_height)
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .flex()
                                .size(rems(0.9375))
                                .items_center()
                                .justify_center()
                                .rounded(px(4.))
                                .border(px(1.5))
                                .border_color(
                                    style
                                        .list_style_for(options.ordered)
                                        .text
                                        .color
                                        .unwrap_or(style.muted_foreground()),
                                )
                                .when(checked, |this| {
                                    this.bg(style.link()).border_color(style.link()).child(
                                        img(Arc::new(Image::from_bytes(
                                            ImageFormat::Svg,
                                            check_svg.to_vec(),
                                        )))
                                        .size(rems(0.75)),
                                    )
                                }),
                        )
                        .map(|checkbox| match task_toggle {
                            Some((handler, event)) => checkbox
                                .id(("task-toggle", event.item_range().start))
                                .on_click(move |_, window, cx| {
                                    crate::TextSelection::end(window, cx);
                                    cx.stop_propagation();
                                    handler(&event, window, cx);
                                })
                                .into_any_element(),
                            None => checkbox.into_any_element(),
                        }),
                )
            })
            .child(
                div()
                    // Include the body in intrinsic width measurement, while
                    // still letting it shrink and wrap in a constrained row.
                    .flex_auto()
                    .min_w_0()
                    .overflow_hidden()
                    // A done task steps back so the open ones stand out.
                    .when(checked == Some(true), |this| {
                        this.text_color(style.muted_foreground())
                    })
                    .child(content),
            )
    }
}
