use super::*;

impl NotificationType {
    pub(super) fn icon(&self, cx: &App) -> Icon {
        match self {
            Self::Info => Icon::new(IconName::Info).text_color(cx.theme().info),
            Self::Success => Icon::new(IconName::CircleCheck).text_color(cx.theme().success),
            Self::Warning => Icon::new(IconName::TriangleAlert).text_color(cx.theme().warning),
            Self::Error => Icon::new(IconName::CircleX).text_color(cx.theme().danger),
        }
    }
}

impl Notification {
    /// Set the icon of the notification.
    ///
    /// If icon is None, the notification will use the default icon of the type.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }
}
impl FluentBuilder for Notification {}
impl Styled for Notification {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl Render for Notification {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = self
            .content_builder
            .clone()
            .map(|builder| builder(self, window, cx));
        let action = self
            .action_builder
            .clone()
            .map(|builder| builder(self, window, cx).small().me(rems(0.875), cx));

        let transition_status = self.transition_status;
        let closing = transition_status == ToastTransitionStatus::Ending;
        let icon = match self.type_ {
            None => self.icon.clone(),
            Some(type_) => Some(type_.icon(cx)),
        };
        let has_icon = icon.is_some();
        let placement = self.placement.unwrap_or(cx.theme().notification.placement);
        let dark = cx.theme().mode.is_dark();

        let text = |s: &SharedString| !s.trim().is_empty();
        let title = self.title.as_ref().filter(|s| text(s));
        let message = self.message.as_ref().filter(|s| text(s));
        let name: Option<SharedString> = match (title, message) {
            (Some(title), Some(message)) if title != message => {
                Some(format!("{title}: {message}").into())
            }
            (Some(text), _) | (_, Some(text)) => Some(text.clone()),
            (None, None) => None,
        };

        BaseToast::new("notification")
            .when_some(name, |toast, name| toast.aria_label(name))
            .transition_status(transition_status)
            .h_flex()
            .flex_row_dir(cx)
            .group("")
            .occlude()
            .debug_selector(|| "notification-card".into())
            .relative()
            .w_full()
            .bg(cx.theme().tokens.popover)
            .rounded(if cx.theme().radius_lg > px(0.) {
                cx.theme().radius_lg + px(2.)
            } else {
                px(0.)
            })
            .shadow(toast_shadow(1., cx.theme().mode.is_dark()))
            .py_3()
            .ps(px(12.), cx)
            .pe(px(14.), cx)
            .gap_2()
            .refine_style(&self.style)
            .when_some(icon, |this, icon| {
                this.child(
                    div()
                        .absolute()
                        // On the title's 20px line, 12px in from the edge.
                        .top(px(14.))
                        .inset_s(px(12.), cx)
                        .child(icon),
                )
            })
            .child(
                v_flex()
                    .flex_1()
                    .overflow_hidden()
                    // The icon's 16px and an 8px gap.
                    .when(has_icon, |this| this.ps(px(24.), cx))
                    .when_some(self.title.clone(), |this, title| {
                        this.child(div().text_label().child(title))
                    })
                    .when_some(self.message.clone(), |this, message| {
                        this.child(
                            div()
                                .text_body()
                                .text_color(crate::look::ink::muted(cx))
                                .child(message),
                        )
                    })
                    .when_some(content, |this, content| this.child(content)),
            )
            .when_some(action, |this, action| this.child(action))
            .child(
                div()
                    .absolute()
                    .top_1()
                    .inset_e(rems(0.25), cx)
                    .invisible()
                    .group_hover("", |this| this.visible())
                    .child(
                        Button::new("close")
                            .icon(IconName::Close)
                            .accessibility_label("Close")
                            .ghost()
                            .xsmall()
                            .on_click(cx.listener(|this, _, window, cx| {
                                cx.stop_propagation();
                                this.dismiss(window, cx);
                            })),
                    ),
            )
            .when_some(self.on_click.clone(), |this, on_click| {
                this.pressable(true)
                    .on_click(cx.listener(move |view, event, window, cx| {
                        view.dismiss(window, cx);
                        on_click(event, window, cx);
                    }))
            })
            .on_aux_click(cx.listener(move |view, event: &ClickEvent, window, cx| {
                if event.is_middle_click() {
                    view.dismiss(window, cx);
                }
            }))
            .with_animation(
                ElementId::NamedInteger("slide-down".into(), closing as u64),
                Animation::new(if closing {
                    NOTIFICATION_EXIT_DURATION
                } else {
                    NOTIFICATION_TRANSITION_DURATION
                })
                .with_easing(cubic_bezier(0.25, 0.1, 0.25, 1.)),
                move |this, delta| {
                    if closing {
                        let opacity = 1. - delta;
                        let that = this
                            .opacity(opacity)
                            .shadow(toast_shadow(opacity.powi(3), dark));
                        let y_offset = match placement {
                            Anchor::TopLeft | Anchor::TopRight | Anchor::TopCenter => {
                                -delta * NOTIFICATION_TOP_TRANSITION_OFFSET
                            }
                            Anchor::BottomLeft | Anchor::BottomRight | Anchor::BottomCenter => {
                                delta * NOTIFICATION_TRANSITION_OFFSET
                            }
                            _ => px(0.),
                        };
                        that.top(y_offset)
                    } else {
                        let y_offset = match placement {
                            Anchor::TopLeft | Anchor::TopRight | Anchor::TopCenter => {
                                -NOTIFICATION_TOP_TRANSITION_OFFSET
                                    + delta * NOTIFICATION_TOP_TRANSITION_OFFSET
                            }
                            Anchor::BottomLeft | Anchor::BottomRight | Anchor::BottomCenter => {
                                NOTIFICATION_TRANSITION_OFFSET
                                    - delta * NOTIFICATION_TRANSITION_OFFSET
                            }
                            _ => px(0.),
                        };
                        let opacity = delta;
                        // GPUI paints a drop shadow *under* the card and has no
                        // group compositing, so a card that is still translucent
                        // does not hide its own shadow and it shows through as a
                        // dark slab. Ramping the ink by the cube of the fade
                        // keeps it out of sight until the card can cover it —
                        // where this used to drop the shadow outright past a
                        // threshold, which popped.
                        this.top(px(0.) + y_offset)
                            .opacity(opacity)
                            .shadow(toast_shadow(opacity.powi(3), dark))
                    }
                },
            )
    }
}

