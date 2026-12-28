use super::*;

impl InlineState {
    /// Save actually rendered text for selected text to use.
    pub(crate) fn set_text(&mut self, text: SharedString) {
        self.text = text;
    }
}

impl PaintedSelectionLayout {
    pub(super) fn new(layout: &TextLayout, rows: Arc<AlignedRows>) -> Self {
        Self {
            lines: layout.line_layouts(),
            rows,
            bounds: layout.bounds(),
            line_height: layout.line_height(),
            len: layout.len(),
        }
    }
}

impl Inline {
    /// Editor seam (design D3): report this leaf's layout and take the
    /// editor's backgrounds. Inert unless the state carries an editor key
    /// and an editor sink is installed.
    pub(super) fn report_to_editor(&mut self) {
        // The sink (a thread-local read) is checked first: outside an
        // editor's prepaint no lock is taken.
        let Some(sink) = super::super::editor_seam::current() else {
            return;
        };
        if let Some((key, start)) = self.editor_piece {
            let layout = self.aligned_layout();
            let end = start + layout.len();
            sink.report_text_piece(key, start, &layout);
            self.range_backgrounds
                .extend(
                    sink.backgrounds(key)
                        .into_iter()
                        .filter_map(|(range, color)| {
                            let (lo, hi) = (range.start.max(start), range.end.min(end));
                            (lo < hi).then(|| (lo - start..hi - start, color))
                        }),
                );
            self.range_lines
                .extend(sink.lines(key).into_iter().filter_map(|(range, line)| {
                    let (lo, hi) = (range.start.max(start), range.end.min(end));
                    (lo < hi).then(|| (lo - start..hi - start, line))
                }));
            return;
        }
        let Some(key) = self.state.lock().ok().and_then(|state| state.editor_key) else {
            return;
        };
        sink.report(key, &self.aligned_layout());
        self.range_backgrounds.extend(sink.backgrounds(key));
        self.range_lines.extend(
            sink.lines(key)
                .into_iter()
                .filter(|(range, _)| range.start < range.end),
        );
    }

    pub(in super::super) fn new(
        state: Arc<Mutex<InlineState>>,
        links: Vec<(Range<usize>, LinkMark)>,
        highlights: Vec<(Range<usize>, InlineHighlight)>,
        link_click_handler: Option<Arc<LinkClickHandlerFn>>,
    ) -> Self {
        let text = state
            .lock()
            .map(|state| state.text.clone())
            .unwrap_or_default();

        Self {
            links: Rc::new(links),
            highlights,
            text: text.clone(),
            styled_text: StyledText::new(text),
            text_style: None,
            paint_origin: None,
            selection_bounds: None,
            paragraph_rows: None,
            selection_source: None,
            range_backgrounds: Vec::new(),
            range_lines: Vec::new(),
            reveal: None,
            link_click_handler,
            link_tooltip: false,
            retained_key: None,
            handed_over: false,
            editor_piece: None,
            align: None,
            base_rtl: None,
            stretch: None,
            rows: Arc::new(AlignedRows::identity()),
            state,
        }
    }

    /// Report this text as a fragment of the editor leaf `key`, starting at
    /// the leaf's byte `start` (see `report_to_editor`).
    pub(in super::super) fn editor_piece(mut self, piece: Option<(u64, usize)>) -> Self {
        self.editor_piece = piece;
        self
    }

    pub(in super::super) fn selection_bounds(mut self, bounds: Bounds<Pixels>) -> Self {
        self.selection_bounds = Some(bounds);
        self
    }

    pub(in super::super) fn selection_source(
        mut self,
        state: Arc<Mutex<InlineState>>,
        range: Range<usize>,
    ) -> Self {
        self.selection_source = Some((state, range));
        self
    }

    pub(super) fn layout_selections(
        &self,
        text_layout: &AlignedLayout,
        bounds: &Bounds<Pixels>,
        cx: &mut App,
    ) -> (bool, bool, Option<Selection>) {
        let Some(text_view_state) = GlobalState::global(cx).text_view_state() else {
            return (false, false, None);
        };

        let text_view_state = text_view_state.read(cx);
        let is_selectable = text_view_state.is_selectable();
        if !is_selectable {
            return (false, false, None);
        }

        if text_view_state.is_all_selected() {
            return (is_selectable, true, Some((0..self.text.len()).into()));
        }

        if text_view_state.preserve_inline_selection {
            let selection = if let Some((source, range)) = &self.selection_source {
                source
                    .lock()
                    .ok()
                    .and_then(|state| state.selection)
                    .and_then(|selection| {
                        let start = selection.start.max(range.start);
                        let end = selection.end.min(range.end);
                        (start < end)
                            .then(|| Selection::new(start - range.start, end - range.start))
                    })
            } else {
                self.state.lock().ok().and_then(|state| state.selection)
            };
            return (true, selection.is_some(), selection);
        }

        if let Some(selection) = text_view_state.multi_click_selection() {
            if selection.kind == TextViewMultiClickKind::Line {
                return (
                    true,
                    true,
                    selection
                        .line_bounds
                        .filter(|row| row.contains(&bounds.center()))
                        .map(|_| Selection::new(0, self.text.len())),
                );
            }
            return (
                is_selectable,
                true,
                selection_for_multi_click(
                    &self.text,
                    text_layout,
                    *bounds,
                    selection.pos,
                    selection.kind,
                )
                .map(Selection::from),
            );
        }

        let Some((selection_start, selection_end)) = text_view_state.painted_selection_points(cx)
        else {
            return (is_selectable, false, None);
        };
        (
            true,
            true,
            project_selection(
                &self.text,
                text_layout,
                self.selection_bounds,
                selection_start,
                selection_end,
            ),
        )
    }

    /// The caret line boxes at the two ends of a painted selection, where the
    /// touch handles are drawn.
    pub(super) fn selection_edges(
        selection: &Selection,
        text_layout: &AlignedLayout,
    ) -> Option<(Bounds<Pixels>, Bounds<Pixels>)> {
        let (start, end) = (
            selection.start.min(selection.end),
            selection.start.max(selection.end),
        );
        let line_height = text_layout.line_height();
        Some((
            crate::touch_selection::caret_line_box(
                text_layout.position_for_index(start)?,
                line_height,
            ),
            crate::touch_selection::caret_line_box(
                text_layout.position_for_index(end)?,
                line_height,
            ),
        ))
    }
}
