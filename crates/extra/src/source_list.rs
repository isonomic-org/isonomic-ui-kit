// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A list of up to eight sources, independent of the answer they support.
//! Opening one reports its zero-based index. The host owns navigation.

use std::rc::Rc;

use isonomic_ui::base::Button;
use isonomic_ui::component::{
    ActiveTheme as _, PressTintExt as _, StyledExt as _, TextRole as _, ThemeStyled as _, h_flex,
    v_flex,
};
use isonomic_ui::{
    App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    SharedString, StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _,
};

/// One source. The title and site are always present.
#[derive(Clone)]
pub struct Source {
    title: SharedString,
    site: SharedString,
    url: Option<SharedString>,
    snippet: Option<SharedString>,
    date: Option<SharedString>,
}

impl Source {
    /// The page title and the name of its publisher.
    pub fn new(title: impl Into<SharedString>, site: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            site: site.into(),
            url: None,
            snippet: None,
            date: None,
        }
    }

    /// Show an address as text. The card never follows the address itself.
    pub fn url(mut self, url: impl Into<SharedString>) -> Self {
        self.url = Some(url.into());
        self
    }

    /// Show an excerpt below the title.
    pub fn snippet(mut self, snippet: impl Into<SharedString>) -> Self {
        self.snippet = Some(snippet.into());
        self
    }

    /// Show the date as written by the caller.
    pub fn date(mut self, date: impl Into<SharedString>) -> Self {
        self.date = Some(date.into());
        self
    }

    fn label(&self) -> String {
        let mut words = format!("{}, {}", self.title, self.site);
        for part in [&self.date, &self.snippet, &self.url].into_iter().flatten() {
            words.push_str(", ");
            words.push_str(part);
        }
        words
    }
}

type OpenSource = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// A vertical list of source cards. An empty list takes no height.
#[derive(IntoElement)]
pub struct SourceList {
    id: ElementId,
    sources: Vec<Source>,
    on_open: Option<OpenSource>,
    style: StyleRefinement,
}

impl SourceList {
    /// Create a list with a stable identity.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            sources: Vec::new(),
            on_open: None,
            style: StyleRefinement::default(),
        }
    }

    /// Add a card, keeping the first eight in order.
    pub fn source(mut self, source: Source) -> Self {
        if self.sources.len() < 8 {
            self.sources.push(source);
        }
        self
    }

    /// Called on click, Enter or Space, with the index in the supplied list.
    pub fn on_open(mut self, open: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_open = Some(Rc::new(open));
        self
    }
}

impl Styled for SourceList {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for SourceList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let cards = self.sources.into_iter().enumerate().map(|(ix, source)| {
            let id = ElementId::NamedChild(self.id.clone().into(), format!("source-{ix}").into());
            let focus = window
                .use_keyed_state((id.clone(), "focus"), cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone();
            let theme = cx.theme();
            let open = self.on_open.clone();
            Button::new(id)
                .accessibility_label(source.label())
                .track_focus(&focus)
                .on_click(move |_, window, cx| {
                    if let Some(open) = &open {
                        open(ix, window, cx);
                    }
                })
                .w_full()
                .min_w_0()
                .flex_col()
                .items_stretch()
                .gap_1()
                .px_3()
                .py_2()
                .rounded(theme.radius_lg)
                .border_1()
                .border_color(theme.border)
                .bg(theme.background)
                .text_color(theme.foreground)
                .hover(|style| style.border_color(theme.ring))
                .press_tint(cx)
                .when(focus.is_focused(window), |this| {
                    this.focus_ring_style(window, cx)
                })
                .child(
                    h_flex()
                        .gap_2()
                        .text_caption()
                        .text_color(theme.muted_foreground)
                        .child(div().flex_1().min_w_0().truncate().child(source.site))
                        .when_some(source.date, |this, date| {
                            this.child(div().truncate().child(date))
                        }),
                )
                .child(div().text_label().truncate().child(source.title))
                .when_some(source.snippet, |this, snippet| {
                    this.child(
                        div()
                            .text_body()
                            .line_clamp(2)
                            .text_ellipsis()
                            .child(snippet),
                    )
                })
                .when_some(source.url, |this, url| {
                    this.child(
                        div()
                            .text_caption()
                            .text_color(theme.muted_foreground)
                            .truncate()
                            .child(url),
                    )
                })
        });
        v_flex()
            .id(self.id.clone())
            .w_full()
            .min_w_0()
            .gap_2()
            .children(cards)
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use isonomic_ui::{
        AppContext as _, Context, Render, Role, TestAppContext,
        test::{TestQueryExt as _, TestWindowExt as _},
    };
    use std::cell::RefCell;

    fn sample(ix: usize) -> Source {
        Source::new(format!("{} {ix}", "Long title ".repeat(10)), "Museum")
            .date("2026")
            .snippet("Full excerpt ".repeat(12))
            .url("https://example.org/")
    }

    struct Sources(usize, Rc<RefCell<Vec<usize>>>);

    impl Render for Sources {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let events = self.1.clone();
            (0..self.0)
                .fold(SourceList::new("sources"), |list, ix| {
                    list.source(sample(ix))
                })
                .w(isonomic_ui::px(260.))
                .on_open(move |ix, _, _| events.borrow_mut().push(ix))
        }
    }

    #[isonomic_ui::test]
    fn each_card_has_its_full_name_and_reports_its_index(cx: &mut TestAppContext) {
        cx.update(isonomic_ui::init);
        for count in [1, 3, 8, 9] {
            let events = Rc::new(RefCell::new(Vec::new()));
            let (handle, _) = cx.update(|cx| {
                isonomic_ui::open_window(Default::default(), cx, |_, cx| {
                    cx.new(|_| Sources(count, events.clone()))
                })
                .unwrap()
            });
            cx.run_until_parked();
            cx.update_window(handle, |_, window, cx| {
                window.render_frame(cx);
                assert_eq!(window.find_all_by_role(Role::Button).len(), count.min(8));
                assert!(events.borrow().is_empty());
                let words = sample(0).label();
                assert!(words.contains(&"Full excerpt ".repeat(12)));
                assert_eq!(window.find_by_label(&words).role(), Some(Role::Button));
                window.focus_next(cx);
            })
            .unwrap();
            for ix in 0..count.min(3) {
                cx.run_until_parked();
                cx.update_window(handle, |_, window, cx| {
                    window.render_frame(cx);
                    assert_eq!(
                        window.find_by_label(&sample(ix).label()).focused(),
                        Some(true)
                    );
                    window.press(if ix % 2 == 0 { "enter" } else { "space" }, cx);
                    window.press("tab", cx);
                })
                .unwrap();
            }
            cx.run_until_parked();
            assert_eq!(*events.borrow(), (0..count.min(3)).collect::<Vec<_>>());
        }
    }
}
