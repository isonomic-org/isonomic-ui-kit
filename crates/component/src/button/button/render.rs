use super::*;
use std::cell::Cell;

#[derive(Default)]
struct ButtonInteraction {
    hovered: bool,
    focused: Cell<bool>,
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let style: ButtonVariant = self.variant;
        let interactive = self.interactive();
        let hoverable = self.hoverable();
        let disabled = self.disabled;
        let selected = self.shows_selected_style();
        let loading = self.loading;
        let tooltip_placement = self.tooltip_placement;
        let tooltip_show_delay = self.tooltip_show_delay;
        let hover_group = self.hover_group;
        let hover_group_held = self.hover_group_held;
        let (border_corners, border_edges) =
            super::super::logical_corners_edges(self.border_corners, self.border_edges, cx);
        let mut base = self.base;
        let children = self.children;
        let instance_style = base.style().clone();
        let normal_style = style.normal(self.outline, cx);
        let selected_style = style.selected(self.outline, cx);
        let icon_size = self.icon_size.unwrap_or_else(|| match self.size {
            Size::Size(v) => Size::Size(v * 0.75),
            _ => self.size,
        });
        let has_content = self.icon.is_some() || self.label.is_some() || !children.is_empty();
        // Only borderless variants use this; the others tint their border.
        let focus_line = if style.no_padding() {
            FocusLine::Outside
        } else if style.is_ghost() {
            FocusLine::Edge
        } else {
            FocusLine::Inside(normal_style.fg.opacity(FOCUS_LINE_OPACITY))
        };

        let focus_handle = self.focus_handle.clone().unwrap_or_else(|| {
            window
                .use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone()
        });
        let is_focused = focus_handle.is_focused(window);

        // Hover is tracked here, not left to GPUI's hover style, so that fills,
        // ink and the raised ring fade over the theme's fast duration instead
        // of snapping.
        let interaction = window.use_keyed_state(
            ElementId::NamedChild(Arc::new(self.id.clone()), "interaction".into()),
            cx,
            |_, _| ButtonInteraction::default(),
        );
        let hovered_now = interactive && !selected && interaction.read(cx).hovered;
        let entered = !interaction.read(cx).focused.replace(is_focused) && is_focused;
        let fade = crate::look::hover_fade(self.id.clone(), hovered_now, window, cx);
        // The default button is a raised surface: no border, a hairline ring
        // and a soft shadow that firm up under the pointer.
        let raised = style.is_default() && !self.outline;
        let hover_style = style.hovered(self.outline, cx);
        let (rest_bg, hover_bg) = if raised {
            let surface = cx.theme().popover;
            (Background::from(surface), Background::from(surface))
        } else {
            (normal_style.bg, hover_style.bg)
        };
        let (rest_fg, hover_fg) = if style.is_ghost() && !self.outline {
            (crate::look::ink::muted(cx), cx.theme().foreground)
        } else {
            (normal_style.fg, hover_style.fg)
        };
        let ghost_wash = (style.is_ghost() && !self.outline).then(|| crate::look::ink::wash(cx));
        let bg_now: Background = match ghost_wash {
            Some(wash) => crate::look::mix(cx.theme().transparent, wash, fade).into(),
            None => match (rest_bg.as_solid(), hover_bg.as_solid()) {
                (Some(a), Some(b)) => crate::look::mix(a, b, fade).into(),
                _ if fade >= 0.5 => hover_bg,
                _ => rest_bg,
            },
        };
        let fg_now = crate::look::mix(rest_fg, hover_fg, fade);
        let raised_shadow = raised.then(|| {
            crate::look::mix_shadows(
                &crate::look::surface::resting(cx),
                &crate::look::surface::resting_hover(cx),
                fade,
            )
        });
        let leading_icon = self.icon.is_some() || self.loading;
        let has_label = self.label.is_some() || !children.is_empty();

        let rounding = match self.rounded {
            ButtonRounded::Small => cx.theme().radius * 0.5,
            ButtonRounded::Medium => cx.theme().radius,
            ButtonRounded::Large => cx.theme().radius * 2.0,
            ButtonRounded::Size(px) => px,
            ButtonRounded::None => Pixels::ZERO,
        };

