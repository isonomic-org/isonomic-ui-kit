// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A chart is an image with a name and a description for a screen reader.
use crate::common;
use isonomic_ui::test::TestWindowExt;
use isonomic_ui::{Context, Role, TestAppContext, Window, div, prelude::*, px};
use isonomic_ui_component::chart::{AreaChart, BarChart, LineChart};

struct Charts;

impl Render for Charts {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let data = [("Jan", 1.), ("Feb", 2.)];
        let sized = || div().w(px(200.)).h(px(100.));
        div()
            .child(
                sized().child(
                    AreaChart::new(data)
                        .id("area")
                        .x(|d| d.0)
                        .y(|d| d.1)
                        .accessibility_label("Visitors")
                        .accessibility_description("Up from January"),
                ),
            )
            .child(
                sized().child(
                    BarChart::new(data)
                        .id("bar")
                        .band(|d| d.0)
                        .value(|d| d.1)
                        .accessibility_label("Sales")
                        .accessibility_description("Highest in February"),
                ),
            )
            .child(sized().child(LineChart::new(data).id("line").x(|d| d.0).y(|d| d.1)))
    }
}

#[isonomic_ui::test]
fn charts_are_named_images(cx: &mut TestAppContext) {
    cx.update(isonomic_ui_component::init);
    let (handle, _) = common::open_window(cx, None, |_, cx| cx.new(|_| Charts));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        for (id, label, description) in [
            ("area", "Visitors", Some("Up from January")),
            ("bar", "Sales", Some("Highest in February")),
            ("line", "Chart", None),
        ] {
            assert_eq!(window.find_all(id).len(), 1, "{id}");
            let chart = window.find(id);
            assert_eq!(chart.role(), Some(Role::Image), "{id}");
            assert_eq!(chart.label(), Some(label), "{id}");
            assert_eq!(chart.description(), description, "{id}");
            assert_eq!(chart.bounds().size.height, px(100.), "{id}");
        }
        window.render_frame(cx);
        for id in ["area", "bar", "line"] {
            assert_eq!(window.find(id).role(), Some(Role::Image), "{id}");
        }
    })
    .unwrap();
}