impl Render for NotificationList {
    fn render(
        &mut self,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) -> impl IntoElement {
        let size = window.fully_visible_bounds().size;
        let settings = &cx.theme().notification;
        let (placement, margins, width) =
            (settings.placement, settings.margins.clone(), settings.width);

        let groups = self.grouped(cx);
        self.stacks
            .retain(|(anchor, _)| groups.iter().any(|(a, _, _)| a == anchor));

        let default_focus_handle = self.focus_handle.clone();
        let stacks = groups.into_iter().map(|(anchor, stack_id, items)| {
            let stack_ix = self
                .stacks
                .iter()
                .position(|(a, _)| *a == anchor)
                .unwrap_or_else(|| {
                    self.stacks.push((
                        anchor,
                        AnchorStack {
                            state: ToastStackState::default(),
                            focus_handle: if anchor == placement {
                                default_focus_handle.clone()
                            } else {
                                cx.focus_handle().tab_stop(true)
                            },
                        },
                    ));
                    self.stacks.len() - 1
                });
            let stack = &self.stacks[stack_ix].1;

            items
                .into_iter()
                .fold(
                    ToastStack::new(stack_id, stack.state.clone()),
                    |stack, (id, item)| stack.item(format!("{id:?}"), item),
                )
                .placement(anchor)
                .focus_handle(stack.focus_handle.clone())
                .v_flex()
                .w(width)
                .max_h(size.height)
                .absolute()
                .map(|this| match anchor {
                    Anchor::TopLeft => this.top(margins.top).left(margins.left),
                    Anchor::TopRight => this.top(margins.top).right(margins.right),
                    Anchor::TopCenter => this.top(margins.top).left(relative(0.5)).ml(-width / 2.),
                    Anchor::BottomLeft => this.bottom(margins.bottom).left(margins.left),
                    Anchor::BottomRight => this.bottom(margins.bottom).right(margins.right),
                    Anchor::BottomCenter => this
                        .bottom(margins.bottom)
                        .left(relative(0.5))
                        .ml(-width / 2.),
                    Anchor::LeftCenter => this.left(margins.left).top_0().bottom_0().my_auto(),
                    Anchor::RightCenter => this.right(margins.right).top_0().bottom_0().my_auto(),
                })
        });

        div().size_full().children(stacks)
    }
}
