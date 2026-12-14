// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Presence dots that share a colour still read apart, and a tool call card
//! is one card: a line with a small state mark, and its detail under a
//! hairline, in a headless window.

use isonomic_ui::{
    Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, Window, div, px,
};
use isonomic_ui_extra::{
    identity_avatar::{Identity, IdentityAvatar, Presence},
    tool_call_card::{ToolCallCard, ToolCallStatus},
};

struct Dot(Presence);

impl Render for Dot {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .p_4()
            .child(IdentityAvatar::new("who", Identity::person("Maya").presence(self.0)).size(32.))
    }
}

#[isonomic_ui::test]
fn do_not_disturb_shows_a_bar_and_busy_does_not(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (_, dnd) = cx.add_window_view(|_, _| Dot(Presence::DoNotDisturb));
    dnd.update(|window, cx| window.draw(cx).clear(cx));
    let bar = dnd
        .debug_bounds("presence-bar")
        .expect("a bar on do not disturb");
    assert!(bar.size.width > bar.size.height, "{bar:?}");

    let (_, busy) = cx.add_window_view(|_, _| Dot(Presence::Busy));
    busy.update(|window, cx| window.draw(cx).clear(cx));
    assert!(busy.debug_bounds("presence-bar").is_none());
}

struct Card;

impl Render for Card {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(480.)).child(
            ToolCallCard::new("read", "read_file", ToolCallStatus::Success)
                .summary("contracts/terms.md")
                .default_open(true)
                .result("{\"ok\":true}"),
        )
    }
}

#[isonomic_ui::test]
fn a_tool_call_is_one_card_with_a_small_mark(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (_, cx) = cx.add_window_view(|_, _| Card);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let card = cx.debug_bounds("tool-call-card").expect("the card");
    let head = cx.debug_bounds("tool-call-head").expect("the line");
    let mark = cx.debug_bounds("tool-call-mark").expect("the mark");
    let content = cx.debug_bounds("tool-call-content").expect("the detail");

    // The state mark is a bare 16px glyph, 10px in from the line's edge.
    assert_eq!(mark.size.width, px(16.), "{mark:?}");
    assert_eq!(mark.size.height, px(16.), "{mark:?}");
    assert_eq!(mark.left() - head.left(), px(10.), "{mark:?} {head:?}");
    // One 20px line with 8px above and below.
    assert_eq!(head.size.height, px(36.), "{head:?}");
    // The detail continues the same card under the line, edge to edge
    // inside the card's 4px padding.
    assert!(content.top() >= head.bottom(), "{content:?} {head:?}");
    assert_eq!(content.left(), head.left(), "{content:?} {head:?}");
    assert_eq!(head.left() - card.left(), px(4.), "{head:?} {card:?}");
    assert!(content.bottom() <= card.bottom(), "{content:?} {card:?}");
}

struct Code(isonomic_ui::Entity<isonomic_ui::component::input::OtpState>);

impl Render for Code {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .p_4()
            .child(isonomic_ui::component::input::OtpInput::new(&self.0).groups(3))
    }
}

#[isonomic_ui::test]
fn code_groups_are_split_by_a_dash(cx: &mut TestAppContext) {
    use isonomic_ui::AppContext as _;
    cx.update(isonomic_ui::init);
    let (_, cx) = cx.add_window_view(|window, cx| {
        Code(cx.new(|cx| isonomic_ui::component::input::OtpState::new(6, window, cx)))
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    // A dash before every group but the first.
    assert!(cx.debug_bounds("otp-dash-0").is_none());
    for name in ["otp-dash-1", "otp-dash-2"] {
        let dash = cx.debug_bounds(name).expect(name);
        assert_eq!(dash.size.width, px(8.), "{dash:?}");
        assert_eq!(dash.size.height, px(1.), "{dash:?}");
    }
    assert!(cx.debug_bounds("otp-dash-3").is_none());
}
