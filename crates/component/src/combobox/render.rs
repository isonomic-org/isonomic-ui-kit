use super::*;

impl<D> Render for ComboboxState<D>
where
    D: SearchableListDelegate + 'static,
    <D::Item as SearchableListItem>::Value: PartialEq + Clone,
{
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let searchable = self.searchable;
        let is_focused = self.state.focus_handle.is_focused(window);
        let show_clean = self.state.cleanable && !self.state.selection.is_empty();
        let bounds = self.state.bounds;
        let allow_open = !self.state.disabled;
        let outline_visible = self.state.open || (is_focused && !self.state.disabled);
        let disabled = self.state.disabled;

        let (bg, fg) = input_style(disabled, cx);

        // The trigger is a field, like the select's: a hairline ring that
        // firms under the pointer and steps to a full pixel while open.
        let (fade, on_hover) = crate::look::tracked_hover(
            ("combobox-trigger", cx.entity_id()),
            self.state.appearance && allow_open && !self.state.open,
            window,
            cx,
        );
        let trigger_shadow =
            crate::look::surface::field_for(fade, self.state.open, false, disabled, cx);
        // The caret turns over as the list opens.
        let turn = isonomic_ui_base::motion::transition(
            ElementId::from(("combobox-caret", cx.entity_id())),
            if self.state.open { 1. } else { 0. },
            isonomic_ui_base::motion::Transition::new(std::time::Duration::from_millis(240))
                .easing(cx.theme().motion.easing_enter.clone()),
            window,
            cx,
        );

        self.state.list.update(cx, |list, cx| {
            list.set_searchable(searchable, cx);
            list.delegate_mut().size = self.state.size;
            list.delegate_mut().highlight_matches = self.state.highlight_matches;
            list.delegate_mut().check_icon = self.check_icon.clone();
        });

        let selection = &self.state.selection;
        let placeholder = self.state.placeholder.as_ref();
        let open = self.state.open;
        let size = self.state.size;
        let has_custom_trigger = self.render_trigger.is_some();

        let trigger_body = if let Some(render_trigger) = &self.render_trigger {
            let trigger = ComboboxTriggerContext {
                selection,
                placeholder,
                open,
                disabled,
                size,
            };

            render_trigger(&trigger, window, cx)
        } else {
            self.default_trigger_body(window, cx)
        };

        let trailing: AnyElement = if has_custom_trigger {
            div().into_any_element()
        } else if show_clean {
            clear_button(cx)
                .map(|this| {
                    if disabled {
                        this.disabled(true)
                    } else {
                        this.on_click(cx.listener(Self::clean))
                    }
                })
                .into_any_element()
        } else if let Some(icon) = self.trigger_icon.clone() {
            icon.xsmall()
                .text_color(crate::look::ink::icon(cx))
                .into_any_element()
        } else {
            Caret::new(size)
                .text_color(crate::look::ink::icon(cx))
                .turn(turn)
                .into_any_element()
        };

        let toggle_handler: Option<Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>> =
            if allow_open {
                Some(Box::new(cx.listener(Self::toggle_menu)))
            } else {
                None
            };

        let footer_el = self.footer.as_ref().map(|f| f(window, cx));

        let dismiss_handler: Box<dyn Fn(&MouseDownEvent, &mut Window, &mut App) + 'static> =
            Box::new(cx.listener(Self::dismiss));

        div().size_full().relative().child(
            div()
                .relative()
                .on_prepaint({
                    let state = cx.entity();
                    move |bounds, _, cx| state.update(cx, |r, _| r.state.bounds = bounds)
                })
                .child(render_trigger_container(
                    self.state.appearance,
                    self.focus_ring_enabled,
                    self.state.size,
                    &self.state.style,
                    bg,
                    fg,
                    outline_visible && !self.state.open,
                    allow_open,
                    trigger_shadow,
                    on_hover,
                    trigger_body,
                    trailing,
                    toggle_handler,
                    window,
                    cx,
                ))
                .when(self.state.open, |this| {
                    this.child(
                        deferred(render_popup_shell(
                            ("combobox-popup", cx.entity_id()),
                            &self.state.list,
                            self.state.menu_width,
                            self.state.search_placeholder.clone(),
                            self.state.size,
                            self.state.menu_max_h,
                            &self.state.menu_side,
                            bounds,
                            footer_el,
                            dismiss_handler,
                            window.last_input_was_keyboard(),
                            cx,
                        ))
                        .with_priority(isonomic_ui_base::POPUP_PRIORITY),
                    )
                }),
        )
    }
}

