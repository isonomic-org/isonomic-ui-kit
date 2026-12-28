use super::*;

impl RenderContext {
    /// Creates a local rendering context without reading application globals.
    /// The host supplies body typography through its container or
    /// `with_body_font_size`.
    pub fn new(style: TextViewStyle) -> Self {
        Self {
            node: NodeContext {
                style: Arc::new(style),
                // An editor draws the person's own document, so its images
                // load as they always have.
                remote_images: true,
                ..Default::default()
            },
        }
    }

    /// Replaces code highlighting for this context only.
    pub fn with_code_block_highlighter<F>(mut self, highlighter: F) -> Self
    where
        F: Fn(&CodeBlock) -> Vec<(Range<usize>, HighlightStyle)> + Send + Sync + 'static,
    {
        self.node.code_block_highlighter = Some(Arc::new(highlighter));
        self
    }

    /// Whether images the document names by address are loaded, over the
    /// network or from disk. On by default here, since an editor draws the
    /// person's own document; turn it off for a document from someone else.
    pub fn with_remote_images(mut self, remote_images: bool) -> Self {
        self.node.remote_images = remote_images;
        self
    }

    /// Resolves document image URIs. The host owns resource access policy.
    pub fn with_image_source<F>(mut self, resolver: F) -> Self
    where
        F: Fn(&SharedUri) -> ImageSource + Send + Sync + 'static,
    {
        self.node.image_source = Some(Arc::new(resolver));
        self
    }

    /// Registers a reference-link definition from the host's document.
    /// Supply definitions for the entire document, including virtualized blocks.
    pub fn with_link_reference(
        mut self,
        identifier: impl Into<SharedString>,
        link: LinkMark,
    ) -> Self {
        self.node.link_refs.insert(identifier.into(), link);
        self
    }

    /// The context TextView would start from: the global [`TextViewDefaults`]
    /// style and code-block highlighter when set, else the theme's style.
    pub fn from_app(cx: &App) -> Self {
        let theme = crate::Theme::global(cx);
        let defaults = cx.try_global::<TextViewDefaults>();
        let style = defaults
            .and_then(|defaults| defaults.style().cloned())
            .unwrap_or_else(|| TextViewStyle::from_theme(&theme));
        Self {
            node: NodeContext {
                style: Arc::new(style),
                code_block_highlighter: defaults.and_then(|d| d.code_block_highlighter()),
                remote_images: true,
                ..Default::default()
            },
        }
    }

    /// Replaces the text style.
    pub fn with_style(mut self, style: TextViewStyle) -> Self {
        self.node.style = Arc::new(style);
        self
    }

    /// Supplies this render's foreground ranges for a keyed paragraph leaf,
    /// including a heading or table cell. Replaces any ranges for the same key.
    ///
    /// Ranges use the leaf's rendered UTF-8 bytes; images and custom inline
    /// objects occupy one U+FFFC (three bytes), as in [`LeafGeometry`]. Text
    /// ranges are clipped to each text fragment; non-character boundaries and
    /// empty or reversed ranges are ignored. An object's foreground changes
    /// only when a range covers its entire placeholder; images are unchanged.
    ///
    /// These colors override mark and link foregrounds; later ranges win
    /// overlaps. Other mark properties and link activation are preserved.
    /// Uncovered text inherits its ordinary foreground. Colors belong to this
    /// rendering context, never the document tree: supply current theme/surface
    /// colors on each render, or omit the ranges to restore inheritance.
    pub fn with_foreground_ranges(mut self, key: u64, ranges: Vec<(Range<usize>, Hsla)>) -> Self {
        let foregrounds = self.node.foregrounds.get_or_insert_with(Default::default);
        Arc::make_mut(foregrounds).insert(key, ranges);
        self
    }

    /// Sets the Markdown extensions that render custom nodes.
    pub fn with_markdown_extensions(mut self, extensions: Arc<MarkdownExtensions>) -> Self {
        self.node.markdown_extensions = extensions;
        self
    }

    /// Sets the font size body text inherits, which the block gaps and
    /// heading sizes are relative to.
    pub fn with_body_font_size(mut self, size: Pixels) -> Self {
        self.node.body_font_size = size;
        self
    }

    /// The text style blocks render with.
    pub fn style(&self) -> &TextViewStyle {
        &self.node.style
    }
}

impl FlowPosition {
    /// The position of `blocks[ix]` among its siblings. Blocks that render
    /// nothing (definitions, breaks) are skipped when looking for the block
    /// before it.
    pub fn at(blocks: &[&BlockNode], ix: usize, is_last: bool) -> Self {
        let (is_first, prev) = flow_position(blocks, ix);
        Self {
            is_first,
            is_last,
            prev,
        }
    }

