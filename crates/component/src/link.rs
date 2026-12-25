// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::{
    AnyElement, ClickEvent, ElementId, InteractiveElement, IntoElement, MouseButton, ParentElement,
    RenderOnce, SharedString, StatefulInteractiveElement, StyleRefinement, Styled, div,
    prelude::FluentBuilder as _,
};
use isonomic_ui_base::{PressableExt as _, TestSupportExt as _};

use crate::{ActiveTheme as _, StyledExt, ThemeStyled as _};

/// When a [`Link`] draws its underline.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LinkUnderline {
    /// Underlined at rest and on hover. The default.
    #[default]
    Always,
    /// No underline at rest; the underline appears on hover and press.
    Hover,
}

/// A Link element like a `<a>` tag in HTML.
#[derive(IntoElement)]
pub struct Link {
    id: ElementId,
    style: StyleRefinement,
    href: Option<SharedString>,
    disabled: bool,
    underline: LinkUnderline,
    tab_stop: bool,
    on_click: Option<Box<dyn Fn(&ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static>>,
    children: Vec<AnyElement>,
}

impl Link {
    /// Create a new Link element.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            href: None,
            on_click: None,
            disabled: false,
            underline: LinkUnderline::Always,
            tab_stop: true,
            children: Vec::new(),
        }
    }

    /// Set the href of the link.
    pub fn href(mut self, href: impl Into<SharedString>) -> Self {
        self.href = Some(href.into());
        self
    }

    /// Set the click handler of the link.
    ///
    /// If this set, the handler will be called when the link is clicked.
    /// Otherwise, the link will only open the href if set.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }

    /// Sets when the underline shows. The default is [`LinkUnderline::Always`];
    /// [`LinkUnderline::Hover`] suits a "Learn more" link set in running text
    /// whose colour already marks it.
    pub fn underline(mut self, underline: LinkUnderline) -> Self {
        self.underline = underline;
        self
    }

    /// Whether Tab stops on the link, default true. A disabled link is never
    /// a stop. Turn it off only where another control already offers the
    /// same action from the keyboard.
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }

    /// Set the disabled state, default false.
    ///
    /// A disabled link is drawn at 40% opacity with no hover, shows the arrow
    /// cursor and is inert: a press neither opens its `href` nor calls its
    /// handler.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl Styled for Link {
    fn style(&mut self) -> &mut gpui::StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for Link {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui::AnyElement>) {
        self.children.extend(elements)
    }
}

