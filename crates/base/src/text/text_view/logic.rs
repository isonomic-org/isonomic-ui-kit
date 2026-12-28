use super::*;

impl TextViewDefaults {
    /// Creates defaults that leave every text view as Base renders it.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the style every text view starts from.
    pub fn with_style(mut self, style: TextViewStyle) -> Self {
        self.style = Some(style);
        self
    }

    /// The style every text view starts from, when set.
    pub(crate) fn style(&self) -> Option<&TextViewStyle> {
        self.style.as_ref()
    }

    /// The syntax highlighter for fenced code blocks, when set.
    pub(crate) fn code_block_highlighter(&self) -> Option<Arc<CodeBlockHighlighterFn>> {
        self.code_block_highlighter.clone()
    }

    /// Sets the syntax highlighter used for fenced code blocks.
    pub fn with_code_block_highlighter<F>(mut self, highlighter: F) -> Self
    where
        F: Fn(&CodeBlock) -> Vec<(Range<usize>, gpui::HighlightStyle)> + Send + Sync + 'static,
    {
        self.code_block_highlighter = Some(Arc::new(highlighter));
        self
    }

    /// Sets whether text views without an explicit [`TextView::style`] follow
    /// the text color their container sets, default false.
    ///
    /// The body text takes that color. On a surface inverted from the page,
    /// such as a `primary` fill, links, muted text, code, borders and
    /// selection are derived from it too, and the installed syntax highlighter
    /// is left out because its colors are made for the page. Enable this only
    /// when every window sets a text color at its root, as Component's does.
    pub fn with_inherit_text_color(mut self, inherit: bool) -> Self {
        self.inherit_text_color = inherit;
        self
    }

    /// Installs these defaults for the whole application.
    pub fn install(self, cx: &mut App) {
        cx.set_global(self);
    }

    /// Returns the installed defaults, or the Base ones when none were.
    pub fn global(cx: &App) -> Self {
        cx.try_global::<Self>().cloned().unwrap_or_default()
    }

    /// Whether a syntax highlighter was installed.
    pub fn has_code_block_highlighter(&self) -> bool {
        self.code_block_highlighter.is_some()
    }

    /// Whether text views follow the text color their container sets.
    pub fn inherit_text_color(&self) -> bool {
        self.inherit_text_color
    }
}

impl Link {
    /// A link to `url` with no title.
    pub fn new(url: impl Into<SharedString>) -> Self {
        Self {
            url: url.into(),
            title: None,
        }
    }

    /// Point the link at `url`.
    pub fn url(mut self, url: impl Into<SharedString>) -> Self {
        self.url = url.into();
        self
    }

    /// Set the link title.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }
}

impl TaskToggleEvent {
    pub(crate) fn new(checked: bool, item_range: Range<usize>, marker_range: Range<usize>) -> Self {
        Self {
            checked,
            item_range,
            marker_range,
        }
    }

    /// The checked state the item should now have: the opposite of the
    /// state its checkbox shows.
    pub fn checked(&self) -> bool {
        self.checked
    }

    /// The list item's source span, starting at its list marker (`-`, `*`,
    /// `1.`) and covering its content, nested lists included.
    pub fn item_range(&self) -> Range<usize> {
        self.item_range.clone()
    }

    /// The item's task marker: the `[ ]` or `[x]` itself, brackets included.
    pub fn marker_range(&self) -> Range<usize> {
        self.marker_range.clone()
    }
}

impl TextView {
    /// Create new TextView with managed state.
    pub fn new(state: &Entity<TextViewState>) -> Self {
        Self {
            id: ElementId::Name(state.entity_id().to_string().into()),
            state: Some(state.clone()),
            format: None,
            text: None,
            text_view_style: None,
            inline_code_style: None,
            paragraph_align: None,
            list_style: None,
            bullet_list_style: None,
            ordered_list_style: None,
            blockquote_style: None,
            heading_style: None,
            code_block_style: None,
            style: StyleRefinement::default(),
            selectable: true,
            selection_format: SelectionFormat::default(),
            scrollable: false,
            max_lines: None,
            code_block_actions: None,
            code_block_highlighter: None,
            table_actions: None,
            link_click_handler: None,
            link_hook: None,
            remote_images: false,
            link_tooltip: None,
            task_toggle_handler: None,
            image_source: None,
            reveal_handler: None,
            markdown_extensions: Arc::default(),
            motion: None,
        }
    }