    /// Overrides whether the block opens its flow, e.g. for a chunk of a
    /// long list rendered as a list of its own.
    pub fn first(mut self, is_first: bool) -> Self {
        self.is_first = is_first;
        self
    }

    /// Overrides whether the block closes its flow.
    pub fn last(mut self, is_last: bool) -> Self {
        self.is_last = is_last;
        self
    }
}

impl TextLine {
    /// A line of `kind` in `color`.
    pub fn new(kind: TextLineKind, color: Hsla) -> Self {
        Self { kind, color }
    }
}

impl LayoutSnapshot {
    pub(super) fn new(aligned: &AlignedLayout) -> Self {
        let layout = &aligned.layout;
        Self {
            bounds: layout.bounds(),
            len: layout.len(),
            line_height: layout.line_height(),
            text: layout.text().into(),
            lines: layout.line_layouts().into_iter().collect(),
            rows: aligned.rows.clone(),
            bidi: Arc::default(),
            base_rtl: aligned.base_rtl,
        }
    }

    /// The drawn characters of hard line `ix`, which starts at byte
    /// `start`, when it holds right-to-left text.
    pub(super) fn bidi_line(&self, ix: usize) -> Option<&BidiRows> {
        self.bidi
            .get_or_init(|| {
                let mut start = 0;
                self.lines
                    .iter()
                    .map(|line| {
                        let rows = self
                            .text
                            .get(start..start + line.len())
                            .and_then(|text| BidiRows::new(line, text, self.base_rtl));
                        start += line.len() + 1;
                        rows
                    })
                    .collect()
            })
            .get(ix)?
            .as_ref()
    }

    pub(super) fn bounds(&self) -> Bounds<Pixels> {
        self.bounds
    }
    pub(super) fn len(&self) -> usize {
        self.len
    }
    pub(super) fn line_height(&self) -> Pixels {
        self.line_height
    }
    pub(super) fn text(&self) -> &str {
        &self.text
    }
    pub(super) fn line_layouts(&self) -> &[Arc<WrappedLineLayout>] {
        &self.lines
    }

    pub(super) fn position_for_index(&self, index: usize) -> Option<Point<Pixels>> {
        let mut origin = self.bounds.origin;
        let mut start = 0;
        let mut row_base = 0;
        for (line_ix, line) in self.lines.iter().enumerate() {
            if index <= start + line.len() {
                let bidi = self.bidi_line(line_ix);
                if let Some((row, x)) =
                    bidi.and_then(|bidi| bidi.position(index - start, CaretAffinity::Downstream))
                {
                    let x = self.rows.x(row_base + row, x);
                    return Some(origin + point(x, self.line_height * row as f32));
                }
                return line
                    .position_for_index(index - start, self.line_height)
                    .map(|p| {
                        self.rows
                            .to_drawn(self.bounds.origin, self.line_height, origin + p)
                    });
            }
            start += line.len() + 1;
            row_base += line.wrap_boundaries.len() + 1;
            origin.y += line.size(self.line_height).height;
        }
        None
    }
}

impl Piece {
    pub(super) fn bounds(&self) -> Bounds<Pixels> {
        match self {
            Piece::Whole(layout) | Piece::Text { layout, .. } => layout.bounds(),
            Piece::Atom { bounds, .. } | Piece::Empty { bounds, .. } => *bounds,
        }
    }

    pub(super) fn range(&self) -> Range<usize> {
        match self {
            Piece::Whole(layout) => 0..layout.len(),
            Piece::Text { start, layout } => *start..start + layout.len(),
            Piece::Atom { range, .. } => range.clone(),
            Piece::Empty { start, .. } => *start..*start,
        }
    }
}

impl Caret {
    /// A caret at `index`, at the start of a line at a soft wrap.
    pub fn new(index: usize) -> Self {
        Self {
            index,
            affinity: CaretAffinity::Downstream,
        }
    }

    /// A caret at `index`, at the end of a line at a soft wrap.
    pub fn upstream(index: usize) -> Self {
        Self {
            index,
            affinity: CaretAffinity::Upstream,
        }
    }
}

impl LeafGeometry {
    pub(super) fn whole(&self) -> Option<&LayoutSnapshot> {
        match self.pieces.as_slice() {
            [Piece::Whole(layout)] => Some(layout),
            _ => None,
        }
    }

    /// The bounds of the leaf: the union of its pieces.
    pub fn bounds(&self) -> Bounds<Pixels> {
        self.pieces
            .iter()
            .map(Piece::bounds)
            .reduce(|a, b| a.union(&b))
            .unwrap_or_default()
    }

    /// The length of the leaf's text in bytes, atoms included.
    pub fn len(&self) -> usize {
        self.pieces
            .iter()
            .map(|piece| piece.range().end)
            .max()
            .unwrap_or(0)
    }

