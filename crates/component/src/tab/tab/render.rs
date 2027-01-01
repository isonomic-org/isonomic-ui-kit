use super::*;

impl RenderOnce for Tab {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut normal_style = self.variant.normal(cx);
        let mut selected_style = self.variant.selected(cx);
        let mut disabled_style = self.variant.disabled(self.selected, cx);
        let mut hover_style = self.variant.hovered(self.selected, cx);
        if self.disabled {
            hover_style = self.variant.disabled(self.selected, cx);
        }
        if self.outlined && self.variant == TabVariant::Segmented {
            // An outlined bar sits on the page colour, so the selected tab is
            // marked with the grey fill rather than a lifted white pill.
            let fill: gpui::Background = cx.theme().tokens.secondary.into();
            selected_style.inner_bg = fill;
            selected_style.shadow = false;
            disabled_style.bg = cx.theme().transparent.into();
            if self.selected {
                normal_style.inner_bg = fill;
                hover_style.inner_bg = fill;
                disabled_style.inner_bg = fill;
            }
            hover_style.shadow = false;
        }
        if self.outlined && self.variant == TabVariant::Outline {
            // A filled outline bar marks the selected tab with the grey fill
            // and keeps the quiet edge instead of a dark ring.
            selected_style.bg = cx.theme().tokens.secondary.into();
            selected_style.border_color = cx.theme().border;
            selected_style.fg = cx.theme().foreground;
        }
        let tab_bar_prefix = self.tab_bar_prefix.unwrap_or_default();
        if !tab_bar_prefix {
            // The first tab meets the bar's start edge, so it drops that border.
            if self.ix == 0 && self.variant == TabVariant::Tab {
                let rtl = isonomic_ui_base::LayoutDirection::global(cx).is_rtl();
                for style in [
                    &mut normal_style,
                    &mut selected_style,
                    &mut disabled_style,
                    &mut hover_style,
                ] {
                    if rtl {
                        style.borders.right = px(0.);
                    } else {
                        style.borders.left = px(0.);
                    }
                }
            }
        }
        let tab_style = if self.disabled {
            &disabled_style
        } else if self.selected {
            &selected_style
        } else {
            &normal_style
        };
        let mut radius = self.variant.radius(self.size, cx);
        let mut inner_radius = self.variant.inner_radius(self.size, cx);
        let mut inner_paddings = self.variant.inner_paddings(self.size);
        let inner_margins = self.variant.inner_margins(self.size);
        let (height, mut inner_height) = if let Some(tray) = self.switcher_tray {
            inner_paddings.left = tray.padding_x;
            inner_paddings.right = tray.padding_x;
            (tray.height, tray.height)
        } else {
            (
                self.variant.height(self.size),
                self.variant.inner_height(self.size),
            )
        };
        if self.window {
            // The tab is its own pill: it fills the bar's height.
            inner_height = height;
            radius = WINDOW_TAB_RADIUS;
            inner_radius = WINDOW_TAB_RADIUS;
            inner_paddings.left = px(10.);
            // The close button brings its own room at the end.
            inner_paddings.right = if self.closable { px(0.) } else { px(10.) };
            // The sliding pill marks the selected tab, so an idle one shows
            // its hover on the tab itself.
            hover_style.bg = crate::look::ink::wash_strong(cx).into();
        }
        let aria_label = self.a11y_label();
        let folder = self.variant == TabVariant::Folder;
        let metrics = FolderTabMetrics::new(self.size, cx);
        let has_prefix = self.prefix.is_some();

        let segmented_indicator_active =
            self.variant == TabVariant::Segmented && self.indicator_active;
        let has_inline_inner_bg =
            self.selected && segmented_indicator_active && !self.indicator_ready;
        let inline_inner_bg = tab_style.inner_bg;
        let (inner_bg, hover_inner_bg) = if segmented_indicator_active && self.indicator_ready {
            (cx.theme().transparent.into(), cx.theme().transparent.into())
        } else if has_inline_inner_bg {
            (inline_inner_bg, inline_inner_bg)
        } else {
            (tab_style.inner_bg, hover_style.inner_bg)
        };
        let inner_shadow = tab_style.shadow && !segmented_indicator_active;

        // When a sliding indicator is active and ready, it alone represents the
        // selected state. Suppress the selected tab's own active background/border
        // so the two don't overlap during the switch animation (Segmented already
        // does this for its `inner_bg` above). Skip disabled tabs so a
        // disabled-selected tab keeps its dimmed styling instead of the
        // full-strength indicator color.
        let suppress_active_visual =
            self.selected && !self.disabled && self.indicator_active && self.indicator_ready;
        // Pill paints its active state via the outer `bg`.
        let selected_outer_bg = if suppress_active_visual && self.variant == TabVariant::Pill {
            cx.theme().transparent.into()
        } else {
            selected_style.bg
        };
        // Underline paints its active state via the bottom `border_color`.
        let selected_outer_border_color =
            if suppress_active_visual && self.variant == TabVariant::Underline {
                cx.theme().transparent
            } else {
                selected_style.border_color
            };

