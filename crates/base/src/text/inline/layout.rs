use super::*;

impl InlineHighlight {
    pub(in super::super) fn font_size(&self, body: Pixels, rem_size: Pixels) -> Pixels {
        self.code_style
            .as_ref()
            .and_then(|style| style.text.font_size)
            .map(|size| size.to_pixels(rem_size))
            .filter(|size| size.as_f32().is_finite() && *size > Pixels::ZERO)
            .unwrap_or(body * self.font_size_scale.unwrap_or(1.))
    }

    /// Insets used by shaping, wrapping, painting, and table measurement alike.
    pub(in super::super) fn code_insets(
        &self,
        font_size: Pixels,
        rem_size: Pixels,
    ) -> Edges<Pixels> {
        if self.font_size_scale.is_none() {
            return Edges::default();
        }
        let mut insets = Edges {
            top: Pixels::ZERO,
            bottom: Pixels::ZERO,
            left: px(super::super::inline_flow::INLINE_CODE_PADDING),
            right: px(super::super::inline_flow::INLINE_CODE_PADDING),
        };
        if let Some(style) = &self.code_style {
            for (inset, padding, border) in [
                (&mut insets.top, style.padding.top, style.border_widths.top),
                (
                    &mut insets.right,
                    style.padding.right,
                    style.border_widths.right,
                ),
                (
                    &mut insets.bottom,
                    style.padding.bottom,
                    style.border_widths.bottom,
                ),
                (
                    &mut insets.left,
                    style.padding.left,
                    style.border_widths.left,
                ),
            ] {
                if let Some(padding) = padding {
                    *inset = padding
                        .to_pixels(font_size.into(), rem_size)
                        .max(Pixels::ZERO);
                }
                if let Some(border) = border {
                    *inset += border.to_pixels(rem_size).max(Pixels::ZERO);
                }
            }
        }
        insets
    }

    /// Layers `other` over `self`, the way [`HighlightStyle::highlight`] does.
    pub(super) fn highlight(mut self, other: &InlineHighlight) -> Self {
        self.style = self.style.highlight(other.style);
        if other.font_family.is_some() {
            self.font_family = other.font_family.clone();
        }
        if other.font_size_scale.is_some() {
            self.font_size_scale = other.font_size_scale;
        }
        if other.code_style.is_some() {
            self.code_style = other.code_style.clone();
        }
        self
    }
}

impl PaintedSelectionLayout {
    pub(super) fn position_for_index(&self, index: usize) -> Option<Point<Pixels>> {
        let mut origin = self.bounds.origin;
        let mut start = 0;
        for line in &self.lines {
            let end = start + line.len();
            if index < start {
                break;
            }
            if index <= end {
                let position = origin + line.position_for_index(index - start, self.line_height)?;
                return Some(
                    self.rows
                        .to_drawn(self.bounds.origin, self.line_height, position),
                );
            }
            origin.y += line.size(self.line_height).height;
            start = end + 1;
        }
        None
    }

    pub(super) fn rows_extent(&self) -> (Pixels, Pixels) {
        let top = self.bounds.top();
        let mut last_line_top = top;
        for line in self.lines.iter().take(self.lines.len().saturating_sub(1)) {
            last_line_top += line.size(self.line_height).height;
        }
        let last_row_top = self.lines.last().map_or(top, |line| {
            last_line_top + line.wrap_boundaries.len() as f32 * self.line_height
        });
        (top, last_row_top + self.line_height)
    }
}

impl InlineSelectionProjection {
    pub(in super::super) fn reset(&self) {
        if let Some(source) = self.source.upgrade()
            && let Ok(mut source) = source.lock()
        {
            source.selection = None;
        }
    }

    pub(in super::super) fn project(&self, start: Point<Pixels>, end: Point<Pixels>) {
        let Some(source) = self.source.upgrade() else {
            return;
        };
        let selection =
            project_selection(&self.text, &self.layout, self.selection_bounds, start, end);
        if let Some(selection) = selection
            && let Ok(mut source) = source.lock()
        {
            let start = self.range.start + selection.start;
            let end = self.range.start + selection.end;
            source.selection = Some(match source.selection {
                Some(previous) => Selection::new(previous.start.min(start), previous.end.max(end)),
                None => Selection::new(start, end),
            });
        }
    }
}

