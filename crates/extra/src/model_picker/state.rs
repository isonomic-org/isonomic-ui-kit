use super::*;

impl ModelOption {
    /// Create a model.
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            tagline: None,
            icon: None,
            logo: None,
            mark: None,
            ratings: Vec::new(),
            note: None,
            provider: None,
            context: None,
        }
    }

    /// Name who offers the model. Models with a provider are grouped under
    /// it, in the order each provider first appears, and the search finds
    /// them by it.
    pub fn provider(mut self, provider: impl Into<SharedString>) -> Self {
        self.provider = Some(provider.into());
        self
    }

    /// How many tokens the model can hold at once. It shows in the context
    /// column, when the picker has one.
    pub fn context_window(mut self, tokens: u64) -> Self {
        self.context = Some(tokens);
        self
    }

    /// Two or three words on what the model is for.
    pub fn tagline(mut self, tagline: impl Into<SharedString>) -> Self {
        self.tagline = Some(tagline.into());
        self
    }

    /// The maker's logo, as the path of an SVG in the app's assets, such as
    /// `logos/maker.svg`, drawn in one colour in the maker's mark. It wins
    /// over `icon`.
    pub fn logo(mut self, path: impl Into<SharedString>) -> Self {
        self.logo = Some(path.into());
        self
    }

    /// The maker's full mark, such as its logo in its own colours. It wins
    /// over `logo` and `icon`; the picker sets its size.
    pub fn mark(mut self, mark: MakerMark) -> Self {
        self.mark = Some(mark);
        self
    }

    /// Rate the model from 0 to 5 under each heading of the picker, in order.
    /// A model with no ratings, such as one that routes to others, shows
    /// "Not fixed" in place of the meters.
    pub fn ratings(mut self, ratings: impl IntoIterator<Item = u8>) -> Self {
        self.ratings = ratings.into_iter().collect();
        self
    }

    /// A line for the footer while this model is pointed at, such as how soon
    /// it starts and what it costs.
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }
}

impl PickerSetting {
    /// Create a setting that starts switched off.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            on: None,
            default_on: false,
            levels: Vec::new(),
            levels_label: "Level".into(),
            level: None,
            default_level: 0,
            switchable: true,
        }
    }

    /// Draw the setting without a switch: it is always on, and its levels
    /// sit on its own row, as an Effort choice of Low, Medium and High does.
    /// Switchable by default.
    pub fn switchable(mut self, switchable: bool) -> Self {
        self.switchable = switchable;
        self
    }

    /// Control the switch. Pair it with `on_setting_change`.
    pub fn on(mut self, on: bool) -> Self {
        self.on = Some(on);
        self
    }

    /// Set the switch at first, when the picker keeps it itself.
    pub fn default_on(mut self, on: bool) -> Self {
        self.default_on = on;
        self
    }

    /// Offer these levels while the switch is on.
    pub fn levels(mut self, levels: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.levels = levels.into_iter().map(Into::into).collect();
        self
    }

    /// Set the label in front of the levels.
    pub fn levels_label(mut self, label: impl Into<SharedString>) -> Self {
        self.levels_label = label.into();
        self
    }

    /// Control the level, by position. Pair it with `on_setting_change`.
    pub fn level(mut self, level: usize) -> Self {
        self.level = Some(level);
        self
    }

    /// Set the level at first, when the picker keeps it itself.
    pub fn default_level(mut self, level: usize) -> Self {
        self.default_level = level;
        self
    }
}

