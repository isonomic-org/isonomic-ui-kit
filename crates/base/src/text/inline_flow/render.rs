use super::*;

impl Element for InlineFlow {
    type RequestLayoutState = InlineFlowLayoutState;
    type PrepaintState = Vec<FlowPaintItem>;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let frame_state = window.with_optional_element_state(id, |state, _| {
            let state: Rc<RefCell<InlineFlowFrameState>> = state.flatten().unwrap_or_default();
            (state.clone(), Some(state))
        });
        let measure_items = self.items.iter().map(MeasureItem::from).collect::<Vec<_>>();
        // A measured-layout callback runs after the parent's text-style stack
        // is gone. Capture every resolved typography input while this element
        // is still requested under its Markdown block (notably headings).
        let typography = InlineFlowTypography {
            text_style: window.text_style(),
            rem_size: window.rem_size(),
            line_height: window.line_height(),
            align: self
                .align
                .unwrap_or_else(|| window.text_style().text_align.into()),
        };
        let image_sizes = measure_items
            .iter()
            .enumerate()
            .map(|(ix, item)| match item {
                MeasureItem::Image {
                    source,
                    width,
                    height,
                } => Some(measure_image_size(
                    ix,
                    source,
                    *width,
                    *height,
                    typography.line_height,
                    typography.rem_size,
                    window,
                    cx,
                )),
                MeasureItem::Text { .. } | MeasureItem::Object { .. } => None,
            })
            .collect::<Vec<_>>();
        let objects = prepare_objects(&measure_items, &typography.text_style, window, cx);
        frame_state.borrow_mut().set_key(FlowLayoutKey {
            items: measure_items,
            image_sizes,
            typography: typography.clone(),
        });
        let layout_state = InlineFlowLayoutState {
            typography: typography.clone(),
            frame_state: frame_state.clone(),
            current: Rc::default(),
        };
        let current = layout_state.current.clone();

        let layout_id = window.request_measured_layout(Default::default(), {
            move |known_dimensions, available_space, window, _cx| {
                let wrap_width = if typography.text_style.white_space == WhiteSpace::Normal {
                    known_dimensions.width.or(match available_space.width {
                        AvailableSpace::Definite(width) => Some(width),
                        _ => None,
                    })
                } else {
                    None
                };
                let mut state = frame_state.borrow_mut();
                if let Some(layout) = state.layout_at(wrap_width) {
                    let size = layout.size;
                    *current.borrow_mut() = Some(layout);
                    return size;
                }
                let state = &mut *state;
                // `request_layout` sets the key before GPUI measures.
                let Some(key) = state.key.as_ref() else {
                    return Default::default();
                };
                let layout = window.with_rem_size(Some(typography.rem_size), |window| {
                    window.with_text_style(
                        Some(typography.text_style.subtract(&Default::default())),
                        |window| {
                            layout_measured_flow(
                                &key.items,
                                &key.image_sizes,
                                &objects,
                                &typography.text_style,
                                wrap_width,
                                typography.align,
                                window,
                            )
                        },
                    )
                });
                let size = layout.size;
                let layout = Rc::new(layout);
                *current.borrow_mut() = Some(layout.clone());
                state.push_layout(layout);
                size
            }
        });

        (layout_id, layout_state)
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let frame_state = request_layout.frame_state.clone();
        let Some(layout) = request_layout.current.borrow().clone() else {
            return Vec::new();
        };
        let typography = request_layout.typography.clone();
        let text_style = &typography.text_style;
        let mut elements = Vec::with_capacity(layout.fragments.len());

        // A reveal goes to the fragment it starts in. A line break lays out
        // no fragment, so a reveal starting on one, or on an empty line, goes
        // to the next fragment of its text, or to the last when none follows.
        let reveal_fragment = layout
            .fragments
            .iter()
            .enumerate()
            .filter_map(|(ix, fragment)| {
                let PositionedFragment::Text {
                    item_ix,
                    source_range,
                    ..
                } = fragment
                else {
                    return None;
                };
                let InlineFlowItem::Text {
                    reveal: Some(reveal),
                    ..
                } = &self.items[*item_ix]
                else {
                    return None;
                };
                Some((ix, source_range.end > reveal.offset()))
            })
            .reduce(|found, next| if found.1 { found } else { next })
            .map(|(ix, _)| ix);

