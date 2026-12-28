use super::*;

impl IntoElement for TableCellElement {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for TableCellElement {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.0.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        // Prepaint runs for the whole window before any text paints, so the
        // cell that holds the anchor is known to all text, in every view.
        if let Some(view) = GlobalState::global(cx).text_view_state() {
            view.read(cx)
                .selection_adapter
                .record_table_cell(bounds, cx);
        }
        GlobalState::global(cx).push_table_cell(bounds);
        self.0.prepaint(window, cx);
        GlobalState::global(cx).pop_table_cell();
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        GlobalState::global(cx).push_table_cell(bounds);
        self.0.paint(window, cx);
        GlobalState::global(cx).pop_table_cell();
    }
}

impl IntoElement for CustomBlockElement {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for CustomBlockElement {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.content.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.content.prepaint(window, cx);
        if let Some(reveal) = &self.reveal {
            // A list scrolls to its edge, which layout may miss by a fraction of
            // a pixel.
            let slack = px(0.5);
            let view = window.content_mask().bounds;
            let inside =
                bounds.top() >= view.top() - slack && bounds.bottom() <= view.bottom() + slack;
            // A block taller than the view has no place to scroll to where it
            // fits, and asking from each edge in turn would never settle.
            let fills =
                bounds.top() <= view.top() + slack && bounds.bottom() >= view.bottom() - slack;
            let visible = inside || fills;
            if !visible {
                window.request_autoscroll(bounds);
            }
            reveal.report(bounds, visible);
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let view = GlobalState::global(cx).text_view_state();
        let selection = view.as_ref().and_then(|view| {
            let state = view.read(cx);
            if !state.is_selectable() {
                return None;
            }
            if state.is_all_selected() {
                return Some(BlockSelection::Full);
            }
            if state.preserve_inline_selection {
                return self.state.selection();
            }
            let (start, end) = state.painted_selection_points(cx)?;
            custom_block_selection(bounds, start, end)
        });
        self.state.set_selection(selection);
        if let Some(view) = &view {
            if view.read(cx).is_selectable() {
                view.read(cx).selection_adapter.register_copy_projection(
                    super::super::selection_adapter::CopyProjection::CustomBlock(
                        CustomBlockSelectionProjection {
                            state: self.state.clone(),
                            bounds,
                        },
                    ),
                    cx,
                );
            }
            let visible = bounds.intersect(&window.content_mask().bounds);
            if view.read(cx).is_selectable()
                && visible.size.width > Pixels::ZERO
                && visible.size.height > Pixels::ZERO
            {
                view.read(cx)
                    .selection_adapter
                    .register_inline(vec![visible]);
            }
        }
        self.content.paint(window, cx);
        if selection == Some(BlockSelection::Full)
            && let Some(view) = &view
        {
            let color = view.read(cx).text_view_style.selection();
            window.paint_quad(gpui::fill(bounds, color));
        }
    }
}

impl BlockNode {
    /// Whether this block shows nothing: a link definition, a comment, a `<br>`.
    pub(super) fn draws_nothing(&self) -> bool {
        match self {
            Self::Definition { .. } | Self::Break { .. } | Self::Unknown => true,
            Self::Root { children, .. } => children.iter().all(Self::draws_nothing),
            Self::Paragraph(paragraph) => paragraph.children().iter().all(|inline| {
                inline.as_image().is_none()
                    && inline.as_custom().is_none()
                    && inline.text().trim().is_empty()
            }),
            _ => false,
        }
    }
}

impl ParagraphRender {
    /// The links drawn as links, resolved and replaced.
    pub(super) fn drawn_links(&self) -> Vec<(Range<usize>, LinkMark)> {
        self.links
            .iter()
            .zip(&self.replaced)
            .filter_map(|((range, _), link)| Some((range.clone(), link.clone()?)))
            .collect()
    }
}

impl Paragraph {
    /// The text, highlights and (unresolved) links of a text-only paragraph,
    /// from the cache when the style has not changed since they were built.
    pub(super) fn plain_render(
        &self,
        node_cx: &NodeContext,
        cx: &App,
    ) -> (
        SharedString,
        Vec<(Range<usize>, InlineHighlight)>,
        Vec<(Range<usize>, LinkMark)>,
    ) {
        let mono_font = cx.theme().tokens.typography.mono;
        let background = cx.theme().tokens.colors.background;
        if let Ok(cache) = self.render_cache.0.lock()
            && let Some(cached) = cache.as_ref()
            && (Arc::ptr_eq(&cached.style, &node_cx.style) || *cached.style == *node_cx.style)
            && cached.mono_font == mono_font
            && cached.background == background
            && cached
                .links
                .iter()
                .zip(&cached.replaced)
                .all(|((_, link), replaced)| node_cx.link(link, cx) == *replaced)
        {
            return (
                cached.text.clone(),
                foreground_highlights(
                    cached.highlights.clone(),
                    &cached.text,
                    0,
                    node_cx.foregrounds(self.leaf_key()),
                ),
                cached.drawn_links(),
            );
        }

        let mut text = String::new();
        let mut highlights: Vec<(Range<usize>, InlineHighlight)> = vec![];
        let mut links: Vec<(Range<usize>, LinkMark)> = vec![];
        let mut replaced = vec![];
        let mut offset = 0;
        for inline_node in &self.children {
            let text_len = inline_node.text.len();
            text.push_str(&inline_node.text);
            let mut node_highlights = vec![];
            for (range, style) in &inline_node.marks {
                let inner_range = (offset + range.start)..(offset + range.end);
                let mut highlight = mark_highlight(style, node_cx, cx);
                if let Some(link_mark) = style.link.clone() {
                    let link = node_cx.link(&link_mark, cx);
                    if link.is_some() {
                        highlight.style.color = Some(node_cx.style.link());
                        highlight.style.underline = Some(link_underline(&node_cx.style));
                    }
                    links.push((inner_range.clone(), link_mark));
                    replaced.push(link);
                }
                node_highlights.push((inner_range, highlight));
            }
            append_node_highlights(&mut highlights, node_highlights);
            offset += text_len;
        }
        let text = SharedString::from(text);
        let render = Arc::new(ParagraphRender {
            style: node_cx.style.clone(),
            mono_font,
            background,
            text: text.clone(),
            highlights: highlights.clone(),
            links,
            replaced,
        });
        let links = render.drawn_links();
        if let Ok(mut cache) = self.render_cache.0.lock() {
            *cache = Some(render);
        }
        let highlights =
            foreground_highlights(highlights, &text, 0, node_cx.foregrounds(self.leaf_key()));
        (text, highlights, links)
    }
}

impl Paragraph {
    /// The children changed, so what was derived from them is stale.
    pub(super) fn invalidate_render_cache(&mut self) {
        self.render_cache = ParagraphRenderCache::default();
    }
}

impl CodeBlock {
    pub(super) fn render(
        &self,
        options: &NodeRenderOptions,
        node_cx: &NodeContext,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let style = &node_cx.style;
        let leaf_key = self.span.map(|span| TextLeafKey::block(span.start));
        // The language sits quietly in the top-right corner, where custom
        // actions go instead when the caller provides them; the top padding
        // keeps the first line clear of it. Like the actions, it stays out of
        // the scrolled content so it holds its corner.
        let lang_label = self
            .lang()
            .filter(|lang| !lang.is_empty() && node_cx.code_block_actions.is_none())
            .map(|lang| {
                div()
                    .absolute()
                    .top(px(7.))
                    .right_3()
                    .font_family(cx.theme().tokens.typography.sans)
                    .text_size(cx.theme().tokens.typography.xs.size)
                    .line_height(px(16.))
                    .text_color(style.muted_foreground())
                    .child(lang)
            });

        let block = div()
            .w_full()
            .min_w_0()
            .px_4()
            .pt(if lang_label.is_some() {
                px(28.)
            } else {
                px(14.)
            })
            .pb(px(14.))
            .bg(style.code_background())
            .border_1()
            .border_color(style.border())
            .font_family(cx.theme().tokens.typography.mono)
            .text_size(cx.theme().tokens.typography.mono_md.size)
            .line_height(relative(1.6))
            .relative()
            .refine_style(&style.code_block())
            .child(
                Inline::new(
                    self.state.clone(),
                    vec![],
                    fade_highlights(
                        node_cx
                            .code_block_highlighter
                            .as_ref()
                            .map(|highlighter| self.highlighted_styles(highlighter))
                            .unwrap_or_default()
                            .into_iter()
                            .map(|(range, style)| (range, InlineHighlight::from(style)))
                            .collect(),
                        node_cx.stream_fades(leaf_key),
                    ),
                    node_cx.link_click_handler.clone(),
                )
                .range_backgrounds(node_cx.range_backgrounds(leaf_key).to_vec())
                .reveal(node_cx.reveal_at(leaf_key, 0, self.code().len())),
            );
        let actions = node_cx.code_block_actions.clone().map(|actions| {
            div()
                .id("actions")
                .absolute()
                .top_2()
                .right_2()
                .bg(style.code_background())
                .rounded(cx.theme().tokens.radius.md)
                .child(actions(&self, window, cx))
        });
        // The id scopes the caller's action ids per code block, so plain ids
        // like `"copy"` don't collide across blocks.
        let id = block_element_id("codeblock", self.span, options.ix);
        let block = if matches!(style.code_block().overflow.y, Some(Overflow::Scroll)) {
            let scroll_handle = window
                .use_keyed_state(
                    block_element_id("codeblock-scroll", self.span, options.ix),
                    cx,
                    |_, _| ScrollHandle::default(),
                )
                .read(cx)
                .clone();
            // Scroll mode is opted in by setting `style.code_block`'s
            // `overflow.y` to `Overflow::Scroll`.
            // The mask consumes the wheel in the capture phase, so an ancestor
            // `gpui::list` doesn't scroll on the same event. Mask, scrollbar
            // and actions are siblings of the scrolled block, so they stay
            // pinned to the viewport instead of moving with the code.
            div()
                .id(id.clone())
                .w_full()
                .min_w_0()
                .relative()
                .child(block.id("scroll").track_scroll(&scroll_handle))
                .child(ScrollableMask::new(Axis::Vertical, &scroll_handle).id(id))
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .child(Scrollbar::vertical(&scroll_handle)),
                )
                .children(actions)
                .children(lang_label)
                .into_any_element()
        } else {
            // Without actions nothing under the block needs element state.
            match actions {
                Some(actions) => block.id(id).child(actions).into_any_element(),
                None => block.children(lang_label).into_any_element(),
            }
        };

        gapped(
            block,
            if options.is_last {
                rems(0.)
            } else {
                style.paragraph_gap()
            },
        )
    }
}