impl ModelPicker {
    /// Create a picker with no models.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            models: Vec::new(),
            columns: Vec::new(),
            settings: Vec::new(),
            value: None,
            default_value: None,
            above: false,
            align_end: false,
            look: Look::default(),
            search: None,
            on_change: None,
            on_setting_change: None,
            more: None,
        }
    }

    /// End the menu with a row that leads to more models, with this label,
    /// such as "Get more models". It takes the footer's place, so the note
    /// and key hints give way to it, unless [`footer`](Self::footer) was
    /// asked for. The arrows reach it after the last model; picking it, by
    /// pointer or with Enter or Space, closes the menu and runs `handler`.
    pub fn more_models(
        mut self,
        label: impl Into<SharedString>,
        handler: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.more = Some((label.into(), Rc::new(handler)));
        self
    }

    /// Show a header row above the models with this text, such as "Model".
    ///
    /// Without it there is a header only when there are meter columns, and
    /// it reads "Model".
    pub fn header(mut self, header: impl Into<SharedString>) -> Self {
        self.look.header = Some(header.into());
        self
    }

    /// Show or hide the small square in front of a model's name, on the
    /// trigger and on each row. Shown by default.
    pub fn tile(mut self, tile: bool) -> Self {
        self.look.tile = tile;
        self
    }

    /// Show or hide the chevron at the end of the trigger. Shown by default.
    pub fn caret(mut self, caret: bool) -> Self {
        self.look.caret = caret;
        self
    }

    /// Put the chosen model's check at the end of its row, in a slot every
    /// row keeps, instead of beside its name. Off by default.
    pub fn trailing_check(mut self, trailing: bool) -> Self {
        self.look.trailing_check = trailing;
        self
    }

    /// Fill the chosen model's row. Off by default, where only the row
    /// under the pointer or the keyboard is filled.
    pub fn chosen_fill(mut self, fill: bool) -> Self {
        self.look.chosen_fill = fill;
        self
    }

    /// Set the padding inside each model row. The default is 8 px at the sides.
    pub fn row_padding(mut self, padding: Edges<Pixels>) -> Self {
        self.look.row_padding = Some(padding);
        self
    }

    /// Set the space between model rows. The default is none.
    pub fn row_gap(mut self, gap: Pixels) -> Self {
        self.look.row_gap = Some(gap);
        self
    }

    /// Show or hide the footer with the chosen model's note and the key
    /// hints. Shown by default.
    pub fn footer(mut self, footer: bool) -> Self {
        self.look.footer = footer;
        self.look.footer_asked = true;
        self
    }

    /// Put a search field over the models, with this placeholder, such as
    /// "Search models". It takes the keyboard when the menu opens: typing
    /// narrows the list, Up and Down move through what is left and Enter
    /// picks. Off by default.
    pub fn searchable(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.search = Some(placeholder.into());
        self
    }

    /// Draw the ratings as five steps (the default) or as one bar.
    pub fn meter_style(mut self, style: MeterStyle) -> Self {
        self.look.meter_style = style;
        self
    }

    /// Add a column after the meters that draws each model's context window
    /// as a bar, against the largest on offer, with its size in short words,
    /// under this heading, such as "Context".
    pub fn context_column(mut self, heading: impl Into<SharedString>) -> Self {
        self.look.context_column = Some(heading.into());
        self
    }

    /// Add a model after the ones already added.
    pub fn model(mut self, model: ModelOption) -> Self {
        self.models.push(model);
        self
    }

    /// Name what the meters measure, such as speed and price. Each model's
    /// ratings follow this order.
    pub fn columns(mut self, columns: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.columns = columns.into_iter().map(Into::into).collect();
        self
    }

    /// Add a setting under the models.
    pub fn setting(mut self, setting: PickerSetting) -> Self {
        self.settings.push(setting);
        self
    }

    /// Control the chosen model, by id. Pair it with `on_change`.
    pub fn value(mut self, id: impl Into<SharedString>) -> Self {
        self.value = Some(id.into());
        self
    }

    /// Set the chosen model at first, when the picker keeps it itself. The
    /// first model is chosen otherwise.
    pub fn default_value(mut self, id: impl Into<SharedString>) -> Self {
        self.default_value = Some(id.into());
        self
    }

    /// Open the menu above the trigger, for a composer at the bottom.
    pub fn above(mut self, above: bool) -> Self {
        self.above = above;
        self
    }

    /// Line the menu up with the end of the trigger, for a trigger on the far
    /// side of its toolbar.
    pub fn align_end(mut self, align_end: bool) -> Self {
        self.align_end = align_end;
        self
    }
}

impl Menu {
    /// The models the search leaves, by position, in the order drawn.
    pub(super) fn visible(&self, cx: &App) -> Vec<usize> {
        let query = self
            .search
            .as_ref()
            .map(|search| search.read(cx).value().to_string())
            .unwrap_or_default();
        list::visible_models(&self.models, &query)
    }

    /// The more-models row's place in the arrow-key order: just after the
    /// models, as one past the last of them.
    pub(super) fn more_at(&self) -> Option<usize> {
        self.more.as_ref().map(|_| self.models.len())
    }

    /// What the arrows move through: the models the search leaves, then the
    /// more-models row.
    pub(super) fn steps(&self, cx: &App) -> Vec<usize> {
        let mut steps = self.visible(cx);
        steps.extend(self.more_at());
        steps
    }

    /// Close the menu and run the more-models handler.
    pub(super) fn open_more(
        &self,
        popover: &mut PopoverState,
        window: &mut Window,
        cx: &mut Context<PopoverState>,
    ) {
        popover.dismiss(window, cx);
        if let Some((_, handler)) = &self.more {
            handler(window, cx);
        }
    }

    pub(super) fn meter(
        &self,
        id: ElementId,
        column: &str,
        rating: u8,
        is_lit: bool,
        cx: &App,
    ) -> AnyElement {
        let theme = cx.theme();
        let accent = theme.info;
        let quiet = theme.muted_foreground;
        let line = theme.border;
        match self.look.meter_style {
            MeterStyle::Steps => h_flex()
                .flex_none()
                .w(px(COLUMN))
                .justify_center()
                .gap(px(2.))
                .children((0..STEPS).map(|step| {
                    div().w(px(6.)).h(px(3.)).rounded(px(1.)).bg(
                        match (step < lit_steps(rating), is_lit) {
                            (true, true) => accent,
                            (true, false) => quiet.opacity(0.6),
                            (false, _) => line,
                        },
                    )
                }))
                .into_any_element(),
            MeterStyle::Bar => h_flex()
                .flex_none()
                .w(px(COLUMN))
                .justify_center()
                .child(
                    Progress::new(id)
                        .small()
                        .w(px(34.))
                        .value(lit_steps(rating) as f32 * 100. / STEPS as f32)
                        .color(if is_lit { accent } else { quiet.opacity(0.6) })
                        .accessibility_label(format!("{column}, {} of {STEPS}", lit_steps(rating))),
                )
                .into_any_element(),
        }
    }
}
