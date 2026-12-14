// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The date picker's trigger and the calendar's size, in a headless window.

#[cfg(feature = "gpui-fast")]
extern crate gpui_fast as gpui;

use gpui::{
    AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, Styled as _, TestAppContext, Window, div, px,
};
use isonomic_ui_component::{
    calendar::{Calendar, CalendarState},
    date_picker::{DatePicker, DatePickerState},
};

struct Pickers {
    date: Entity<DatePickerState>,
    calendar: Entity<CalendarState>,
}

impl Render for Pickers {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .p_4()
            .flex()
            .flex_col()
            .items_start()
            .gap_4()
            .child(div().w(px(240.)).child(DatePicker::new(&self.date)))
            .child(
                div()
                    .flex_none()
                    .debug_selector(|| "calendar-box".into())
                    .child(Calendar::new(&self.calendar)),
            )
    }
}

#[gpui::test]
fn a_date_trigger_leads_with_a_glyph_and_ends_with_a_chevron(cx: &mut TestAppContext) {
    cx.update(isonomic_ui_component::init);
    let (_, cx) = cx.add_window_view(|window, cx| Pickers {
        date: cx.new(|cx| DatePickerState::new(window, cx)),
        calendar: cx.new(|cx| CalendarState::new(window, cx)),
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let glyph = cx.debug_bounds("date-picker-glyph").expect("the glyph");
    let chevron = cx.debug_bounds("date-picker-chevron").expect("the chevron");
    assert_eq!(glyph.size.width, px(16.), "{glyph:?}");
    assert_eq!(chevron.size.width, px(14.), "{chevron:?}");
    assert!(glyph.right() < chevron.left(), "{glyph:?} {chevron:?}");
    assert_eq!(glyph.center().y, chevron.center().y);

    // Seven 32px cells inside 8px of padding.
    let calendar = cx.debug_bounds("calendar-box").expect("the calendar");
    assert_eq!(calendar.size.width, px(240.), "{calendar:?}");
}