impl<D> Combobox<D>
where
    D: SearchableListDelegate + 'static,
    <D::Item as SearchableListItem>::Value: PartialEq + Clone,
{
    /// Override the trigger chevron icon.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.options.trigger_icon = Some(icon.into());
        self
    }

    /// Override the trailing check icon shown next to selected items.
    pub fn check_icon(mut self, icon: impl Into<Icon>) -> Self {
        self.options.check_icon = Some(icon.into());
        self
    }

    /// Override the entire trigger element.
    pub fn render_trigger<E: IntoElement + 'static>(
        mut self,
        f: impl Fn(&ComboboxTriggerContext<D>, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.render_trigger = Some(Box::new(move |trigger, window, cx| {
            f(trigger, window, cx).into_any_element()
        }));
        self
    }
}

impl<D> Sizable for Combobox<D>
where
    D: SearchableListDelegate + 'static,
    <D::Item as SearchableListItem>::Value: PartialEq + Clone,
{
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.options.size = size.into();
        self
    }
}

impl<D> Styled for Combobox<D>
where
    D: SearchableListDelegate + 'static,
    <D::Item as SearchableListItem>::Value: PartialEq + Clone,
{
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.options.style
    }
}

impl<D> RenderOnce for Combobox<D>
where
    D: SearchableListDelegate + 'static,
    <D::Item as SearchableListItem>::Value: PartialEq + Clone,
{
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let disabled = self.options.disabled;
        let focus_handle = self.state.read(cx).state.focus_handle.clone();
        let render_trigger = self.render_trigger;
        let footer = self.footer;
        let empty = self.empty;
        let opts = self.options;
        // A field with no name of its own is named by the placeholder it shows.
        let accessibility_label: SharedString =
            crate::form::resolve_accessible_name(opts.accessibility_label, None, cx)
                .or_else(|| opts.placeholder.clone())
                .unwrap_or_else(|| t!("Combobox.placeholder").into());

        self.state.update(cx, |this, _| {
            this.state.style = opts.style;
            this.state.size = opts.size;
            this.state.cleanable = opts.cleanable;
            this.state.placeholder = opts.placeholder;
            this.state.search_placeholder = opts.search_placeholder;
            this.state.highlight_matches = opts.highlight_matches;
            this.state.menu_width = opts.menu_width;
            this.state.menu_max_h = opts.menu_max_h;
            this.state.disabled = opts.disabled;
            this.state.appearance = opts.appearance;
            this.focus_ring_enabled = opts.focus_ring_enabled;
            this.trigger_icon = opts.trigger_icon;
            this.check_icon = opts.check_icon;
            this.render_trigger = render_trigger;
            this.footer = footer;

            if let Some(empty) = empty {
                this.state.empty = Some(empty);
            }
        });

        let is_open = self.state.read(cx).state.open;
        let content_focus_handle = self.state.read(cx).state.list.focus_handle(cx);
        let open_state = self.state.clone();
        let confirm_state = self.state.clone();

        BaseCombobox::new(self.id)
            .open(is_open)
            .disabled(disabled)
            .accessibility_label(accessibility_label)
            .focus_handle(&focus_handle)
            .content_focus_handle(&content_focus_handle)
            .on_open_change(move |open, _, cx| {
                open_state.update(cx, |state, cx| state.set_open(open, cx));
            })
            // This combobox commits its pending selection when the popup
            // closes, so it listens for dismissal rather than Confirm.
            .on_dismiss(move |_, cx| {
                confirm_state.update(cx, |state, cx| {
                    cx.emit(ComboboxEvent::Confirm(state.selected_values()));
                });
            })
            .size_full()
            .child(self.state)
    }
}
