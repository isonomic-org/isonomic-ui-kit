use super::*;

impl From<HighlightStyle> for InlineHighlight {
    fn from(style: HighlightStyle) -> Self {
        Self {
            style,
            font_family: None,
            font_size_scale: None,
            code_style: None,
        }
    }
}

impl PartialEq for InlineState {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
            && self.selection == other.selection
            && self.editor_key == other.editor_key
    }
}

impl PartialEq for RowsKey {
    fn eq(&self, other: &Self) -> bool {
        self.width == other.width
            && self.align == other.align
            && self.lines.len() == other.lines.len()
            && self
                .lines
                .iter()
                .zip(&other.lines)
                .all(|(a, b)| Arc::ptr_eq(a, b))
    }
}

impl Global for RetainedLayoutCleanup {}

impl Drop for RetainedLayoutCleanup {
    fn drop(&mut self) {
        // Release the local task's channel waker on its owning thread before
        // cancelling it. Another app's drops must not wake a retired executor.
        self.sender.close();
    }
}

impl Drop for InlineState {
    fn drop(&mut self) {
        // A state can drop on the parser thread after its last frame. Wake
        // the UI owners even when there will be no further layout hand-over.
        DROPPED_STATES.fetch_add(1, Ordering::Release);
        for sender in &self.cleanup_senders {
            _ = sender.try_send(());
        }
    }
}

impl SelectionGeometry for AlignedLayout {
    fn len(&self) -> usize {
        AlignedLayout::len(self)
    }
    fn line_height(&self) -> Pixels {
        AlignedLayout::line_height(self)
    }
    fn rows_extent(&self) -> (Pixels, Pixels) {
        text_rows_extent(&self.layout, self.line_height())
    }
    fn position_for_index(&self, index: usize) -> Option<Point<Pixels>> {
        AlignedLayout::position_for_index(self, index)
    }
}

impl SelectionGeometry for PaintedSelectionLayout {
    fn len(&self) -> usize {
        self.len
    }
    fn line_height(&self) -> Pixels {
        self.line_height
    }
    fn rows_extent(&self) -> (Pixels, Pixels) {
        self.rows_extent()
    }
    fn position_for_index(&self, index: usize) -> Option<Point<Pixels>> {
        self.position_for_index(index)
    }
}