        let root = base
            // Every button shows the pointing hand while it can be pressed; a
            // disabled or loading one shows the arrow.
            .pressable(interactive)
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .when(
                !disabled && cx.theme().shadow && normal_style.shadow,
                |this| this.shadow_xs(),
            )
            .when_some(raised_shadow.filter(|_| !disabled), |this, shadow| {
                this.shadow(shadow)
            })
            .when(!style.no_padding(), |this| {
                if self.label.is_none() && children.is_empty() {
                    // Icon Button
                    match self.size {
                        Size::Size(px) => this.size(px),
                        Size::XSmall => this.size_5(),
                        Size::Small => this.size_6(),
                        Size::Medium => this.size_7(),
                        Size::Large => this.size_8(),
                    }
                } else {
                    // Normal Button
                    match self.size {
                        Size::Size(size) => this.px(size * 0.2),
                        Size::XSmall => this.h_5().px_1().when(self.compact, |this| this.min_w_5()),
                        // A leading icon takes 2px off the padding on its side,
                        // so the icon, not the box, looks centred.
                        Size::Small => this
                            .h_6()
                            .px_2()
                            .when(leading_icon && has_label, |this| this.pl_1p5())
                            .when(self.compact, |this| this.min_w_6().px_1p5()),
                        Size::Medium => this
                            .h_7()
                            .px_2p5()
                            .when(leading_icon && has_label, |this| this.pl_2())
                            .when(self.compact, |this| this.min_w_7().px_2()),
                        Size::Large => this
                            .h_8()
                            .px_3()
                            .when(leading_icon && has_label, |this| this.pl_2p5())
                            .when(self.compact, |this| this.min_w_8().px_2()),
                    }
                }
            })
            .when(border_corners.top_left, |this| this.rounded_tl(rounding))
            .when(border_corners.top_right, |this| this.rounded_tr(rounding))
            .when(border_corners.bottom_left, |this| this.rounded_bl(rounding))
            .when(border_corners.bottom_right, |this| {
                this.rounded_br(rounding)
            })
            .when(
                self.outline || (self.variant.is_default() && !raised),
                |this| {
                    this.when(border_edges.left, |this| this.border_l_1())
                        .when(border_edges.right, |this| this.border_r_1())
                        .when(border_edges.top, |this| this.border_t_1())
                        .when(border_edges.bottom, |this| this.border_b_1())
                },
            )
            .when(!self.disabled && !selected, |this| {
                this.border_color(normal_style.border)
                    .bg(bg_now)
                    .text_color(fg_now)
                    .when(normal_style.underline, |this| this.text_decoration_1())
                    // A loading button keeps its normal colors, but must not react
                    // to the pointer, it is not waiting for another click.
                    .when(interactive, |this| {
                        this.active(|this| {
                            let active_style = style.active(self.outline, cx);
                            this.bg(active_style.bg)
                                .border_color(active_style.border)
                                .text_color(active_style.fg)
                        })
                        .when_some(hover_group, |this, group| {
                            let idle_bg = style.hovered(self.outline, cx).bg.opacity(0.5);
                            this.when(hover_group_held, |this| this.bg(idle_bg))
                                .group_hover(group, |this| this.bg(idle_bg))
                        })
                    })
            })
            .hover(|this| {
                // Always register the hover style: GPUI only refreshes the cached
                // hover state while one is present. If a selected button skipped it,
                // the stale state would keep hover colors after unselecting.
                if !interactive || selected {
                    return this;
                }
                // Fill and ink fade in through `fade` above; only the edge
                // changes here.
                this.border_color(hover_style.border)
            })
            .refine_style(&instance_style);