        // For Pill, the newly selected tab's text color (`primary_foreground`)
        // would otherwise snap to white instantly while the indicator is still
        // sliding into place. Fade it from the normal color in sync with the
        // indicator slide (keyed on the indicator epoch so it restarts on each
        // switch). `epoch == 0` is the initial layout (no slide), so we skip it.
        let animate_fg = self.selected
            && !self.disabled
            && self.variant == TabVariant::Pill
            && self.indicator_active
            && self.indicator_ready
            && self.indicator_epoch > 0;
        let fg_from = self.variant.normal(cx).fg;
        let fg_to = tab_style.fg;
        // Icon-only tabs are fixed-size and exempt from `max_width`.
        let max_width = self.max_width.filter(|_| self.icon.is_none());
        // The count rides in the label box, so the selected fill and the
        // sliding indicator take it in. Its fill is the tab's own ink at a low
        // strength, which holds on a plain, pill or segmented tab alike.
        let count_pill = self.count.map(|count| {
            let small = matches!(self.size, Size::XSmall | Size::Small);
            h_flex()
                .flex_shrink_0()
                .ml(if small { px(4.) } else { px(6.) })
                .h(px(16.))
                .min_w(px(16.))
                .px(px(5.))
                .justify_center()
                .rounded_full_style(cx)
                .bg(tab_style.fg.opacity(0.1))
                .text_badge()
                .child(format_tab_count(count))
        });

        let inner_content = h_flex()
            .flex_1()
            .h(inner_height)
            .line_height(relative(1.25))
            .whitespace_nowrap()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .margins(inner_margins)
            // Normally the label decides the tab width, so it never shrinks. With
            // `max_width` it is the one part that gives way.
            .map(|this| match max_width {
                Some(_) => this.flex_auto(),
                None => this.flex_shrink_0(),
            })
            .map(|this| match self.icon {
                // `flex_1()` above zeroes the basis, so `w` alone collapses the
                // box to the icon; `min_w` holds the width it asks for.
                Some(icon) => this
                    .w(inner_height * 1.25)
                    .min_w(inner_height * 1.25)
                    .child(icon.map(|this| match self.size {
                        Size::XSmall => this.size_2p5(),
                        Size::Small => this.size_3p5(),
                        Size::Large => this.size_4(),
                        _ => this.size_4(),
                    })),
                None => this
                    .paddings(inner_paddings)
                    .map(|this| match (self.label, max_width) {
                        // Text always takes its natural width, so it needs a box
                        // that is allowed to shrink to ellipsize inside of.
                        (Some(label), Some(_)) => this.child(
                            div()
                                .min_w_0()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(label),
                        ),
                        (Some(label), None) => this.child(label),
                        (None, _) => this,
                    })
                    .children(self.children)
                    .when_some(count_pill, |this, pill| this.child(pill))
                    // With the prefix's gap, 8px between icon and title, as in a Button.
                    .when(folder && has_prefix, |this| this.ps(px(4.), cx)),
            })
            .bg(inner_bg)
            .rounded(inner_radius)
            .when(inner_shadow, |this| this.shadow_xs())
            .hover(|this| this.bg(hover_inner_bg).rounded(inner_radius));

        let inner_element = if animate_fg {
            inner_content
                .with_animation(
                    ElementId::NamedInteger("tab-fg".into(), self.indicator_epoch),
                    Animation::new(Duration::from_millis(200)).with_easing(ease_in_out_cubic),
                    move |this, delta| this.text_color(Lerp::lerp(&fg_from, &fg_to, delta)),
                )
                .into_any_element()
        } else {
            inner_content.into_any_element()
        };

