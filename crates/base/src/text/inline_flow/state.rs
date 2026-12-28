use super::*;

impl InlineFlowFrameState {
    pub(super) fn fragment_state(&mut self, fragment_ix: usize) -> Arc<Mutex<InlineState>> {
        if self.fragment_states.len() <= fragment_ix {
            self.fragment_states
                .resize_with(fragment_ix + 1, Default::default);
        }
        self.fragment_states[fragment_ix].clone()
    }

    /// The layout at `wrap_width`, if the key was laid out there already.
    pub(super) fn layout_at(&self, wrap_width: Option<Pixels>) -> Option<Rc<InlineFlowLayout>> {
        self.layouts
            .iter()
            .find(|layout| layout.wrap_width == wrap_width)
            .cloned()
    }

    /// Keeps `layout`, in place of the oldest one when the flow has been
    /// measured at more widths than it keeps.
    pub(super) fn push_layout(&mut self, layout: Rc<InlineFlowLayout>) {
        if self.layouts.len() >= LAYOUTS_PER_FLOW {
            self.layouts.remove(0);
        }
        self.layouts.push(layout);
    }
}

impl FlowLayoutKey {
    pub(super) fn matches(&self, other: &Self) -> bool {
        self.items.len() == other.items.len()
            && self
                .items
                .iter()
                .zip(&other.items)
                .all(|(item, other)| item.same_layout_input(other))
            && self.image_sizes == other.image_sizes
            && self.typography == other.typography
    }
}

impl CodeBox {
    pub(super) fn offset(self, by: gpui::Point<Pixels>) -> Self {
        Self {
            bounds: Bounds::new(by + self.bounds.origin, self.bounds.size),
            ..self
        }
    }
}

impl InlineFlow {
    pub(in super::super) fn new(
        id: impl Into<ElementId>,
        items: Vec<InlineFlowItem>,
        link_click_handler: Option<Arc<LinkClickHandlerFn>>,
    ) -> Self {
        Self {
            id: id.into(),
            items,
            link_click_handler,
            editor_key: None,
            align: None,
        }
    }

    /// Align the rows of the flow; `None` follows the inherited text style.
    pub(in super::super) fn align(mut self, align: Option<RowAlign>) -> Self {
        self.align = align;
        self
    }
}

impl MeasureItem {
    pub(super) fn len(&self) -> usize {
        match self {
            MeasureItem::Text { text, .. } => text.len(),
            MeasureItem::Image { .. } | MeasureItem::Object { .. } => IMAGE_LEN,
        }
    }

    /// Whether `other` lays out the same as this item. An object is
    /// rendered anew every frame, so a flow with one is never reused.
    pub(super) fn same_layout_input(&self, other: &Self) -> bool {
        match (self, other) {
            (
                MeasureItem::Text {
                    text,
                    links,
                    highlights,
                },
                MeasureItem::Text {
                    text: other_text,
                    links: other_links,
                    highlights: other_highlights,
                },
            ) => text == other_text && links == other_links && highlights == other_highlights,
            (
                MeasureItem::Image { width, height, .. },
                MeasureItem::Image {
                    width: other_width,
                    height: other_height,
                    ..
                },
            ) => width == other_width && height == other_height,
            _ => false,
        }
    }
}