        // Editor leaf byte offset where each item starts: text items count
        // their bytes, images and custom nodes one U+FFFC.
        let editor = self.editor_key.zip(super::super::editor_seam::current());
        // Ordinary TextViews do not allocate editor bookkeeping.
        let item_starts: Vec<usize> = if let Some((key, sink)) = &editor {
            sink.begin_pieces(*key);
            let mut at = 0;
            self.items
                .iter()
                .map(|item| {
                    let start = at;
                    at += match item {
                        InlineFlowItem::Text { text, .. } => text.len(),
                        _ => EDITOR_ATOM_LEN,
                    };
                    start
                })
                .collect()
        } else {
            Vec::new()
        };
        if let Some((key, sink)) = &editor {
            for (start, line_bounds) in &layout.empty_lines {
                // Flow layout uses a one-byte object placeholder; the public
                // leaf coordinate space uses the three-byte U+FFFC instead.
                let mut flow_start = 0;
                let mut leaf_start = 0;
                for item in &self.items {
                    let len = match item {
                        InlineFlowItem::Text { text, .. } => text.len(),
                        _ => IMAGE_LEN,
                    };
                    if flow_start + len > *start {
                        break;
                    }
                    flow_start += len;
                    leaf_start += match item {
                        InlineFlowItem::Text { text, .. } => text.len(),
                        _ => EDITOR_ATOM_LEN,
                    };
                }
                sink.report_empty_piece(
                    *key,
                    leaf_start + start - flow_start,
                    Bounds::new(bounds.origin + line_bounds.origin, line_bounds.size),
                );
            }
        }
        let decorations = editor.as_ref().map(|(key, sink)| sink.backgrounds(*key));
        let report_box = |item_ix: usize, bounds: Bounds<Pixels>| {
            let mut overlays = Vec::new();
            if let Some((key, sink)) = &editor {
                let start = item_starts[item_ix];
                let end = start + EDITOR_ATOM_LEN;
                sink.report_box_piece(*key, start..end, bounds);
                for (range, color) in decorations.as_deref().unwrap_or_default() {
                    if range.start < range.end && range.start < end && range.end > start {
                        overlays.push((bounds, *color));
                    }
                }
            }
            overlays
        };

