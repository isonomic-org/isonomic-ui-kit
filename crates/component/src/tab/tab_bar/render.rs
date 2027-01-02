use super::*;

impl RenderOnce for TabBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tray = self.tray_metrics();
        let spaced = tray.filter(|_| self.switcher_layout == SwitcherLayout::Spaced);
        let default_gap = match self.size {
            Size::Small | Size::XSmall => px(8.),
            Size::Large => px(16.),
            _ => px(12.),
        };
        let (bg, paddings, gap): (Background, _, _) = match self.variant {
            TabVariant::Tab => {
                let padding = Edges::all(px(0.));
                (cx.theme().tokens.tab_bar.into(), padding, px(0.))
            }
            TabVariant::Outline => {
                let padding = Edges::all(px(0.));
                (cx.theme().transparent.into(), padding, default_gap)
            }
            TabVariant::Pill => {
                let padding = Edges::all(px(0.));
                (cx.theme().transparent.into(), padding, px(4.))
            }
            TabVariant::Segmented if self.window => (
                cx.theme().transparent.into(),
                Edges::all(px(0.)),
                WINDOW_TAB_GAP,
            ),
            TabVariant::Segmented => {
                let padding_x = match self.size {
                    Size::XSmall => px(2.),
                    Size::Small => px(3.),
                    _ => px(4.),
                };
                let padding = Edges {
                    left: padding_x,
                    right: padding_x,
                    ..Default::default()
                };

                let bg: gpui::Background = if self.outlined {
                    cx.theme().background.into()
                } else {
                    cx.theme().tokens.tab_bar_segmented.into()
                };
                if let Some(tray) = tray {
                    let gap = if spaced.is_some() { px(2.) } else { px(0.) };
                    (bg, Edges::all(tray.inset), gap)
                } else {
                    (bg, padding, px(2.))
                }
            }
            TabVariant::Underline => {
                // This gap is same as the tab inner_paddings
                let gap = match self.size {
                    Size::XSmall => px(10.),
                    Size::Small => px(12.),
                    Size::Large => px(20.),
                    _ => px(16.),
                };

                (cx.theme().transparent.into(), Edges::all(px(0.)), gap)
            }
            TabVariant::Folder => (
                cx.theme().tokens.tab_bar.into(),
                Edges::all(px(0.)),
                FOLDER_TAB_GAP,
            ),
        };
        let overhang = self.variant.overhang(self.size, cx);
        // Inside the tabs rather than on the bar, so the bar's prefix and
        // suffix center on the full height like the tabs' content does.
        let tabs_top_padding = match self.variant {
            TabVariant::Folder => FolderTabMetrics::new(self.size, cx).top_padding,
            _ => px(0.),
        };

        let has_indicator = matches!(
            self.variant,
            TabVariant::Segmented | TabVariant::Pill | TabVariant::Underline
        );
        let num_tabs = self.children.len();
        let rtl = LayoutDirection::global(cx).is_rtl();
        let has_suffix_or_menu = self.suffix.is_some() || self.menu;

        // Bounds tracking for tab indicator animation.
        // Uses Rc<RefCell> to avoid triggering re-renders from prepaint writes.
        let bounds_rc = if has_indicator && num_tabs > 0 {
            let rc: Rc<RefCell<TabIndicatorBounds>> = window
                .use_keyed_state(format!("{}-tab-bounds", self.id), cx, |_, _| {
                    Rc::new(RefCell::new(TabIndicatorBounds::new(num_tabs)))
                })
                .read(cx)
                .clone();
            rc.borrow_mut().resize(num_tabs);
            Some(rc)
        } else {
            None
        };

        // Without a tracked handle the bar still needs one to reveal a clicked tab.
        let scroll_handle = self.scroll_handle.clone().unwrap_or_else(|| {
            window
                .use_keyed_state(format!("{}-scroll", self.id), cx, |_, _| {
                    ScrollHandle::new()
                })
                .read(cx)
                .clone()
        });
        let reveal = TabReveal {
            spring_id: format!("{}-reveal", self.id).into(),
            target: window.use_keyed_state(format!("{}-reveal", self.id), cx, |_, _| None),
            scroll_handle: scroll_handle.clone(),
            view: window.current_view(),
            peek: match self.size {
                Size::XSmall | Size::Small => px(24.),
                Size::Large => px(40.),
                _ => px(32.),
            },
            num_tabs,
            rtl,
            leading: usize::from(rtl && has_suffix_or_menu),
        };
        reveal.advance(window, cx);

        let padding_x = paddings.left;
        // Whether the last switch came from the keyboard. A cell, so the click
        // handlers can write it without asking for another render.
        let from_keys: Rc<Cell<bool>> = window
            .use_keyed_state(format!("{}-tab-from-keys", self.id), cx, |_, _| {
                Rc::new(Cell::new(false))
            })
            .read(cx)
            .clone();
        let indicator = self.render_indicator(&bounds_rc, from_keys.get(), window, cx);
        let indicator_epoch = indicator.as_ref().map(|(_, epoch)| *epoch).unwrap_or(0);
        let mut indicator_element = indicator.map(|(el, _)| el);
        let indicator_ready = indicator_element.is_some();

        let view = window.current_view();
        let mut item_metas: Vec<(
            Option<SharedString>,
            Option<Icon>,
            bool,
            Option<TabClickHandler>,
        )> = Vec::new();
        let selected_index = self.selected_index;
        let tabs = self.base;
        let mut rendered_tabs = Vec::with_capacity(self.children.len());
        let max_width = self.max_width;
        // A hovered folder tab shows its fill and hides the separators beside
        // it, one of which belongs to its neighbor, so the bar tracks the hover.
        // A closable tab shows its close button on hover, too.
        let on_close = self.on_close.clone();
        let hovered_tab = (self.variant == TabVariant::Folder || self.window || on_close.is_some())
            .then(|| {
                window.use_keyed_state(format!("{}-tab-hovered", self.id), cx, |_, _| None::<usize>)
            });
        // A closed tab sends no hover end, so drop an index past the last tab.
        let hovered_ix = hovered_tab
            .as_ref()
            .and_then(|state| *state.read(cx))
            .filter(|ix| *ix < self.children.len());
        let has_shape = |ix| selected_index == Some(ix) || hovered_ix == Some(ix);

        // A segmented control with every tab disabled fades as one, its
        // selected tab still the raised chip.
        let bar_dimmed = self.variant == TabVariant::Segmented
            && !self.window
            && !self.children.is_empty()
            && self.children.iter().all(|tab| tab.disabled);

        for (ix, child) in self.children.into_iter().enumerate() {
            item_metas.push((
                child.label.clone(),
                child.icon.clone(),
                child.disabled,
                None,
            ));
            let tab_bar_prefix = child.tab_bar_prefix.unwrap_or(true);
            let mut tab = child
                .ix(ix)
                .tab_bar_prefix(tab_bar_prefix)
                .max_width(max_width)
                .with_variant(self.variant)
                .with_size(self.size);
            tab.indicator_active = has_indicator;
            tab.indicator_ready = indicator_ready;
            tab.outlined = self.outlined;
            tab.window = self.window;
            tab.switcher_tray = tray;
            tab.indicator_epoch = indicator_epoch;
            tab.hovered = hovered_ix == Some(ix);
            tab.bar_dimmed = bar_dimmed;
            tab.separator = (self.variant == TabVariant::Folder || self.window)
                && ix + 1 < num_tabs
                && !has_shape(ix)
                && !has_shape(ix + 1);
            let disabled = tab.disabled;
            if let Some(on_close) = on_close.clone().filter(|_| !disabled) {
                let selected = selected_index == Some(ix);
                let shown = selected || hovered_ix == Some(ix);
                let name = tab
                    .aria_label
                    .clone()
                    .or_else(|| tab.label.clone())
                    .unwrap_or_else(|| t!("Dock.Unnamed").into());
                // A hidden button would still be read out by a screen reader,
                // so an idle tab holds only its room.
                tab.closable = true;
                let close = div()
                    .flex_shrink_0()
                    .me(px(4.), cx)
                    .debug_selector(move || format!("tab-close-{ix}"))
                    .map(|this| {
                        if shown {
                            this.child(
                                Button::new(("tab-close", ix))
                                    .icon(IconName::Close)
                                    .ghost()
                                    .xsmall()
                                    // From the keyboard, the selected tab closes.
                                    .tab_stop(selected)
                                    .accessibility_label(SharedString::from(
                                        t!("Dock.Close Tab", name = name).to_string(),
                                    ))
                                    .on_click(move |_, window, cx| {
                                        cx.stop_propagation();
                                        on_close(&ix, window, cx);
                                    }),
                            )
                        } else {
                            this.child(div().size_5())
                        }
                    });
                tab.suffix = Some(match tab.suffix.take() {
                    Some(suffix) => h_flex()
                        .flex_row_dir(cx)
                        .flex_shrink_0()
                        .child(suffix)
                        .child(close)
                        .into_any_element(),
                    None => close.into_any_element(),
                });
            }
            let mut tab = tab
                .when_some(selected_index, |tab, selected_index| {
                    tab.selected(selected_index == ix)
                })
                .map(|mut tab| {
                    // The bar's callback replaces the tab's own.
                    let on_click: Option<TabClickHandler> = match self.on_click.clone() {
                        Some(on_click) => {
                            Some(Rc::new(move |_, window, cx| on_click(&ix, window, cx)))
                        }
                        None => tab.on_click.take(),
                    };
                    tab.on_click = on_click.map(|on_click| {
                        let reveal = reveal.clone();
                        let from_keys = from_keys.clone();
                        Rc::new(
                            move |event: &ClickEvent, window: &mut Window, cx: &mut App| {
                                from_keys.set(is_keyboard_click(event));
                                reveal.reveal(ix, cx);
                                on_click(event, window, cx)
                            },
                        ) as TabClickHandler
                    });
                    tab
                });
            // The overflow menu item runs the same handler as the visible tab:
            // the bar's callback when set, otherwise the tab's own.
            if let Some(meta) = item_metas.last_mut() {
                meta.3 = tab.on_click.clone();
            }
            // The wrapper below is the flex item the bar lays out, so a tab's
            // own `flex_grow` / `flex_basis` (e.g. `flex_1()`) must size it.
            let flex_grow = tab.style().flex_grow;
            let flex_basis = tab.style().flex_basis;
            // In RTL the strip runs from the right: the last tab, laid out
            // first, takes the free space before it. An auto margin collapses
            // to zero once the tabs overflow, so they still scroll from the
            // origin rather than past the left edge of the viewport.
            let push_end = rtl && !has_suffix_or_menu && ix + 1 == num_tabs;

            rendered_tabs.push(if let Some(ref rc) = bounds_rc {
                let rc = rc.clone();
                let selected = selected_index == Some(ix);
                // `tabs-inner` is tracked by `ScrollHandle`, which indexes its
                // direct children. Keep the indicator inside the first tab so
                // only logical tabs occupy those indices.
                let wrapper = div()
                    .flex_shrink_0()
                    .map(|mut this| {
                        this.style().flex_grow = flex_grow;
                        this.style().flex_basis = flex_basis;
                        this
                    })
                    .when(push_end, |this| this.ml_auto())
                    .on_prepaint(move |bounds, window, _| {
                        let mut measured = rc.borrow_mut();
                        if let Some(slot) = measured.tabs.get_mut(ix) {
                            *slot = bounds;
                        }
                        // Render places the indicator from the bounds an
                        // earlier frame measured, and a view that nothing
                        // changed may not render again. When the selected tab
                        // is measured elsewhere than its indicator (on the
                        // bar's first frame above all), render the view again
                        // on the next frame. Not while the bar has no width:
                        // render leaves the indicator where it was then.
                        if selected && measured.container.size.width > px(0.) {
                            let first = measured
                                .tabs
                                .first()
                                .map_or(bounds.origin.x, |tab| tab.origin.x);
                            if (bounds.origin.x - first, bounds.size.width) != measured.placed {
                                window.on_next_frame(move |_, cx| cx.notify(view));
                            }
                        }
                    })
                    .relative()
                    .when(ix == 0, |this| {
                        this.when_some(indicator_element.take(), |this, indicator| {
                            this.child(indicator)
                        })
                    })
                    .child(tab);
                // Only a bar that tracks hover gives its tabs an id, so other
                // bars keep their element paths.
                match hovered_tab.clone() {
                    Some(state) => wrapper
                        .id(("indicator-tab", ix))
                        .when(!disabled, |this| this.on_hover(track_hover(state, ix)))
                        .into_any_element(),
                    None => wrapper.into_any_element(),
                }
            } else if let Some(hovered_tab) = hovered_tab.clone() {
                div()
                    .id(("folder-tab", ix))
                    .flex_shrink_0()
                    .map(|mut this| {
                        this.style().flex_grow = flex_grow;
                        this.style().flex_basis = flex_basis;
                        this
                    })
                    .when(push_end, |this| this.ml_auto())
                    .when(!disabled, |this| {
                        this.on_hover(track_hover(hovered_tab, ix))
                    })
                    .child(tab)
                    .into_any_element()
            } else {
                tab.when(push_end, |this| this.ml_auto()).into_any_element()
            });
        }
        // `ScrollHandle` indexes the strip's children in layout order, which
        // `TabReveal::item` maps back to tab indices.
        if rtl {
            rendered_tabs.reverse();
        }
        let last_empty_space = has_suffix_or_menu.then(|| {
            div()
                .flex_shrink_0()
                .when(rtl, |this| this.ml_auto())
                .child(self.last_empty_space)
        });

        tabs.group("tab-bar")
            .relative()
            // Prefix, tabs, overflow menu and suffix read from the start edge.
            .flex_row_dir(cx)
            .items_center()
            .bg(bg)
            .text_color(cx.theme().tab_foreground)
            .when(
                self.variant == TabVariant::Underline || self.variant == TabVariant::Tab,
                |this| {
                    this.child(
                        div()
                            .id("border-b")
                            .absolute()
                            .left_0()
                            .bottom_0()
                            .size_full()
                            .border_b_1()
                            .border_color(cx.theme().border),
                    )
                },
            )
            .when(
                self.outlined && self.variant == TabVariant::Segmented,
                |this| this.border_1().border_color(cx.theme().border),
            )
            .rounded(if self.window {
                px(0.)
            } else if let Some(tray) = spaced {
                let pill = self.variant.inner_radius(self.size, cx);
                if pill > px(0.) {
                    pill + tray.inset
                } else {
                    pill
                }
            } else {
                self.variant.tab_bar_radius(self.size, cx)
            })
            .paddings(paddings)
            .when(bar_dimmed, |this| {
                this.opacity(super::super::tab::DISABLED_SEGMENT_OPACITY)
            })
            .refine_style(&self.style)
            .when_some(self.prefix, |this, prefix| this.child(prefix))
            .child(
                h_flex()
                    .id("tabs")
                    .flex_1()
                    .min_w_0()
                    .mx(-padding_x)
                    .px(padding_x)
                    // Room inside the clipped strip for the window pill's
                    // ring and shadow.
                    .when(self.window, |this| this.mx(px(-2.)).my(px(-2.)))
                    .overflow_x_hidden()
                    // `on_prepaint` adds a canvas child. Keep that helper on
                    // the non-scrolling wrapper so it cannot shift tab indices.
                    .when_some(bounds_rc.clone(), |this, rc| {
                        this.on_prepaint(move |bounds, _, _| {
                            rc.borrow_mut().container = bounds;
                        })
                    })
                    .child(
                        h_flex()
                            .id("tabs-inner")
                            // Fill the bar so tabs can grow into the free space;
                            // as a scroll container it still shrinks below its content.
                            .flex_1()
                            // Keep the scroll viewport inside the wrapper padding so
                            // explicit reveals leave space at both ends of the bar.
                            .relative()
                            // Room for the end tabs' curves inside the viewport.
                            .px(overhang)
                            .pt(tabs_top_padding)
                            .when(self.window, |this| this.px(overhang + px(2.)).py(px(2.)))
                            .gap(gap)
                            .overflow_x_scroll()
                            .lock_scroll_axis()
                            .track_scroll(&scroll_handle)
                            .map(|this| {
                                if rtl {
                                    this.children(last_empty_space).children(rendered_tabs)
                                } else {
                                    this.children(rendered_tabs).children(last_empty_space)
                                }
                            }),
                    )
                    // Outside the tracked children so tab indices stay unchanged.
                    .child(ScrollableMask::vertical_wheel(&scroll_handle)),
            )
            .when(self.menu, |this| {
                this.child(
                    Button::new("more")
                        .xsmall()
                        .ghost()
                        .dropdown_caret(true)
                        .dropdown_menu(move |mut this, _, _| {
                            this = this.scrollable(true);
                            for (ix, (label, icon, disabled, on_click)) in
                                item_metas.iter().enumerate()
                            {
                                let base = if let Some(label) = label.clone() {
                                    PopupMenuItem::new(label)
                                } else if let Some(icon) = icon.clone() {
                                    PopupMenuItem::element(move |_, _| icon.clone())
                                } else {
                                    PopupMenuItem::new(t!("Dock.Unnamed"))
                                };
                                this = this.item(
                                    base.checked(selected_index == Some(ix))
                                        .disabled(*disabled)
                                        .when_some(on_click.clone(), |this, on_click| {
                                            this.on_click(move |event, window, cx| {
                                                on_click(event, window, cx)
                                            })
                                        }),
                                );
                            }

                            this
                        })
                        .anchor(Anchor::TopRight),
                )
            })
            .when_some(self.suffix, |this, suffix| this.child(suffix))
    }
}