impl Inline {
    /// Hands the shaped text to the next frame (see [`RetainedLayout`]).
    /// Called after prepaint, so an element that is laid out but never
    /// painted (scrolled out of view) keeps its layout too; paint takes it
    /// back for the duration of painting.
    ///
    /// When another element of the same state already handed one over this
    /// frame (the same document shown twice), this one keeps its own: the
    /// table holds one layout per state, and an element must never be left
    /// to paint without its shaped text.
    pub(super) fn retain_styled_text(&mut self, cx: &App) {
        if self.handed_over || self.retained_key.is_none() || has_retained_layout(&self.state) {
            return;
        }
        let Some((runs, text_style)) = self.retained_key.take() else {
            return;
        };
        retain_layout(
            &self.state,
            RetainedLayout {
                state: Arc::downgrade(&self.state),
                styled_text: mem::replace(&mut self.styled_text, StyledText::new("")),
                text: self.text.clone(),
                runs,
                text_style,
                base_rtl: self.base_rtl,
            },
            cx.try_global::<RetainedLayoutCleanup>()
                .map(|cleanup| &cleanup.sender),
        );
        self.handed_over = true;
    }

    /// Takes the shaped text back from the table for painting. `false` when
    /// it is gone, in which case there is nothing to paint with.
    pub(super) fn reclaim_styled_text(&mut self) -> bool {
        if !self.handed_over {
            return true;
        }
        let Some(retained) = take_retained_layout(&self.state) else {
            return false;
        };
        self.styled_text = retained.styled_text;
        self.retained_key = Some((retained.runs, retained.text_style));
        self.handed_over = false;
        true
    }

    /// Align the rows of the text; `None` follows the inherited text style.
    pub(in super::super) fn align(mut self, align: Option<RowAlign>) -> Self {
        self.align = align;
        self
    }

    /// Read the text in the direction the host gave its paragraph, when
    /// the `bidi-direction` feature is on; otherwise the first strong
    /// character decides, as it does for `None`.
    pub(in super::super) fn base_direction(
        mut self,
        direction: Option<crate::LayoutDirection>,
    ) -> Self {
        if cfg!(all(feature = "bidi-direction", not(feature = "gpui-fast"))) {
            self.base_rtl = direction.map(|direction| direction.is_rtl());
        }
        self
    }

    /// Draw this text as one piece of an aligned flow row: see [`FlowPiece`].
    pub(in super::super) fn stretch(mut self, stretch: Option<FlowPiece>) -> Self {
        self.stretch = stretch;
        self
    }

    /// The laid-out text, with its rows where they are drawn.
    pub(super) fn aligned_layout(&self) -> AlignedLayout {
        AlignedLayout {
            layout: self.styled_text.layout().clone(),
            rows: self.rows.clone(),
            base_rtl: self.base_rtl,
        }
    }

    /// Where the rows of the laid-out text are drawn.
    /// Kept in the state across frames: rows are measured again only when
    /// the shaped lines, the width or the alignment change.
    pub(super) fn layout_rows(&self, window: &Window) -> Arc<AlignedRows> {
        let layout = self.styled_text.layout();
        let lines = layout.line_layouts();
        let align = match &self.stretch {
            Some(piece) => RowsKeyAlign::Stretch(piece.clone()),
            None => RowsKeyAlign::Align(
                self.align
                    .unwrap_or_else(|| window.text_style().text_align.into()),
            ),
        };
        let rtl = self.base_rtl == Some(true);
        if align == RowsKeyAlign::Align(RowAlign::Left) && !rtl {
            return Arc::new(AlignedRows::identity());
        }
        let key = RowsKey {
            lines: lines.to_vec(),
            width: layout.bounds().size.width,
            align,
        };
        let mut state = self.state.lock().ok();
        if let Some(state) = &state
            && let Some((cached, rows)) = &state.aligned_rows
            && *cached == key
        {
            return rows.clone();
        }
        let rows = Arc::new(match &key.align {
            RowsKeyAlign::Stretch(piece) => AlignedRows::stretched(
                &lines,
                &self.text,
                piece.extra,
                piece.gaps.clone(),
                piece.clamp.then_some(key.width),
            ),
            RowsKeyAlign::Align(align) => {
                AlignedRows::new(&lines, &self.text, *align, key.width, rtl)
            }
        });
        if let Some(state) = &mut state {
            state.aligned_rows = Some((key, rows.clone()));
        }
        rows
    }

    /// Use the resolved style captured by a deferred parent layout.
    pub(in super::super) fn text_style(mut self, text_style: TextStyle) -> Self {
        self.text_style = Some(text_style);
        self
    }

    pub(in super::super) fn paragraph_rows(mut self, rows: ParagraphRows) -> Self {
        self.paragraph_rows = Some(rows);
        self
    }

    /// Paint `backgrounds` behind the text. They are not part of the text
    /// runs, so changing them does not shape the text again.
    pub(in super::super) fn range_backgrounds(
        mut self,
        backgrounds: Vec<(Range<usize>, Hsla)>,
    ) -> Self {
        self.range_backgrounds = backgrounds;
        self
    }

    /// Scroll the line `reveal` starts on into view during prepaint.
    pub(in super::super) fn reveal(mut self, reveal: Option<RevealAt>) -> Self {
        self.reveal = reveal;
        self
    }

