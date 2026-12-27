// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a text view opens on its own when the app has not said otherwise.

use gpui::{
    AppContext as _, Context, Entity, IntoElement, Modifiers, ParentElement as _, Render,
    Styled as _, TestAppContext, VisualTestContext, Window, div, point, px,
};

use super::{TextView, TextViewState, text_view::is_web_or_mail_link};

struct Root {
    text_view: Entity<TextViewState>,
    open_any_link: bool,
}

impl Render for Root {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let view = TextView::new(&self.text_view);
        let view = if self.open_any_link {
            view.open_any_link()
        } else {
            view
        };
        div().w(px(160.)).child(div().h(px(24.)).child(view))
    }
}

/// Clicks the start of the one-link document `text` and returns what the
/// app was asked to open.
fn click_link(text: &str, open_any_link: bool, cx: &mut TestAppContext) -> Option<String> {
    cx.update(crate::init);
    let text = text.to_string();
    let (_, cx) = cx.add_window_view(|_, cx| Root {
        text_view: cx.new(|cx| TextViewState::markdown(&text, cx)),
        open_any_link,
    });
    let cx: &mut VisualTestContext = cx;
    cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
    cx.opened_url()
}

#[gpui::test]
fn a_file_link_does_not_open_by_default(cx: &mut TestAppContext) {
    assert_eq!(click_link("[hosts](file:///etc/hosts)", false, cx), None);
}

#[gpui::test]
fn another_apps_link_does_not_open_by_default(cx: &mut TestAppContext) {
    assert_eq!(click_link("[join](zoommtg://join?id=1)", false, cx), None);
}

#[gpui::test]
fn a_mail_link_opens_by_default(cx: &mut TestAppContext) {
    assert_eq!(
        click_link("[write](mailto:a@example.com)", false, cx),
        Some("mailto:a@example.com".to_string())
    );
}

#[gpui::test]
fn open_any_link_opens_a_file_link(cx: &mut TestAppContext) {
    assert_eq!(
        click_link("[hosts](file:///etc/hosts)", true, cx),
        Some("file:///etc/hosts".to_string())
    );
}

#[test]
fn only_web_and_mail_links_are_safe_to_open() {
    for url in [
        "https://example.com",
        "HTTP://example.com",
        "mailto:a@example.com",
    ] {
        assert!(is_web_or_mail_link(url), "{url}");
    }
    for url in [
        "file:///etc/hosts",
        "javascript:alert(1)",
        "zoommtg://join",
        "/relative/path",
        "example.com",
        "",
    ] {
        assert!(!is_web_or_mail_link(url), "{url}");
    }
}