    /// Whether the leaf's text is empty (it still has a line box).
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The height of a line.
    pub fn line_height(&self) -> Pixels {
        self.pieces
            .iter()
            .find_map(|piece| match piece {
                Piece::Whole(layout) | Piece::Text { layout, .. } => Some(layout.line_height()),
                Piece::Empty { bounds, .. } => Some(bounds.size.height),
                Piece::Atom { .. } => None,
            })
            .unwrap_or_else(|| self.bounds().size.height)
    }

    /// The top of a caret placed at byte `index`, in window coordinates.
    pub fn position_for_index(&self, index: usize) -> Point<Pixels> {
        if let Some(layout) = self.whole() {
            return layout
                .position_for_index(index.min(layout.len()))
                .unwrap_or_else(|| self.bounds().origin);
        }
        // The piece the index starts, else the one it ends (a caret at a
        // fragment boundary sits at the start of the next fragment).
        let piece = self
            .pieces
            .iter()
            .find(|p| p.range().contains(&index))
            .or_else(|| self.pieces.iter().rev().find(|p| p.range().end == index))
            .or(self.pieces.last());
        match piece {
            Some(piece) => self.position_in_piece(piece, index),
            None => self.bounds().origin,
        }
    }

    /// The byte index of the caret position closest to `at`: glyph halves
    /// round to the nearer side, unlike `TextLayout::index_for_position`.
    pub fn index_for_position(&self, at: Point<Pixels>) -> usize {
        if let Some(layout) = self.whole() {
            return whole_index_at(layout, at);
        }
        let Some(piece) = self.hit_piece(at) else {
            return 0;
        };
        let index = match piece {
            Piece::Whole(layout) => whole_index_at(layout, at),
            // Fragments are one line: take the caret position nearest to the
            // point (`closest_index_for_position` rounds up at an exact
            // boundary inside scaled code text).
            // Only grapheme boundaries are candidates: an interior byte of a
            // multi-byte character maps to the next glyph's x, so it could
            // tie with (and beat) the real boundary and split the character.
            Piece::Text { start, layout } => {
                let text = layout.text();
                let nearest = text
                    .grapheme_indices(true)
                    .map(|(i, _)| i)
                    .chain(std::iter::once(text.len()))
                    .filter_map(|i| {
                        layout
                            .position_for_index(i)
                            .map(|p| (i, (p.x - at.x).abs()))
                    })
                    .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
                    .map_or(0, |(i, _)| i);
                start + nearest
            }
            Piece::Empty { start, .. } => *start,
            Piece::Atom { range, bounds } => {
                if at.x < bounds.center().x {
                    range.start
                } else {
                    range.end
                }
            }
        };
        index.min(self.len())
    }

    pub(super) fn position_in_piece(&self, piece: &Piece, index: usize) -> Point<Pixels> {
        match piece {
            Piece::Whole(layout) | Piece::Text { layout, .. } => {
                let local = index.saturating_sub(piece.range().start).min(layout.len());
                layout
                    .position_for_index(local)
                    .unwrap_or_else(|| layout.bounds().origin)
            }
            Piece::Empty { bounds, .. } => bounds.origin,
            Piece::Atom { range, bounds } => {
                let x = if index >= range.end {
                    bounds.right()
                } else {
                    bounds.left()
                };
                let y = (bounds.bottom() - self.line_height()).max(bounds.top());
                point(x, y)
            }
        }
    }

    /// The piece under `at`: the visual line under the point (pieces whose
    /// vertical extent holds it, else the nearest), then the horizontally
    /// nearest piece.
    pub(super) fn hit_piece(&self, at: Point<Pixels>) -> Option<&Piece> {
        let dy = |p: &Piece| {
            let b = p.bounds();
            if at.y < b.top() {
                b.top() - at.y
            } else if at.y > b.bottom() {
                at.y - b.bottom()
            } else {
                px(0.)
            }
        };
        let dx = |p: &Piece| {
            let b = p.bounds();
            if at.x < b.left() {
                b.left() - at.x
            } else if at.x > b.right() {
                at.x - b.right()
            } else {
                px(0.)
            }
        };
        self.pieces.iter().min_by(|a, b| {
            (dy(a), dx(a))
                .partial_cmp(&(dy(b), dx(b)))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    }

    /// The byte range of the inline atom drawn under `at`, if any.
    pub fn atom_at(&self, at: Point<Pixels>) -> Option<Range<usize>> {
        self.pieces.iter().find_map(|piece| match piece {
            Piece::Atom { range, bounds } if bounds.contains(&at) => Some(range.clone()),
            _ => None,
        })
    }
}