        // A triple click anywhere in the flow selects the whole paragraph,
        // every row of it, as it does in a paragraph of plain text.
        let paragraph_rows = paragraph_rows(&layout.fragments, bounds);
        let mut text_fragment_count = 0;
        for (fragment_ix, fragment) in layout.fragments.iter().enumerate() {
            match fragment {
                PositionedFragment::Object {
                    item_ix,
                    origin,
                    object,
                    selection_bounds,
                } => {
                    let InlineFlowItem::Object {
                        text,
                        id,
                        accessibility_label,
                        selected,
                        link,
                        ..
                    } = &self.items[*item_ix]
                    else {
                        continue;
                    };
                    let object_size = object.metrics.size;
                    let overlays =
                        report_box(*item_ix, Bounds::new(bounds.origin + *origin, object_size));
                    let mut element = InlineObject::new(
                        ("inline-object", *id),
                        text.clone(),
                        accessibility_label.clone(),
                        (**object).clone(),
                        selected.clone(),
                        Bounds::new(
                            bounds.origin + selection_bounds.origin,
                            selection_bounds.size,
                        ),
                        paragraph_rows,
                    )
                    .link(link.clone(), self.link_click_handler.clone())
                    .into_any_element();
                    element.prepaint_as_root(
                        bounds.origin + *origin,
                        size(
                            AvailableSpace::Definite(object_size.width),
                            AvailableSpace::Definite(object_size.height),
                        ),
                        window,
                        cx,
                    );
                    elements.push(FlowPaintItem {
                        element,
                        background: None,
                        overlays,
                    });
                }
                PositionedFragment::Text {
                    item_ix,
                    origin,
                    size: fragment_size,
                    source_range,
                    font_size,
                    text,
                    links,
                    highlights,
                    selection_bounds,
                    code_background,
                    stretch,
                } => {
                    let InlineFlowItem::Text {
                        state: source_state,
                        backgrounds,
                        reveal,
                        ..
                    } = &self.items[*item_ix]
                    else {
                        continue;
                    };
                    let (origin, fragment_size, font_size) = (*origin, *fragment_size, *font_size);
                    let state = frame_state.borrow_mut().fragment_state(text_fragment_count);
                    text_fragment_count += 1;
                    if let Ok(mut state) = state.lock() {
                        state.set_text(text.clone());
                    }

                    let insets = code_insets(highlights, font_size, window.rem_size());
                    let background = code_background
                        .as_ref()
                        .map(|code| code.clone().offset(bounds.origin));
                    // The fragment's typography: the flow's style at the
                    // fragment's size, on one line. Fragments are already
                    // wrapped, so this leaf must not wrap independently.
                    let mut fragment_style = text_style.clone();
                    fragment_style.font_size = font_size.into();
                    fragment_style.line_height =
                        (fragment_size.height - insets.top - insets.bottom).into();
                    fragment_style.white_space = WhiteSpace::Nowrap;
                    let element = Inline::new(
                        state,
                        links.clone(),
                        highlights.clone(),
                        self.link_click_handler.clone(),
                    )
                    .selection_source(source_state.clone(), source_range.clone())
                    .range_backgrounds(slice_ranges(
                        backgrounds,
                        source_range.start,
                        source_range.end,
                        |range, color| (range, *color),
                    ))
                    .reveal(
                        reveal
                            .as_ref()
                            .filter(|_| reveal_fragment == Some(fragment_ix))
                            .map(|reveal| reveal.clamp(source_range.start, source_range.end)),
                    )
                    .text_style(fragment_style.clone())
                    // The flow places the fragment; its text sits at its left.
                    .align(Some(RowAlign::Left))
                    .stretch(stretch.clone());
                    let element = element.editor_piece(
                        editor
                            .as_ref()
                            .map(|(key, _)| (*key, item_starts[*item_ix] + source_range.start)),
                    );
                    let mut element = element
                        .selection_bounds(Bounds::new(
                            point(bounds.left(), bounds.top() + selection_bounds.top()),
                            size(bounds.size.width, selection_bounds.size.height),
                        ))
                        .paragraph_rows(paragraph_rows)
                        .paint_origin(bounds.origin + origin + point(insets.left, insets.top))
                        .into_any_element();
                    // The `Inline` is its own layout root, with no box around
                    // it: its text measures with the window's text style, so
                    // the fragment's style is pushed for the layout.
                    window.with_rem_size(Some(typography.rem_size), |window| {
                        window.with_text_style(
                            Some(fragment_style.subtract(&Default::default())),
                            |window| {
                                element.prepaint_as_root(
                                    bounds.origin + origin + point(insets.left, insets.top),
                                    size(
                                        AvailableSpace::Definite(
                                            fragment_size.width - insets.left - insets.right,
                                        ),
                                        AvailableSpace::Definite(
                                            fragment_size.height - insets.top - insets.bottom,
                                        ),
                                    ),
                                    window,
                                    cx,
                                );
                            },
                        );
                    });
                    elements.push(FlowPaintItem {
                        element,
                        background,
                        overlays: Vec::new(),
                    });
                }
                PositionedFragment::Image {
                    item_ix,
                    origin,
                    size: fragment_size,
                } => {
                    let InlineFlowItem::Image {
                        source,
                        link,
                        title,
                        ..
                    } = &self.items[*item_ix]
                    else {
                        continue;
                    };
                    let (origin, fragment_size) = (*origin, *fragment_size);
                    let overlays =
                        report_box(*item_ix, Bounds::new(bounds.origin + origin, fragment_size));
                    let mut element = Self::image_element(
                        elements.len(),
                        source,
                        link,
                        title.as_str(),
                        fragment_size,
                        self.link_click_handler.clone(),
                    );
                    element.prepaint_as_root(
                        bounds.origin + origin,
                        size(
                            AvailableSpace::Definite(fragment_size.width),
                            AvailableSpace::Definite(fragment_size.height),
                        ),
                        window,
                        cx,
                    );
                    elements.push(FlowPaintItem {
                        element,
                        background: None,
                        overlays,
                    });
                }
            }
        }

        frame_state
            .borrow_mut()
            .fragment_states
            .truncate(text_fragment_count);

        elements
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let preserve_selection = crate::GlobalState::global(cx)
            .text_view_state()
            .is_some_and(|view| view.read(cx).preserve_inline_selection);
        for item in &self.items {
            if !preserve_selection
                && let InlineFlowItem::Text { state, .. } = item
                && let Ok(mut state) = state.lock()
            {
                state.selection = None;
            }
        }
        let radius = crate::Theme::global(cx).tokens.radius.sm;
        for FlowPaintItem {
            element,
            background,
            overlays,
        } in prepaint
        {
            if let Some(code) = background {
                let mut style = gpui::Style::default();
                style.corner_radii = gpui::Corners {
                    top_left: radius.into(),
                    top_right: radius.into(),
                    bottom_left: radius.into(),
                    bottom_right: radius.into(),
                };
                style.refine(&code.style);
                style.paint(code.bounds, window, cx, |_, _| {});
            }
            element.paint(window, cx);
            for (bounds, color) in overlays {
                window.paint_quad(gpui::fill(*bounds, *color));
            }
        }
    }
}
