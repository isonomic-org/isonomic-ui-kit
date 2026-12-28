use super::*;

impl std::fmt::Debug for RenderedText {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RenderedText")
            .field("owner", &self.owner)
            .field("revision", &self.revision)
            .finish_non_exhaustive()
    }
}

impl RenderedText {
    /// The range of this text rendered from `source`, a UTF-8 byte range of
    /// [`Self::source`].
    ///
    /// This converts a range of the Markdown source, such as one
    /// [`selected_source_range`] returned or one an application stored with
    /// its own data, into the range a [`RangeHighlight`] takes. A character is
    /// rendered from `source` when any of the source it was rendered from lies
    /// in it: all of `&amp;` for `&`, the `\` and the `*` of `\*`, the whole
    /// source of an inline object for its text. Source that renders nothing,
    /// such as emphasis delimiters, heading and list markers, code fences,
    /// table pipes and link destinations, adds nothing, so `**bold**` and
    /// `bold` give the same range.
    ///
    /// The result is the smallest range holding every character rendered from
    /// `source`. When `source` spans blocks, it also holds the separators
    /// between them, which a highlight leaves unpainted. Text the parser
    /// recorded no source position for, such as the text of inline HTML, is
    /// only included when it lies between characters that are.
    ///
    /// Converting the source range a selection of this text reports gives the
    /// selected range back, widened only to whole characters where several
    /// share their source, like the text of an inline object. The separators
    /// between blocks are rendered from no source, so one at either end of the
    /// selection is left out: Select All gives back everything but the line
    /// break after the last block.
    ///
    /// Returns `None` when `source` is empty, reversed, out of bounds, or not on
    /// a character boundary, or when nothing is rendered from it. HTML views
    /// record no source positions, so they always return `None`.
    ///
    /// [`selected_source_range`]: super::TextViewState::selected_source_range
    pub fn range_for_source(&self, source: Range<usize>) -> Option<Range<usize>> {
        let text = self.source();
        if source.start >= source.end
            || source.end > text.len()
            || !text.is_char_boundary(source.start)
            || !text.is_char_boundary(source.end)
        {
            return None;
        }
        self.index().range_for_source(&source)
    }

    pub(in super::super) fn index(&self) -> &RenderedIndex {
        self.index
            .get_or_init(|| RenderedIndex::new(&self.document))
    }
}

impl PartialEq for RenderedText {
    fn eq(&self, other: &Self) -> bool {
        self.owner == other.owner && self.revision == other.revision
    }
}

impl Eq for RenderedText {}

impl RangeHighlight {
    pub fn range(&self) -> Range<usize> {
        self.range.clone()
    }
}

impl std::fmt::Display for RangeHighlightError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unsupported => f.write_str("HTML views do not support ranges of their text"),
            Self::InvalidRange(ix) => write!(f, "range {ix} is not a range of the text"),
        }
    }
}

impl std::error::Error for RangeHighlightError {}

impl LeafSpan {
    /// `offset` in the leaf's text, moved out of an inline object onto the
    /// text after it, or before it at the end of the leaf. `None` when the
    /// leaf has no text outside its objects.
    pub(super) fn text_offset_near(&self, offset: usize) -> Option<usize> {
        let object_at = |offset: usize| self.objects.iter().find(|object| object.contains(&offset));
        let mut after = offset;
        while let Some(object) = object_at(after) {
            after = object.end;
        }
        if after < self.range.len() {
            return Some(after);
        }
        let mut before = offset;
        while let Some(object) = object_at(before) {
            before = object.start.checked_sub(1)?;
        }
        Some(before)
    }
}

impl RenderedIndex {
    /// The smallest range of the text holding every character whose source
    /// overlaps `source`, a valid, non-empty range of the source.
    pub(super) fn range_for_source(&self, source: &Range<usize>) -> Option<Range<usize>> {
        self.source_map
            .iter()
            .filter(|segment| {
                segment.source.start < source.end && segment.source.end > source.start
            })
            .map(|segment| {
                if !segment.linear {
                    return segment.rendered.clone();
                }
                let start = segment.source.start.max(source.start) - segment.source.start;
                let end = segment.source.end.min(source.end) - segment.source.start;
                self.text
                    .floor_char_boundary(segment.rendered.start + start)
                    ..self.text.ceil_char_boundary(segment.rendered.start + end)
            })
            .reduce(|found, range| found.start.min(range.start)..found.end.max(range.end))
    }
}

impl<'a> LeafRemap<'a> {
    pub(super) fn row_source_end(&self, key: TextLeafKey) -> Option<usize> {
        let ix = self.table_rows.partition_point(|(last, _)| *last < key);
        let (last, end) = self.table_rows.get(ix)?;
        if last.block_start() != key.block_start() {
            return None;
        }
        *end
    }

    pub(super) fn find<'b>(
        leaves: &'b [(TextLeafKey, TextLeaf<'a>)],
        key: TextLeafKey,
    ) -> Option<&'b TextLeaf<'a>> {
        let ix = leaves.binary_search_by_key(&key, |(leaf, _)| *leaf).ok()?;
        Some(&leaves[ix].1)
    }
}

impl RevealAt {
    pub(crate) fn offset(&self) -> usize {
        self.offset
    }
}
