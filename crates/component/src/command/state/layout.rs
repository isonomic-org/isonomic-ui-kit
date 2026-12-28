use super::*;

impl CommandState {
    /// Measure the rows again on the next frame. Called while the list is
    /// drawn, where a plain notify schedules no new frame.
    pub(super) fn measure_on_next_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.needs_measure = true;
        let entity_id = cx.entity_id();
        window.on_next_frame(move |_, cx| cx.notify(entity_id));
    }

    // MARK: Row sizing

    /// Measure each row before passing the sizes to the virtual list. Custom
    /// item elements can have independent intrinsic heights.
    pub(super) fn measure_rows(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let available = size(
            self.list_measurement_key
                .as_ref()
                .map_or(AvailableSpace::MinContent, |key| {
                    AvailableSpace::Definite(key.content_width)
                }),
            AvailableSpace::MinContent,
        );
        let mut text_style = StyleRefinement::default();
        text_style.text = self.options.style.text.clone();
        let mut bindings = vec![None; self.matched.len()];

        let row_sizes = self
            .rows
            .iter()
            .enumerate()
            .map(|(row_ix, row)| {
                let row = match row {
                    CommandRow::Separator => return size(px(0.), px(SEPARATOR_ROW_HEIGHT)),
                    CommandRow::Heading(_) => self.render_row(row_ix, window, cx),
                    CommandRow::Item(matched_ix) => {
                        let binding = self.item_binding(*matched_ix, window, cx);
                        bindings[*matched_ix] = binding
                            .as_ref()
                            .map(|key_hint| key_hint.keystroke().clone());
                        self.render_item_with_binding(*matched_ix, binding, window, cx)
                    }
                };
                let row_size = div()
                    .refine_style(&text_style)
                    .child(row)
                    .into_any_element()
                    .layout_as_root(available, window, cx);
                size(px(0.), row_size.height)
            })
            .collect::<Vec<_>>();

        self.row_sizes = Rc::new(row_sizes);
        self.measured_bindings = bindings;
    }

    /// The frame every item row shares, so that the measured height matches the
    /// rendered one.
    pub(super) fn item_row(&self, selected: bool, window: &Window, cx: &App) -> gpui::Div {
        div()
            .flex()
            .flex_row()
            .items_center()
            .w_full()
            .gap_2()
            .px_2()
            .py_1p5()
            .text_sm()
            .rounded(self.item_radius(window, cx))
            .when(selected, |this| {
                this.bg(cx.theme().accent)
                    .text_color(cx.theme().accent_foreground)
            })
    }

    pub(super) fn heading_row(&self, heading: SharedString, cx: &App) -> gpui::Div {
        div()
            .w_full()
            .px_2()
            .py_1p5()
            .text_xs()
            .font_medium()
            .text_color(cx.theme().muted_foreground)
            .child(heading)
    }

    /// The titled group a matched item belongs to.
    pub(super) fn row_group(&self, matched: &MatchedItem) -> Option<RowGroup> {
        match self.model.entries.get(matched.entry_ix)? {
            CommandEntry::Group(group) => Some(RowGroup {
                entry_ix: matched.entry_ix,
                heading: group.heading()?.clone(),
            }),
            _ => None,
        }
    }

    /// What a screen reader says after a row's name.
    pub(super) fn row_description(
        &self,
        matched_ix: usize,
        item: &CommandItem,
    ) -> Option<SharedString> {
        // The macOS accessibility layer drops a row's position in its set, so
        // the place is put into words there.
        let place = cfg!(target_os = "macos").then(|| {
            t!(
                "Command.place",
                position = matched_ix + 1,
                total = self.matched.len()
            )
            .to_string()
        });
        match (item.description_text(), place) {
            (Some(description), Some(place)) => Some(format!("{description}, {place}").into()),
            (Some(description), None) => Some(description.clone()),
            (None, place) => place.map(Into::into),
        }
    }
}