    /// Create a new markdown text view.
    pub fn markdown(id: impl Into<ElementId>, markdown: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            format: Some(TextViewFormat::Markdown),
            text: Some(markdown.into()),
            text_view_style: None,
            inline_code_style: None,
            paragraph_align: None,
            list_style: None,
            bullet_list_style: None,
            ordered_list_style: None,
            blockquote_style: None,
            heading_style: None,
            code_block_style: None,
            style: StyleRefinement::default(),
            state: None,
            selectable: true,
            selection_format: SelectionFormat::default(),
            scrollable: false,
            max_lines: None,
            code_block_actions: None,
            code_block_highlighter: None,
            table_actions: None,
            link_click_handler: None,
            link_hook: None,
            remote_images: false,
            link_tooltip: None,
            task_toggle_handler: None,
            image_source: None,
            reveal_handler: None,
            markdown_extensions: Arc::default(),
            motion: None,
        }
    }

    /// Create a new html text view.
    pub fn html(id: impl Into<ElementId>, html: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            format: Some(TextViewFormat::Html),
            text: Some(html.into()),
            text_view_style: None,
            inline_code_style: None,
            paragraph_align: None,
            list_style: None,
            bullet_list_style: None,
            ordered_list_style: None,
            blockquote_style: None,
            heading_style: None,
            code_block_style: None,
            style: StyleRefinement::default(),
            state: None,
            selectable: true,
            selection_format: SelectionFormat::default(),
            scrollable: false,
            max_lines: None,
            code_block_actions: None,
            code_block_highlighter: None,
            table_actions: None,
            link_click_handler: None,
            link_hook: None,
            remote_images: false,
            link_tooltip: None,
            task_toggle_handler: None,
            image_source: None,
            reveal_handler: None,
            markdown_extensions: Arc::default(),
            motion: None,
        }
    }

    /// Load images the text names by address, over the network or from
    /// disk, as well as those it carries as `data:` URLs.
    ///
    /// Off by default, since fetching an image tells whoever holds its
    /// address that the text was read. Turn it on only for text the app
    /// trusts. [`TextView::image_source`], when set, decides instead.
    pub fn remote_images(mut self, remote_images: bool) -> Self {
        self.remote_images = remote_images;
        self
    }

    /// Open every link on a click, whatever its scheme, `file:` and other
    /// apps' own schemes included.
    ///
    /// Without it a click opens only `https:`, `http:` and `mailto:` links.
    /// Use it only for text the app trusts. This sets the click handler, so
    /// a later [`TextView::on_link_click`] replaces it.
    pub fn open_any_link(self) -> Self {
        self.on_link_click(|url, event, _, cx| {
            if opens_link(event) {
                cx.open_url(url);
            }
        })
    }

    /// Overrides the source of every document image, including embedded data URLs.
    ///
    /// Used for both rendering and intrinsic-size measurement. The returned source
    /// is authoritative: pending or failed loads never fall back to the document URL.
    /// Without this override, images use Base's default URI and data URL handling.
    pub fn image_source<F>(mut self, resolver: F) -> Self
    where
        F: Fn(&gpui::SharedUri) -> gpui::ImageSource + Send + Sync + 'static,
    {
        self.image_source = Some(Arc::new(resolver));
        self
    }

    /// Refines inline code typography, background, border, radius, and padding
    /// over the resolved style. See [`TextViewStyle::with_inline_code_style`]
    /// for the supported properties. Unspecified properties are inherited.
    pub fn inline_code_style(mut self, style: StyleRefinement) -> Self {
        self.inline_code_style = Some(super::super::style::normalize_inline_code_style(style));
        self
    }

    /// Aligns the view's paragraphs over the resolved style. See
    /// [`TextViewStyle::with_paragraph_align`].
    pub fn paragraph_align(mut self, align: super::super::ParagraphAlign) -> Self {
        self.paragraph_align = Some(align);
        self
    }

    /// Refines list markers over the resolved style. See
    /// [`TextViewStyle::with_list_style`] for where it applies.
    /// Unspecified properties are inherited.
    pub fn list_style(mut self, style: StyleRefinement) -> Self {
        self.list_style = Some(style);
        self
    }

    /// Refines a bulleted list's markers alone, over [`Self::list_style`].
    pub fn bullet_list_style(mut self, style: StyleRefinement) -> Self {
        self.bullet_list_style = Some(style);
        self
    }

    /// Refines a numbered list's markers alone, over [`Self::list_style`].
    pub fn ordered_list_style(mut self, style: StyleRefinement) -> Self {
        self.ordered_list_style = Some(style);
        self
    }

    /// Refines blockquotes over the resolved style. See
    /// [`TextViewStyle::with_blockquote_style`] for where it applies.
    /// Unspecified properties are inherited.
    pub fn blockquote_style(mut self, style: StyleRefinement) -> Self {
        self.blockquote_style = Some(style);
        self
    }

    /// Refines the headings of every level over the resolved style, for
    /// example to draw them in another font family than the body text.
    /// Unspecified properties are inherited.
    pub fn heading_style(mut self, style: StyleRefinement) -> Self {
        self.heading_style = Some(style);
        self
    }

    /// Refines fenced code blocks over the resolved style, for example to
    /// draw their code in another font family. See
    /// [`TextViewStyle::with_code_block`] for what applies. Unspecified
    /// properties are inherited.
    pub fn code_block_style(mut self, style: StyleRefinement) -> Self {
        self.code_block_style = Some(style);
        self
    }

    /// Set [`TextViewStyle`].
    pub fn style(mut self, style: TextViewStyle) -> Self {
        self.text_view_style = Some(style);
        self
    }

    /// Clamp the rendered content to at most `n` lines of body text.
    ///
    /// The view's height is capped at `n` × the base line height, and a line
    /// of glyphs is never cut in half: a line that would straddle the bottom
    /// of the box is left out whole, across paragraphs, lists, headings, code
    /// blocks and tables. Nothing is shown with less than a line of itself to
    /// show, so the border and padding a table row leads with never strands at
    /// the bottom; whatever has more than that is cut on the box edge and keeps
    /// the part that fits, rather than disappearing and leaving blank space
    /// behind.
    ///
    /// Check [`TextViewState::is_clamped`] (which answers for the frame that
    /// was last painted) to decide whether to show an "expand" affordance.
    ///
    /// `n` counts lines of body text, so paragraph spacing and taller lines
    /// mean fewer of them fit inside the capped height. A line taller than the
    /// whole budget keeps the part that fits rather than emptying the box.
    /// Ignored when [`Self::scrollable`] is set.
    pub fn max_lines(mut self, max_lines: usize) -> Self {
        self.max_lines = Some(max_lines);
        self
    }

    /// Adds opt-in syntax highlighting for fenced code blocks.
    ///
    /// Returned byte ranges are relative to [`CodeBlock::code`]. Invalid
    /// ranges are discarded. Without this callback, code is unhighlighted.
    pub fn code_block_highlighter<F>(mut self, highlighter: F) -> Self
    where
        F: Fn(&CodeBlock) -> Vec<(Range<usize>, gpui::HighlightStyle)> + Send + Sync + 'static,
    {
        self.code_block_highlighter = Some(Arc::new(highlighter));
        self
    }

    /// Like [`Self::code_block_highlighter`], with a highlighter that can be
    /// handed to every frame.
    ///
    /// A code block reuses its highlights only while the highlighter is the
    /// same `Arc`, so a view built every frame with a fresh closure
    /// re-highlights every code block on every frame.
    #[doc(hidden)]
    pub fn shared_code_block_highlighter(
        mut self,
        highlighter: Arc<
            dyn Fn(&CodeBlock) -> Vec<(Range<usize>, gpui::HighlightStyle)> + Send + Sync,
        >,
    ) -> Self {
        self.code_block_highlighter = Some(highlighter);
        self
    }

    /// Replace each link before it is drawn.
    ///
    /// `f` receives every link, inline links, reference links (resolved to
    /// their definition) and linked images alike, and returns the link to
    /// draw in its place: the same link, one with a different URL or title,
    /// or `None` to draw the text like the text around it, with no link
    /// color or underline, and not clickable.
    ///
    /// `f` runs each time the text is drawn, so what it returns may follow
    /// application state (a record that was deleted, a URL resolved later);
    /// keep it cheap, with no I/O or locks held across frames.
    ///
    /// ```ignore
    /// TextView::markdown(id, text).link(|link, cx| {
    ///     let record = parse_record_url(&link.url)?;
    ///     records(cx).contains(record).then(|| link.clone().url(record.web_url()))
    /// })
    /// ```
    pub fn link<F>(mut self, f: F) -> Self
    where
        F: Fn(&Link, &App) -> Option<Link> + Send + Sync + 'static,
    {
        self.link_hook = Some(Arc::new(f));
        self
    }

    /// Show a tooltip that follows the pointer while it is over a link.
    ///
    /// The builder receives the link's URL. The view caches the tooltip
    /// until a different destination is shown.
    pub fn link_tooltip<F>(mut self, builder: F) -> Self
    where
        F: Fn(&SharedString, &mut Window, &mut App) -> AnyView + Send + Sync + 'static,
    {
        self.link_tooltip = Some(Arc::new(builder));
        self
    }

    /// Replace the Markdown extension registry.
    pub fn markdown_extensions(mut self, extensions: MarkdownExtensions) -> Self {
        self.markdown_extensions = Arc::new(extensions);
        self
    }

    /// Enable MDX JSX/expression parsing.
    ///
    /// This disables raw HTML parsing because `markdown-rs` gives HTML
    /// priority over MDX when both are enabled.
    pub fn markdown_mdx(mut self) -> Self {
        let extensions = Arc::make_mut(&mut self.markdown_extensions);
        *extensions = extensions.clone().mdx();
        self
    }

    /// Register a custom block-level Markdown parser.
    ///
    /// The parser runs during Markdown AST conversion and must be independent
    /// of [`Window`] / [`App`]. Store any parsed data in [`MarkdownNode`] and
    /// render it later with [`Self::markdown_block_renderer`].
    pub fn markdown_block_parser<F>(mut self, parser: F) -> Self
    where
        F: for<'a> Fn(
                &markdown::mdast::Node,
                &crate::text::MarkdownParseContext<'a>,
            ) -> Option<MarkdownNode>
            + Send
            + Sync
            + 'static,
    {
        Arc::make_mut(&mut self.markdown_extensions).push_block_parser(parser);
        self
    }

    /// Apply a reusable text view plugin.
    pub fn plugin<P>(self, plugin: P) -> Self
    where
        P: TextViewPlugin,
    {
        plugin.setup(self)
    }
}
