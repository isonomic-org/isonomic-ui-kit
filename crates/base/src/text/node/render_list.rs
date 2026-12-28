use super::*;

impl BlockNode {
    pub(super) fn render_list_item(
        item: &BlockNode,
        ix: usize,
        options: NodeRenderOptions,
        node_cx: &NodeContext,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        match item {
            BlockNode::ListItem {
                children,
                spread,
                checked,
                task_marker,
                span,
            } => {
                let body = body_font_size(node_cx, window);
                // A width set on the list marker is the indent for the whole
                // item: nested lists and continuation lines follow it too.
                let indent = match node_cx.style.list_style_for(options.ordered).min_size.width {
                    Some(gpui::Length::Definite(DefiniteLength::Absolute(
                        gpui::AbsoluteLength::Pixels(width),
                    ))) => width,
                    _ => body * 1.4,
                };
                let rtl = start_direction(children, cx).is_rtl();
                let task_toggle = match (&node_cx.task_toggle_handler, checked, span, task_marker) {
                    (Some(handler), Some(checked), Some(item), Some(marker)) => Some((
                        handler.clone(),
                        TaskToggleEvent::new(
                            !checked,
                            item.start..item.end,
                            marker.start..marker.end,
                        ),
                    )),
                    _ => None,
                };
                div()
                    .w_full()
                    .min_w_0()
                    // Items breathe a little apart, less than paragraphs do.
                    .when(ix > 0, |this| this.pt(body * 0.25))
                    .when(*spread, |this| this.child(div()))
                    .children({
                        let mut items: Vec<Div> = Vec::with_capacity(children.len().max(1));

                        // An item without words ("12.", "-") still draws its
                        // marker, on a line of its own, as browsers do.
                        if children.is_empty() {
                            items.push(Self::render_list_item_row(
                                div().min_h(window.line_height()).into_any_element(),
                                ix,
                                options,
                                *checked,
                                task_toggle.clone(),
                                &node_cx.style,
                                window.line_height(),
                                indent,
                                rtl,
                            ));
                        }

                        for (child_ix, child) in children.iter().enumerate() {
                            match child {
                                BlockNode::Paragraph { .. } => {
                                    let continuation = child_ix > 0;
                                    let last_not_list = continuation
                                        && !matches!(
                                            children[child_ix - 1],
                                            BlockNode::List { .. }
                                        );

                                    let text = child.render_block(
                                        NodeRenderOptions {
                                            depth: options.depth + 1,
                                            todo: checked.is_some(),
                                            is_last: true,
                                            ..options
                                        },
                                        node_cx,
                                        window,
                                        cx,
                                    );

                                    // Continuation paragraph — stack vertically below
                                    // the previous row, indented to align with the text
                                    // column (past bullet/number prefix).
                                    if last_not_list {
                                        if let Some(preceding_row) = items.pop() {
                                            items.push(
                                                div().child(preceding_row).child(
                                                    div()
                                                        .w_full()
                                                        .map(|this| start_pad(this, rtl, indent))
                                                        .overflow_hidden()
                                                        .child(text),
                                                ),
                                            );
                                            continue;
                                        }
                                    }

                                    // A paragraph after a nested sub-list still
                                    // belongs to this item: it takes no marker of
                                    // its own, but lines up with the item's text.
                                    if continuation {
                                        items.push(
                                            div()
                                                .w_full()
                                                .min_w_0()
                                                .map(|this| start_pad(this, rtl, indent))
                                                .overflow_hidden()
                                                .child(text),
                                        );
                                        continue;
                                    }

                                    items.push(Self::render_list_item_row(
                                        text,
                                        ix,
                                        options,
                                        *checked,
                                        task_toggle.clone(),
                                        &node_cx.style,
                                        window.line_height(),
                                        indent,
                                        rtl,
                                    ));
                                }
                                BlockNode::List { .. } => {
                                    let nested = if rtl {
                                        div().mr(indent)
                                    } else {
                                        div().ml(indent)
                                    };
                                    items.push(nested.child(child.render_block(
                                        NodeRenderOptions {
                                            depth: options.depth + 1,
                                            todo: checked.is_some(),
                                            is_last: true,
                                            ..options
                                        },
                                        node_cx,
                                        window,
                                        cx,
                                    )));
                                }
                                BlockNode::Root { .. }
                                | BlockNode::Heading { .. }
                                | BlockNode::Blockquote { .. }
                                | BlockNode::Surface { .. }
                                | BlockNode::CodeBlock(_)
                                | BlockNode::Custom { .. }
                                | BlockNode::Table(_)
                                | BlockNode::HorizontalRule { .. } => {
                                    let block = child.render_block(
                                        NodeRenderOptions {
                                            depth: options.depth + 1,
                                            todo: checked.is_some(),
                                            is_last: true,
                                            ..options
                                        },
                                        node_cx,
                                        window,
                                        cx,
                                    );

                                    if child_ix == 0 {
                                        items.push(Self::render_list_item_row(
                                            block,
                                            ix,
                                            options,
                                            *checked,
                                            task_toggle.clone(),
                                            &node_cx.style,
                                            window.line_height(),
                                            indent,
                                            rtl,
                                        ));
                                    } else {
                                        // Indent continuation blocks to align with a
                                        // nested sub-list (`ml(indent)`) and with
                                        // continuation paragraphs.
                                        items.push(
                                            div()
                                                .w_full()
                                                .min_w_0()
                                                .map(|this| start_pad(this, rtl, indent))
                                                .overflow_hidden()
                                                .child(block),
                                        );
                                    }
                                }
                                BlockNode::ListItem { .. }
                                | BlockNode::Break { .. }
                                | BlockNode::Definition { .. }
                                | BlockNode::Unknown => {}
                            }
                        }
                        items
                    })
                    .into_any_element()
            }
            _ => div().into_any_element(),
        }
    }
}