impl RenderOnce for Link {
    fn render(self, window: &mut gpui::Window, cx: &mut gpui::App) -> impl IntoElement {
        let href = self.href.clone();
        let on_click = self.on_click;
        let disabled = self.disabled;
        // Tab reaches a link like any other control, and Enter or Space on it
        // clicks it, so a page that is only a link away can be got to without
        // a pointer.
        let focus_handle = window
            .use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone()
            .tab_stop(self.tab_stop && !disabled);
        let is_focused = focus_handle.is_focused(window);

        div()
            .id(self.id)
            .test_support()
            .track_focus(&focus_handle)
            .tab_stop(self.tab_stop && !disabled)
            .role(gpui::Role::Link)
            .text_color(cx.theme().link)
            .when(self.underline == LinkUnderline::Always, |this| {
                this.text_decoration_1()
                    .text_decoration_color(cx.theme().link.opacity(0.5))
            })
            .when(self.disabled, |this| this.opacity(0.4))
            .when(!self.disabled, |this| {
                this.hover(|this| {
                    this.text_color(cx.theme().link.opacity(0.8))
                        .text_decoration_1()
                        .text_decoration_color(cx.theme().link)
                })
                .active(|this| {
                    this.text_color(cx.theme().link.opacity(0.6))
                        .text_decoration_1()
                        .text_decoration_color(cx.theme().link)
                })
            })
            .pressable(!self.disabled)
            .rounded(cx.theme().radius * 0.5)
            .when(is_focused && !disabled, |this| {
                this.focus_ring_style(window, cx)
            })
            .refine_style(&self.style)
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            })
            .on_click({
                move |e, window, cx| {
                    if disabled {
                        return;
                    }
                    if let Some(href) = &href {
                        cx.open_url(&href.clone());
                    }
                    if let Some(on_click) = &on_click {
                        on_click(e, window, cx);
                    }
                }
            })
            .children(self.children)
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use gpui::{Context, Modifiers, Render, TestAppContext, div, point, px};

    use super::*;

    struct LinkHarness {
        disabled: bool,
        clicks: Rc<Cell<usize>>,
    }

    impl Render for LinkHarness {
        fn render(&mut self, _: &mut gpui::Window, _: &mut Context<Self>) -> impl IntoElement {
            let clicks = self.clicks.clone();
            Link::new("legacy-link")
                .href("https://example.com")
                .disabled(self.disabled)
                .size(px(100.))
                .child(
                    div()
                        .debug_selector(|| "legacy-link-child".into())
                        .child("Visible link"),
                )
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
        }
    }

    #[gpui::test]
    fn legacy_link_prepaints_children(cx: &mut TestAppContext) {
        let (cx, _) = harness(cx, false);
        let bounds = cx
            .debug_bounds("legacy-link-child")
            .expect("legacy Link child must participate in layout and prepaint");

        assert!(bounds.size.width > px(0.));
        assert!(bounds.size.height > px(0.));
    }

    fn harness(
        cx: &mut TestAppContext,
        disabled: bool,
    ) -> (&mut gpui::VisualTestContext, Rc<Cell<usize>>) {
        cx.update(crate::init);
        let clicks = Rc::new(Cell::new(0));
        let (_, cx) = cx.add_window_view({
            let clicks = clicks.clone();
            move |_, _| LinkHarness { disabled, clicks }
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        (cx, clicks)
    }

    #[gpui::test]
    fn legacy_link_preserves_pointer_open_and_callback(cx: &mut TestAppContext) {
        let (cx, clicks) = harness(cx, false);
        cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());

        assert_eq!(cx.opened_url().as_deref(), Some("https://example.com"));
        assert_eq!(clicks.get(), 1);
    }

    #[gpui::test]
    fn disabled_link_is_inert(cx: &mut TestAppContext) {
        let (cx, clicks) = harness(cx, true);
        cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());

        assert_eq!(cx.opened_url(), None);
        assert_eq!(clicks.get(), 0);
    }

    /// A key press as the platform sends it: down, then up. A keyboard click
    /// fires on the release.
    fn press_enter_and_space(cx: &mut gpui::VisualTestContext) {
        for key in ["enter", "space"] {
            let keystroke = gpui::Keystroke::parse(key).unwrap();
            cx.simulate_event(gpui::KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            });
            cx.simulate_event(gpui::KeyUpEvent { keystroke });
        }
    }

    #[gpui::test]
    fn unfocused_link_ignores_keys(cx: &mut TestAppContext) {
        let (cx, clicks) = harness(cx, false);
        press_enter_and_space(cx);

        assert_eq!(cx.opened_url(), None);
        assert_eq!(clicks.get(), 0);
    }

    #[gpui::test]
    fn tab_focuses_a_link_and_enter_and_space_press_it(cx: &mut TestAppContext) {
        let (cx, clicks) = harness(cx, false);
        cx.update(|window, cx| window.focus_next(cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(
            cx.update(|window, cx| window.focused(cx).is_some()),
            "Tab focuses the link"
        );
        press_enter_and_space(cx);

        assert_eq!(cx.opened_url().as_deref(), Some("https://example.com"));
        assert_eq!(clicks.get(), 2);
    }

    #[gpui::test]
    fn tab_skips_a_disabled_link(cx: &mut TestAppContext) {
        let (cx, clicks) = harness(cx, true);
        cx.update(|window, cx| window.focus_next(cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        press_enter_and_space(cx);

        assert_eq!(cx.opened_url(), None);
        assert_eq!(clicks.get(), 0);
        assert!(cx.update(|window, cx| window.focused(cx).is_none()));
    }
}
