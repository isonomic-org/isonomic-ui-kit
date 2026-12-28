// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A model row shows its actions until it downloads; then the kit's bar,
//! the words and Cancel (when there is a handler) take their place, and the
//! bar is at least as wide as the theme's layout says.

use isonomic_ui::component::button::Button;
use isonomic_ui::component::{Sizable as _, Theme};
use isonomic_ui::{
    AppContext as _, Bounds, Context, ElementId, IntoElement, ParentElement as _, Point, Render,
    Role, Styled as _, TestAppContext, Window, WindowBounds, WindowOptions, div, px, size,
    test::TestWindowExt as _,
};
use isonomic_ui_extra::common::Tone;
use isonomic_ui_extra::model_row::ModelRow;

struct Rows;

impl Render for Rows {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(640.))
            .child(
                ModelRow::new("installed", "Tidewater 8B")
                    .details("Chat · 4.9 GB")
                    .state("Ready", Tone::Success)
                    .action(Button::new("installed-remove").label("Remove").small()),
            )
            .child(
                ModelRow::new("downloading", "Quill 3B")
                    .details("Writing · 2.1 GB")
                    .fit(true, None)
                    .download(1_050_000_000, Some(2_100_000_000))
                    .on_cancel(|_, _, _| {})
                    .action(
                        Button::new("downloading-download")
                            .label("Download")
                            .small(),
                    ),
            )
            .child(
                ModelRow::new("no-cancel", "Brook 1B")
                    .details("Speech · 600 MB")
                    .download(100_000_000, Some(600_000_000)),
            )
    }
}

fn part(row: &str, name: &str) -> ElementId {
    ElementId::NamedChild(ElementId::from(row.to_string()).into(), name.into())
}

#[isonomic_ui::test]
fn a_download_takes_the_place_of_the_actions(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    // An app that wants a wider bar says so once, on the theme.
    cx.update(|cx| Theme::update(cx, |theme| theme.layout.progress_min_width = px(200.)));
    let window = cx.update(|cx| {
        isonomic_ui::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: Point::default(),
                    size: size(px(800.), px(400.)),
                })),
                ..Default::default()
            },
            cx,
            |_, cx| cx.new(|_| Rows),
        )
        .expect("open test window")
        .0
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let installed = window.find("installed");
        assert_eq!(installed.role(), Some(Role::ListItem));
        assert_eq!(installed.label(), Some("Tidewater 8B"));
        assert!(window.try_find("installed-remove").is_some());
        assert!(window.try_find(part("installed", "progress")).is_none());

        assert!(window.try_find("downloading-download").is_none());
        let bar = window.find(part("downloading", "progress"));
        assert_eq!(bar.role(), Some(Role::ProgressIndicator));
        assert!(bar.bounds().size.width >= px(200.));
        assert!(window.try_find(part("downloading", "cancel")).is_some());

        // Without a handler Cancel would do nothing, so there is none.
        assert!(window.try_find(part("no-cancel", "progress")).is_some());
        assert!(window.try_find(part("no-cancel", "cancel")).is_none());
    })
    .unwrap();
}
