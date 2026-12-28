use super::*;

impl Table {
    /// [`Self::table_data`], built on the first render and reused by later
    /// ones: serializing every cell and the whole table back to Markdown on
    /// every scroll or stream frame is wasted work, and a parsed table does
    /// not change after parsing (a reparse builds a new one).
    pub(super) fn cached_table_data(&self) -> Arc<TableData> {
        if let Ok(cache) = self.table_data_cache.0.lock()
            && let Some(cached) = cache.as_ref()
        {
            return cached.clone();
        }

        let data = Arc::new(self.table_data());
        if let Ok(mut cache) = self.table_data_cache.0.lock() {
            *cache = Some(data.clone());
        }
        data
    }
}

impl Paragraph {
    pub(crate) fn take(&mut self) -> Paragraph {
        std::mem::replace(
            self,
            Paragraph {
                span: None,
                children: vec![],
                link_refs: Default::default(),
                align: None,
                direction: None,
                state: Arc::new(Mutex::new(InlineState::default())),
                render_cache: ParagraphRenderCache::default(),
            },
        )
    }

    pub(crate) fn push_str(&mut self, text: &str) {
        self.children.push(
            InlineNode::new(text.to_string()).marks(vec![(0..text.len(), TextMark::default())]),
        );
        self.invalidate_render_cache();
    }

    /// Appends an inline run.
    pub fn push(&mut self, text: InlineNode) {
        self.children.push(text);
        self.invalidate_render_cache();
    }

    /// The inline runs.
    pub fn children(&self) -> &[InlineNode] {
        &self.children
    }

    /// The alignment set with [`Self::with_align`].
    pub fn align(&self) -> Option<ParagraphAlign> {
        self.align
    }

    /// The direction set with [`Self::with_direction`].
    pub fn direction(&self) -> Option<crate::LayoutDirection> {
        self.direction
    }

    pub(crate) fn push_image(&mut self, image: ImageNode) {
        self.children.push(InlineNode::image(image));
        self.invalidate_render_cache();
    }

    /// Return length of children text.
    pub(crate) fn text_len(&self) -> usize {
        self.children
            .iter()
            .map(|node| node.text.len())
            .sum::<usize>()
    }

    pub(crate) fn merge(&mut self, other: Self) {
        self.children.extend(other.children);
        self.invalidate_render_cache();
    }
}

impl CodeBlock {
    /// Get the language of the code block.
    pub fn lang(&self) -> Option<SharedString> {
        self.lang.clone()
    }

    /// The rest of the fence's info string after the language, when any.
    pub fn meta(&self) -> Option<SharedString> {
        self.meta.clone()
    }

    /// Get the code content of the code block.
    pub fn code(&self) -> SharedString {
        self.state
            .lock()
            .map(|state| state.text.clone())
            .unwrap_or_default()
    }

    pub(crate) fn source_segments(mut self, source_segments: Vec<SourceSegment>) -> Self {
        self.source_segments = source_segments;
        self
    }

    pub(in super::super) fn text(&self) -> String {
        self.state
            .lock()
            .map(|state| state.text.to_string())
            .unwrap_or_default()
    }
}

impl NodeContext {
    /// The link drawn for `link` as written: the definition a reference link
    /// names (or `link` itself), as the view's link hook replaces it. `None`
    /// draws the link as plain text.
    pub(crate) fn link(&self, link: &LinkMark, cx: &App) -> Option<LinkMark> {
        let resolved = link
            .identifier
            .as_ref()
            .and_then(|identifier| self.link_refs.get(identifier))
            .unwrap_or(link);
        let Some(hook) = &self.link_hook else {
            return Some(resolved.clone());
        };
        let replaced = hook(
            &Link {
                url: resolved.url.clone(),
                title: resolved.title.clone(),
            },
            cx,
        )?;
        Some(LinkMark {
            url: replaced.url,
            identifier: None,
            title: replaced.title,
        })
    }

    pub(super) fn foregrounds(&self, key: Option<u64>) -> &[(Range<usize>, Hsla)] {
        key.and_then(|key| self.foregrounds.as_ref()?.get(&key))
            .map_or(&[], Vec::as_slice)
    }

    pub(super) fn image_source(&self, image: &ImageNode) -> ImageSource {
        match &self.image_source {
            Some(resolve) => resolve(&image.url),
            None => match image.source() {
                source @ ImageSource::Image(_) => source,
                source if self.remote_images => source,
                _ => blocked_image(),
            },
        }
    }

    pub(in super::super) fn add_ref(&mut self, identifier: SharedString, link: LinkMark) {
        self.link_refs.insert(identifier, link);
    }

    /// The fade ranges of the text leaf `key`, in its rendered byte space.
    pub(super) fn stream_fades(&self, key: Option<TextLeafKey>) -> &[(Range<usize>, f32)] {
        match (&self.stream_fade, key) {
            (Some(frame), Some(key)) => frame.fades(key).unwrap_or_default(),
            _ => &[],
        }
    }

    /// The pending reveal, when it starts in the text leaf `key` between
    /// `start` and `end`, rebased to `start`.
    pub(super) fn reveal_at(
        &self,
        key: Option<TextLeafKey>,
        start: usize,
        end: usize,
    ) -> Option<RevealAt> {
        self.reveal.as_ref()?.at(key, start, end)
    }
}