        // The explicit name wins: it exists precisely for the cases where the
        // visible content is not what a listener needs to hear.
        let accessibility_label = self
            .accessibility_label
            .clone()
            .or_else(|| self.label.clone());
        // Like an HTML `title`, the tooltip describes the button. A button
        // with nothing else to go by, such as one that shows only an icon,
        // takes the tooltip as its name instead.
        let tooltip_text = self.tooltip.as_ref().map(|(tooltip, _)| tooltip.clone());
        let (accessibility_label, description) = match accessibility_label {
            Some(label) => (Some(label), tooltip_text),
            None => (tooltip_text, None),
        };
        // A loading button says so in words, since its spinner is only seen.
        let description = busy_description(description, self.loading);
        // A loading button with no icon shows the spinner where an icon would sit.
        let icon = self.icon.or_else(|| {
            self.loading.then(|| {
                ButtonIcon::from(
                    Spinner::new()
                        .color(normal_style.fg)
                        .when_some(self.loading_icon.clone(), |this, icon| this.icon(icon)),
                )
            })
        });
        let has_tooltip = self.tooltip.is_some() || self.tooltip_builder.is_some();
        let content = h_flex()
            // Only on keyboard entry. The scroll owner decides whether to move,
            // and subsequent draws must leave manual scrolling alone.
            .when(entered && window.last_input_was_keyboard(), |this| {
                this.on_children_prepainted(|children, window, _| {
                    if let Some(target) = children.first() {
                        window.request_autoscroll(*target);
                    }
                })
            })
            .flex_row_dir(cx)
            .id("label")
            .size_full()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .items_center()
            .justify_center()
            .map(|this| match self.size {
                Size::XSmall | Size::Small => this.text_label_small().gap_1(),
                Size::Size(size) => this.text_size(size * 0.45).gap_1p5(),
                _ => this.text_label().gap_1p5(),
            })
            .refine_style(&self.content_style)
            .when(self.truncate_label, |this| this.min_w_0().max_w_full())
            .when_some(icon, |this, icon| {
                this.child(
                    icon.loading_icon(self.loading_icon)
                        .loading(self.loading)
                        .spinner_color(normal_style.fg)
                        .with_size(icon_size),
                )
            })
            .when_some(self.label, |this, label| {
                this.child(
                    div()
                        .min_w_0()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        // The label gives way first: it shrinks and clips,
                        // so what follows it stays in view.
                        .when(self.truncate_label, |this| {
                            this.flex_shrink(1.).overflow_hidden()
                        })
                        .child(label),
                )
            })
            .children(children)
            .when(self.dropdown_caret, |this| {
                this.when(has_content, |this| this.justify_between()).child(
                    div()
                        .flex_none()
                        .child(Caret::new(self.size).text_color(normal_style.fg.opacity(0.75))),
                )
            });
        root.role(self.role.resolve(|| {
            if self.variant.is_link() {
                Role::Link
            } else {
                Role::Button
            }
        }))
        .selected(selected)
        .disabled(disabled)
        // Base layers semantic states over the builder chain, so the caller's
        // own style is replayed inside each state to keep it the closest layer.
        .styles(|styles| {
            styles
                .selected(|style| {
                    style
                        .bg(selected_style.bg)
                        .border_color(selected_style.border)
                        .text_color(selected_style.fg)
                        .refine_style(&instance_style)
                })
                // A disabled button keeps its look and fades to 40%, so every
                // variant reads as itself, only unavailable.
                .disabled(|style| {
                    style
                        .opacity(body_opacity(true, loading))
                        .refine_style(&instance_style)
                })
        })
        .when_some(accessibility_label, |this, label| {
            this.accessibility_label(label)
        })
        .when_some(description, |this, description| {
            this.aria_description(description)
        })
        .when_some(self.open, |this, open| this.aria_expanded(open))
        .when_some(self.toggled, |this, toggled| {
            this.aria_toggled(if toggled {
                gpui::accesskit::Toggled::True
            } else {
                gpui::accesskit::Toggled::False
            })
        })
        .track_focus(&focus_handle)
        .tab_index(self.tab_index)
        .tab_stop(self.tab_stop)
        .child(content)
        // A loading button stays at full strength: the spinner in place of
        // its leading icon says it is busy, and it takes no clicks meanwhile.
        // Escape puts away a tooltip the button's focus opened; the key still
        // reaches whatever else listens for it, such as a dialog.
        .when(has_tooltip, |this| {
            this.on_key_down(|event, window, cx| {
                if event.keystroke.key == "escape"
                    && let Some(overlay) = crate::root::WindowState::tooltip_overlay(window, cx)
                {
                    overlay.update(cx, |overlay, cx| overlay.hide(cx));
                }
            })
        })
        .when(!disabled, |this| {
            this.on_any_mouse_down(move |event, window, cx| {
                // A press with any mouse button must not focus the button.
                window.prevent_default();
                if event.button != MouseButton::Left {
                    return;
                }

                if loading {
                    cx.stop_propagation();
                    return;
                }

                // Pressing a button must not start the window-level text selection.
                crate::global_state::GlobalState::suppress_text_selection(cx);
            })
        })
        .when_some(self.on_click, |this, on_click| {
            this.on_click(move |event, window, cx| {
                if loading {
                    cx.stop_propagation();
                    return;
                }

                on_click(event, window, cx);
            })
        })
        .when(loading, |this| {
            this.on_click(|_, _, cx| cx.stop_propagation())
        })
        .map(|this| {
            // One hover listener per element: it records the hover for the
            // fade, calls the caller's listener, and drives the tooltip.
            let on_hover = self.on_hover.filter(|_| hoverable);
            let hover: crate::tooltip::HoverListener = Rc::new(move |hovered, window, cx| {
                let hovered = *hovered;
                interaction.update(cx, |state, cx| {
                    if state.hovered != hovered {
                        state.hovered = hovered;
                        cx.notify();
                    }
                });
                window.refresh();
                if let Some(on_hover) = &on_hover {
                    on_hover(&hovered, window, cx);
                }
            });
            // Keyboard focus opens the tooltip at once; it closes on blur.
            let focus = crate::tooltip::TooltipFocus {
                focused: is_focused,
                from_keyboard: window.last_input_was_keyboard(),
            };
            if let Some(builder) = self.tooltip_builder {
                this.managed_tooltip_with_focus(
                    tooltip_placement,
                    tooltip_show_delay,
                    Some(hover),
                    focus,
                    move |window, cx| builder(window, cx),
                )
            } else if let Some((tooltip, action)) = self.tooltip {
                this.managed_tooltip_with_focus(
                    tooltip_placement,
                    tooltip_show_delay,
                    Some(hover),
                    focus,
                    move |window, cx| {
                        Tooltip::new(tooltip.clone())
                            .when_some(action.clone(), |this, (action, context)| {
                                this.action(
                                    action.boxed_clone().as_ref(),
                                    context.as_ref().map(|c| c.as_ref()),
                                )
                            })
                            .build(window, cx)
                    },
                )
            } else {
                this.on_hover(move |hovered, window, cx| hover(hovered, window, cx))
            }
        })
        .when(is_focused && self.focus_ring_enabled, |this| {
            focus_style(this, focus_line, self.focus_ring_color, window, cx)
        })
    }
}
