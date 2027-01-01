use super::*;

impl TabBar {
    /// Select each tab the arrow, Home or End keys move focus to, as a
    /// segmented control does, instead of waiting for Enter or Space. The
    /// switch counts as a keyboard one, so the indicator jumps rather than
    /// slides. Off by default.
    pub fn activate_on_focus(mut self, activate: bool) -> Self {
        self.base = self.base.activate_on_focus(activate);
        self
    }

    /// Set the on_click callback of the TabBar, the first parameter is the index of the clicked tab.
    ///
    /// When this is set, the children's on_click will be ignored.
    pub fn on_click<F>(mut self, on_click: F) -> Self
    where
        F: Fn(&usize, &mut Window, &mut App) + 'static,
    {
        self.on_click = Some(Rc::new(on_click));
        self
    }

    /// Give every enabled tab a close button, as window tabs have. It shows on
    /// the selected tab and on the tab under the pointer; elsewhere it keeps
    /// its room, so a tab never changes width on hover. The first parameter is
    /// the index of the tab to close.
    ///
    /// Window tabs are [`TabBar::window`] tabs with a close button.
    pub fn on_close<F>(mut self, on_close: F) -> Self
    where
        F: Fn(&usize, &mut Window, &mut App) + 'static,
    {
        self.on_close = Some(Rc::new(on_close));
        self
    }

    /// Render the sliding indicator element for animated tab switching.
    ///
    /// Returns the indicator element together with the current animation
    /// `epoch`, which increments on every tab switch. Tabs key their own
    /// transitions (e.g. text color fade) on this epoch so they restart in sync
    /// with the indicator slide.
    pub(super) fn render_indicator(
        &self,
        bounds_rc: &Option<Rc<RefCell<TabIndicatorBounds>>>,
        from_keys: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<(AnyElement, u64)> {
        let has_indicator = matches!(
            self.variant,
            TabVariant::Segmented | TabVariant::Pill | TabVariant::Underline
        );
        let num_tabs = self.children.len();
        let selected_ix = self.selected_index.unwrap_or(usize::MAX);

        if !(has_indicator && num_tabs > 0 && selected_ix < num_tabs) {
            return None;
        }

        let prev_key = format!("{}-tab-prev", self.id);
        let anim_key = format!("{}-tab-anim", self.id);
        let init_key = format!("{}-tab-init", self.id);

        let prev_selected = window.use_keyed_state(prev_key, cx, |_, _| selected_ix);
        // (to_left, to_width, epoch)
        let anim_params = window.use_keyed_state(anim_key, cx, |_, _| (px(0.), px(0.), 0u64));
        let initialized = window.use_keyed_state(init_key, cx, |_, _| false);

        // First frame: trigger re-render to capture bounds via on_prepaint
        if !*initialized.read(cx) {
            initialized.update(cx, |v, _| *v = true);
        }

        self.update_anim_params(selected_ix, bounds_rc, &prev_selected, &anim_params, cx);

        let (to_left, to_width, epoch) = *anim_params.read(cx);
        if let Some(rc) = bounds_rc {
            rc.borrow_mut().placed = (to_left, to_width);
        }
        if to_width <= px(0.) {
            return None;
        }

        // The springs hold the indicator's own position and velocity, so a tab
        // switched again mid-slide is redirected from where the indicator
        // actually is rather than restarted from the tab it left.
        //
        // A switch made from the keyboard does not slide: the indicator is
        // under the new tab on the next frame, so a key press never waits.
        let indicator_key = format!("{}-tab-indicator", self.id);
        let slide = cx
            .theme()
            .motion_tokens()
            .spring_move
            .with_travel(!from_keys);
        let left = spring((indicator_key.clone(), "left"), to_left, slide, window, cx);
        let width = spring((indicator_key, "width"), to_width, slide, window, cx);

        let variant = self.variant;
        let outlined = self.outlined;
        let size = self.size;
        let (inner_height, inner_radius) = if self.window {
            (variant.height(size), WINDOW_TAB_RADIUS)
        } else if let Some(tray) = self.tray_metrics() {
            (tray.height, variant.inner_radius(size, cx))
        } else {
            (variant.inner_height(size), variant.inner_radius(size, cx))
        };

        let indicator = div()
            .absolute()
            .top_0()
            .bottom_0()
            .left(left)
            .w(width)
            .map(|el| match variant {
                TabVariant::Segmented => el.flex().items_center().child(
                    div()
                        .w_full()
                        .h(inner_height)
                        .rounded(inner_radius)
                        .map(|this| {
                            if outlined {
                                this.bg(cx.theme().tokens.secondary)
                            } else {
                                this.bg(cx.theme().popover)
                                    .shadow(crate::look::surface::resting(cx))
                            }
                        }),
                ),
                TabVariant::Pill => el.flex().items_center().child(
                    div()
                        .size_full()
                        .bg(cx.theme().tokens.primary)
                        .rounded(cx.theme().radius_full()),
                ),
                TabVariant::Underline => el.child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom_0()
                        .h(px(2.))
                        .bg(cx.theme().tokens.primary),
                ),
                _ => el,
            });

        Some((indicator.into_any_element(), epoch))
    }
}

impl Styled for TabBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl Sizable for TabBar {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}
