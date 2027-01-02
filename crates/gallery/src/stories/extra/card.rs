// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the card.

use crate::Story;
use isonomic_ui::component::look::{
    corner,
    spacing::{CONTROL, SECTION},
};
use isonomic_ui::component::{
    ActiveTheme as _, IconName, Selectable as _, Sizable as _, TextRole as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    Window, div, px,
};
use isonomic_ui_extra::card::{Card, CardFooter, CardHeader};
use isonomic_ui_extra::common::pixel_mark;

const SUMMARY: &str = "Matches bank lines to open invoices";

const MODES: [(&str, &str); 2] = [
    ("Review first", "You approve every run"),
    ("Send for me", "Asks before payments"),
];

/// Shows a plain card with an action and a footer, and a pair of cards used as choices.
pub struct CardStory {
    more_focus: FocusHandle,
    open_focus: FocusHandle,
    mode: usize,
    opened: usize,
    last: SharedString,
}

impl CardStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self {
            more_focus: cx.focus_handle(),
            open_focus: cx.focus_handle(),
            mode: 0,
            opened: 0,
            last: "Nothing pressed yet".into(),
        })
    }

    fn stat(label: &'static str, value: &'static str, cx: &App) -> impl IntoElement {
        v_flex()
            .id(label)
            .role(Role::Label)
            .aria_value(format!("{label}: {value}"))
            .flex_1()
            .child(
                div()
                    .text_body()
                    .text_color(cx.theme().muted_foreground)
                    .child(label),
            )
            .child(div().text_size(px(15.)).line_height(px(20.)).child(value))
    }

    fn action(button: Button, focus: &FocusHandle, cx: &App) -> Button {
        button
            .track_focus(focus)
            .focus_ring_color(cx.theme().foreground)
    }

    /// The square mark at the start of the header.
    fn mark(cx: &App) -> impl IntoElement {
        div()
            .size_10()
            .flex()
            .items_center()
            .justify_center()
            .rounded(corner::container(cx))
            .bg(isonomic_ui::component::look::surface::inset_tray(0., cx))
            .child(pixel_mark(
                "card-mark".into(),
                "Invoice sync",
                cx.theme().chart_1,
                false,
                true,
                4.,
            ))
    }
}

impl Story for CardStory {
    fn title() -> &'static str {
        "Card"
    }

    fn description() -> &'static str {
        "A self-contained surface with a header, content and a footer."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for CardStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .w_full()
            .max_w(px(400.))
            .gap(SECTION)
            .child(
                Card::new("sync")
                    .inset(true)
                    .role(Role::Group)
                    .accessibility_description(SUMMARY)
                    .header(
                        CardHeader::new()
                            .icon(Self::mark(cx))
                            .title("Invoice sync")
                            .description(SUMMARY)
                            .action(
                                Self::action(
                                    Button::new("sync-more")
                                        .ghost()
                                        .small()
                                        .rounded(corner::md(cx))
                                        .icon(IconName::Ellipsis)
                                        .accessibility_label("More actions"),
                                    &self.more_focus,
                                    cx,
                                )
                                .on_click(cx.listener(
                                    |this, _, window, cx| {
                                        this.more_focus.focus(window, cx);
                                        this.last = "Asked for more actions".into();
                                        cx.notify();
                                    },
                                )),
                            ),
                    )
                    .child(
                        h_flex()
                            .items_start()
                            .child(Self::stat("Matched", "318", cx))
                            .child(Self::stat("Unmatched", "4", cx))
                            .child(Self::stat("Last run", "09:00", cx)),
                    )
                    .footer(
                        CardFooter::new().status(self.last.clone()).end(
                            Self::action(
                                Button::new("sync-open")
                                    .outline()
                                    .large()
                                    .rounded(corner::lg(cx))
                                    .accessibility_label("Open")
                                    .child(
                                        div()
                                            .min_w(px(35.))
                                            .text_center()
                                            .text_body_compact()
                                            .child("Open"),
                                    ),
                                &self.open_focus,
                                cx,
                            )
                            .on_click(cx.listener(
                                |this, _, window, cx| {
                                    this.open_focus.focus(window, cx);
                                    this.opened += 1;
                                    this.last = match this.opened {
                                        1 => "Opened once".into(),
                                        n => format!("Opened {n} times").into(),
                                    };
                                    cx.notify();
                                },
                            )),
                        ),
                    ),
            )
            .child(
                v_flex()
                    .gap(CONTROL)
                    .child(
                        div()
                            .text_size(px(11.))
                            .line_height(px(16.))
                            .text_color(cx.theme().muted_foreground)
                            .child("SENDING"),
                    )
                    .child(h_flex().items_stretch().gap(CONTROL).children(
                        MODES.iter().enumerate().map(|(ix, (title, text))| {
                            Card::new(("mode", ix))
                                .inset(true)
                                .flex_1()
                                .selected(self.mode == ix)
                                .accessibility_description(*text)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.mode = ix;
                                    cx.notify();
                                }))
                                .header(CardHeader::new().title(*title).description(*text))
                        }),
                    )),
            )
    }
}