    /// Ask the enclosing list to scroll the line of the pending reveal into
    /// view, and report where it is and whether it is inside the visible
    /// area.
    pub(super) fn request_reveal(&self, window: &mut Window) {
        let Some(reveal) = &self.reveal else {
            return;
        };
        let text_layout = self.styled_text.layout();
        let bounds = text_layout.bounds();
        let line_height = text_layout.line_height();
        let glyphs = glyph_boxes(text_layout, &self.rows);
        // The glyph drawing the text at the offset, or, for text with no
        // glyph of its own such as a line break, the next glyph, or the last.
        let offset = reveal.offset();
        let (row, left, right) = range_boxes(&glyphs, offset..offset + 1)
            .first()
            .copied()
            .or_else(|| {
                glyphs
                    .iter()
                    .find(|glyph| glyph.text.start >= offset)
                    .or(glyphs.last())
                    .map(|glyph| (glyph.row, glyph.left, glyph.right))
            })
            .unwrap_or((0, Pixels::ZERO, Pixels::ZERO));
        let line = Bounds::from_corners(
            point(
                bounds.left() + left,
                bounds.top() + line_height * row as f32,
            ),
            point(
                bounds.left() + right.max(left + px(1.)),
                bounds.top() + line_height * (row + 1) as f32,
            ),
        );
        window.request_autoscroll(line);
        // A list scrolls the line to its edge, which layout may miss by a
        // fraction of a pixel.
        let visible = window.content_mask().bounds.dilate(px(0.5));
        reveal.report(
            line,
            line.top() >= visible.top() && line.bottom() <= visible.bottom(),
        );
    }

    /// Get link at given mouse position.
    pub(super) fn link_for_position(
        layout: &AlignedLayout,
        links: &Vec<(Range<usize>, LinkMark)>,
        position: Point<Pixels>,
    ) -> Option<LinkMark> {
        let offset = layout.index_for_position(position).ok()?;
        for (range, link) in links.iter() {
            if range.contains(&offset) {
                return Some(link.clone());
            }
        }

        None
    }

    /// Get the range of the link at given mouse position.
    pub(super) fn link_range_for_position(
        layout: &AlignedLayout,
        links: &[(Range<usize>, LinkMark)],
        position: Point<Pixels>,
    ) -> Option<Range<usize>> {
        let offset = layout.index_for_position(position).ok()?;
        links
            .iter()
            .find(|(range, _)| range.contains(&offset))
            .map(|(range, _)| range.clone())
    }

    /// One box per laid-out row, from the row's start to its last character,
    /// clipped to `mask_bounds`.
    ///
    /// Walks the wrapped line layouts rather than every character:
    /// [`TextLayout::position_for_index`] scans a line's rows and glyphs on
    /// each call, so a per-character walk cost O(chars × glyphs) for every
    /// selectable inline on every frame — the largest single cost of painting
    /// a long chat message while it scrolls.
    ///
    /// A row followed by another row (a wrap or a newline) is extended by half
    /// a line height past its last glyph: the character walk gave that width
    /// to a character whose successor sits on the next row, and the selection
    /// geometry was tuned against it.
    pub(super) fn text_line_bounds(
        text_layout: &PaintedSelectionLayout,
        line_height: Pixels,
        mask_bounds: Bounds<Pixels>,
    ) -> Vec<Bounds<Pixels>> {
        let origin = text_layout.bounds.origin;
        let lines = &text_layout.lines;
        let row_count: usize = lines
            .iter()
            .map(|line| line.wrap_boundaries.len() + 1)
            .sum();
        let mut line_bounds = Vec::with_capacity(row_count);
        let mut row_ix = 0;
        let mut y = origin.y;
        for line in lines {
            let layout = &line.unwrapped_layout;
            // Each row runs from its first drawn glyph to the next row's,
            // whichever way its text reads.
            let mut row_start = Pixels::ZERO;
            let row_ends = line
                .wrap_boundaries
                .iter()
                .map(|boundary| {
                    layout.runs[boundary.run_ix].glyphs[boundary.glyph_ix]
                        .position
                        .x
                })
                .chain([layout.width]);
            for row_end in row_ends {
                let shaped_width = row_end - row_start;
                let left = text_layout.rows.x(row_ix, Pixels::ZERO);
                let mut width = text_layout.rows.x(row_ix, shaped_width) - left;
                row_ix += 1;
                if row_ix < row_count {
                    width += line_height.half();
                }
                let bounds = Bounds::new(point(origin.x + left, y), size(width, line_height))
                    .intersect(&mask_bounds);
                if bounds.size.width > px(0.) && bounds.size.height > px(0.) {
                    line_bounds.push(bounds);
                }
                y += line_height;
                row_start = row_end;
            }
        }
        line_bounds
    }
}