        let ring = cx.theme().ring;
        let fill = if self.selected {
            selected_outer_bg
        } else {
            hover_style.bg
        };
        let (_, held) = crate::press_fills(fill.as_solid().unwrap_or_default(), cx);
        self.base
            .id(self.id.clone().unwrap_or_else(|| self.ix.into()))
            .selected(self.selected)
            .disabled(self.disabled)
            .when(!self.disabled, |this| {
                this.active(|style| self.active_style.unwrap_or_else(|| style.bg(held)))
            })
            .when_some(aria_label, |this, label| this.accessibility_label(label))
            .styles(|styles| {
                styles
                    .selected(|style| {
                        style
                            .text_color(selected_style.fg)
                            .bg(selected_outer_bg)
                            .border_l(selected_style.borders.left)
                            .border_r(selected_style.borders.right)
                            .border_t(selected_style.borders.top)
                            .border_b(selected_style.borders.bottom)
                            .border_color(selected_outer_border_color)
                    })
                    .disabled(|style| {
                        style
                            .text_color(disabled_style.fg)
                            .bg(disabled_style.bg)
                            .border_l(disabled_style.borders.left)
                            .border_r(disabled_style.borders.right)
                            .border_t(disabled_style.borders.top)
                            .border_b(disabled_style.borders.bottom)
                            .border_color(disabled_style.border_color)
                    })
            })
            // Keyboard focus (the tab list roves it with the arrow keys) gets
            // the theme ring. An inset shadow draws it inside the tab, so the
            // bar neither shifts nor clips it as focus moves.
            .focus_visible(|style| {
                style.shadow(vec![gpui::BoxShadow {
                    color: ring,
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(0.),
                    spread_radius: px(2.),
                    inset: true,
                }])
            })
            .relative()
            // Prefix, label and suffix read from the start edge.
            .flex_row_dir(cx)
            // Wrapping would move the overflow onto a clipped second line instead
            // of letting the label shrink, so a capped tab lays out on one line.
            .map(|this| match max_width {
                Some(max_width) => this.flex_nowrap().max_w(max_width),
                None => this.flex_wrap(),
            })
            .gap_1p5()
            .items_center()
            .flex_shrink_0()
            .h(height)
            // A folder tab's curves reach past its bounds.
            .when(!folder && !self.window, |this| this.overflow_hidden())
            .map(|this| match self.size {
                Size::XSmall | Size::Small => this.text_label_small(),
                _ => this.text_label(),
            })
            .rounded(radius)
            .when(
                self.disabled
                    && self.variant == TabVariant::Segmented
                    && !self.window
                    && !self.bar_dimmed,
                |this| this.opacity(DISABLED_SEGMENT_OPACITY),
            )
            .when(folder, |this| {
                this.px(metrics.padding_x).pb(metrics.top_padding)
            })
            .when(!self.selected && !self.disabled, |this| {
                this.text_color(normal_style.fg)
                    .bg(normal_style.bg)
                    .border_l(normal_style.borders.left)
                    .border_r(normal_style.borders.right)
                    .border_t(normal_style.borders.top)
                    .border_b(normal_style.borders.bottom)
                    .border_color(normal_style.border_color)
            })
            .hover(|this| {
                // Always register the hover style: GPUI only refreshes the cached
                // hover state while one is present. If the selected tab skipped it,
                // the stale state would keep hover colors after unselecting.
                if self.disabled {
                    return this;
                }
                if let Some(custom) = self.hover_style {
                    return custom;
                }
                if self.selected {
                    return this;
                }
                this.text_color(hover_style.fg)
                    .bg(hover_style.bg)
                    .border_l(hover_style.borders.left)
                    .border_r(hover_style.borders.right)
                    .border_t(hover_style.borders.top)
                    .border_b(hover_style.borders.bottom)
                    .border_color(hover_style.border_color)
                    .rounded(radius)
            })
            .when(folder && self.selected, |this| {
                this.child(folder_tab_shape(
                    metrics,
                    cx.theme().tokens.tab_active.into(),
                ))
            })
            .when(
                folder && self.hovered && !self.selected && !self.disabled,
                |this| {
                    this.child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .right_0()
                            .bottom(metrics.top_padding)
                            .rounded(metrics.radius)
                            .bg(cx.theme().tokens.secondary),
                    )
                },
            )
            // In the 2 px gap after the tab, on a whole pixel.
            .when(self.window && self.separator, |this| {
                this.child(
                    div()
                        .absolute()
                        .inset_e(-WINDOW_TAB_GAP, cx)
                        .debug_selector({
                            let ix = self.ix;
                            move || format!("tab-separator-{ix}")
                        })
                        .top((height - px(16.)) / 2.)
                        .w(px(1.))
                        .h(px(16.))
                        .bg(cx.theme().border),
                )
            })
            // In the gap after the tab (on its end edge), on a whole pixel, level
            // with the content.
            .when(folder && self.separator, |this| {
                this.child(
                    div()
                        .absolute()
                        .inset_e(-(FOLDER_TAB_GAP / 2.), cx)
                        .top((height - metrics.top_padding - metrics.separator_height) / 2.)
                        .w(px(1.))
                        .h(metrics.separator_height)
                        .bg(cx.theme().border),
                )
            })
            .when(has_inline_inner_bg, |this| {
                this.child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top_0()
                        .bottom_0()
                        .flex()
                        .items_center()
                        .child(
                            div()
                                .w_full()
                                .h(inner_height)
                                .bg(inline_inner_bg)
                                .rounded(inner_radius)
                                .when(tab_style.shadow, |this| this.shadow_sm()),
                        ),
                )
            })
            // Under `max_width` the label is the only part that gives way, so
            // hold the prefix and suffix (e.g. a close button) at their full size.
            .when_some(self.prefix, |this, prefix| {
                this.child(
                    div()
                        .when_some(max_width, |this, _| this.flex_shrink_0())
                        .child(prefix),
                )
            })
            .child(inner_element)
            .when_some(self.suffix, |this, suffix| {
                this.child(
                    div()
                        .when_some(max_width, |this, _| this.flex_shrink_0())
                        .child(suffix),
                )
            })
            .when_some(self.on_click.clone(), |this, on_click| {
                this.on_click(move |event, window, cx| on_click(event, window, cx))
            })
    }
}
