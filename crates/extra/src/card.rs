// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Card: a self-contained surface with a header, content and a footer.
//!
//! A card with an [`Card::on_click`] handler is one click target: the whole
//! surface responds to the pointer, takes keyboard focus and draws its focus
//! ring around itself. Buttons placed inside stay separate targets.

use std::rc::Rc;

use isonomic_ui::TestSupportExt as _;
use isonomic_ui::base::Button as Pressable;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::{
    ActiveTheme as _, Disableable, Selectable, StyledExt as _, ThemeStyled as _, h_flex, v_flex,
};
use isonomic_ui::{
    AnyElement, App, BoxShadow, ClickEvent, ElementId, Hsla, InteractiveElement as _, IntoElement,
    ParentElement, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Toggled, Window, div, prelude::FluentBuilder as _,
};

use crate::common::{lifted_shadow, resting_shadow};

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A surface that groups one thing: its name, a line about it, content and actions.
#[derive(IntoElement)]
pub struct Card {
    id: ElementId,
    style: StyleRefinement,
    header: Option<CardHeader>,
    children: Vec<AnyElement>,
    footer: Option<CardFooter>,
    selected: Option<bool>,
    disabled: bool,
    on_click: Option<ClickHandler>,
    accessibility_label: Option<SharedString>,
    role: Option<Role>,
}

impl Card {
    /// Create a card.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            header: None,
            children: Vec::new(),
            footer: None,
            selected: None,
            disabled: false,
            on_click: None,
            accessibility_label: None,
            role: None,
        }
    }

    /// Set the header.
    pub fn header(mut self, header: CardHeader) -> Self {
        self.header = Some(header);
        self
    }

    /// Set the footer, the last row of the card.
    pub fn footer(mut self, footer: CardFooter) -> Self {
        self.footer = Some(footer);
        self
    }

    /// Make the whole card one click target.
    ///
    /// The card lifts under the pointer, is reachable with Tab and activates on
    /// Enter or Space. Buttons inside the card keep their own clicks.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// What a screen reader calls a card that is not clickable, such as
    /// `Role::ListItem` for a row of a list; it is announced by its
    /// [`accessibility_label`](Self::accessibility_label) or its title. A
    /// clickable card is a button, whatever this says.
    pub fn role(mut self, role: Role) -> Self {
        self.role = Some(role);
        self
    }

    /// Set the name a screen reader announces for a clickable card. The
    /// header's text title by default.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }
}

impl ParentElement for Card {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for Card {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl Selectable for Card {
    /// Show the pick with a gray fill. Setting either value on a clickable
    /// card also exposes a pressed button state.
    fn selected(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }

    fn is_selected(&self) -> bool {
        self.selected.unwrap_or_default()
    }
}

impl Disableable for Card {
    fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// Paint the card's surface on any element.
fn surface<E: Styled>(
    element: E,
    fill: Hsla,
    ink: Hsla,
    radius: Pixels,
    shadow: Vec<BoxShadow>,
) -> E {
    element
        .relative()
        .flex()
        .flex_col()
        .items_stretch()
        .justify_start()
        .gap_3()
        .p_4()
        .min_w_0()
        .rounded(radius)
        .bg(fill)
        .text_color(ink)
        .text_body()
        .shadow(shadow)
}

impl RenderOnce for Card {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let ink = theme.foreground;
        let radius = theme.radius_lg;
        // A chosen card sinks into a quiet gray fill, keeping its hairline
        // edge, so the choice reads without a ring or a mark. The gray is
        // laid on the page colour so the card's shadow cannot show through.
        let selected = self.is_selected();
        let fill = if selected {
            theme.background.blend(theme.secondary)
        } else {
            theme.background
        };
        let resting = resting_shadow(cx);
        let lifted = lifted_shadow(cx);
        let name = self
            .accessibility_label
            .or_else(|| self.header.as_ref().and_then(|header| header.name.clone()));

        let content = (!self.children.is_empty())
            .then(|| div().min_w_0().children(self.children).into_any_element());
        let parts = self
            .header
            .map(|header| div().min_w_0().child(header).into_any_element())
            .into_iter()
            .chain(content)
            .chain(self.footer.map(IntoElement::into_any_element));

        // Tests find a card by `card-` and its id.
        let selector = format!("card-{}", self.id);
        let Some(on_click) = self.on_click else {
            let plain = surface(div().id(self.id), fill, ink, radius, resting)
                .debug_selector(move || selector)
                .children(parts)
                .refine_style(&self.style);
            return match self.role {
                Some(role) => plain
                    .test_support()
                    .role(role)
                    .when_some(name, |this, label| this.aria_label(label))
                    .into_any_element(),
                None => plain.into_any_element(),
            };
        };

        let focus_handle = window
            .use_keyed_state((self.id.clone(), "focus"), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let is_focused = focus_handle.is_focused(window);
        let can_lift = !selected && !self.disabled;
        let (lift, lift_hover) = isonomic_ui::component::look::tracked_hover(
            (self.id.clone(), "lift"),
            can_lift,
            window,
            cx,
        );
        let resting = isonomic_ui::component::look::mix_shadows(&resting, &lifted, lift);

        surface(
            Pressable::new(self.id).track_focus(&focus_handle),
            fill,
            ink,
            radius,
            resting,
        )
        .debug_selector(move || selector)
        .disabled(self.disabled)
        .selected(selected)
        .when_some(self.selected, |this, pressed| {
            this.aria_toggled(if pressed {
                Toggled::True
            } else {
                Toggled::False
            })
        })
        .when_some(name, |this, label| this.accessibility_label(label))
        .on_click(move |event, window, cx| on_click(event, window, cx))
        .when(self.disabled, |this| this.opacity(0.5))
        .on_hover(lift_hover)
        // A chosen card does not lift, so it darkens a little under the
        // pointer instead and a little more while held.
        .when(!self.disabled, |this| {
            let (hover, held) = isonomic_ui::component::press_fills(fill, cx);
            if selected {
                this.hover(move |style| style.bg(hover))
                    .active(move |style| style.bg(held))
            } else {
                // A card that lifts on hover sinks back and darkens while held.
                this.active(move |style| style.bg(hover))
            }
        })
        .when(is_focused, |this| this.focus_ring_style(window, cx))
        .children(parts)
        .refine_style(&self.style)
        .into_any_element()
    }
}

/// The top of a card: a small mark, the title with a quiet line under it, and an action.
#[derive(IntoElement, Default)]
pub struct CardHeader {
    icon: Option<AnyElement>,
    title: Option<AnyElement>,
    name: Option<SharedString>,
    description: Option<AnyElement>,
    action: Option<AnyElement>,
    children: Vec<AnyElement>,
}

impl CardHeader {
    /// Create an empty header.
    pub fn new() -> Self {
        Self::default()
    }

    /// Something small at the start: an icon, a logo or a tile holding one.
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    /// The title. A clickable card is announced by it.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        let title = title.into();
        self.name = Some(title.clone());
        self.title = Some(title.into_any_element());
        self
    }

    /// A title made of more than text. Give a clickable card its
    /// [`Card::accessibility_label`] then.
    pub fn title_element(mut self, title: impl IntoElement) -> Self {
        self.title = Some(title.into_any_element());
        self
    }

    /// A quiet line or two under the title.
    pub fn description(mut self, description: impl IntoElement) -> Self {
        self.description = Some(description.into_any_element());
        self
    }

    /// Something at the end of the title line: an icon button, a menu, a badge.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }
}

impl ParentElement for CardHeader {
    /// Anything more under the title and description, such as a row of tags.
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for CardHeader {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let ink = cx.theme().foreground;
        let quiet = cx.theme().muted_foreground;

        h_flex()
            .items_start()
            .gap_3()
            .min_w_0()
            .when_some(self.icon, |this, icon| {
                this.child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .min_w_5()
                        .min_h_5()
                        .text_color(quiet)
                        .child(icon),
                )
            })
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .when_some(self.title, |this, title| {
                        this.child(div().font_medium().text_color(ink).child(title))
                    })
                    .when_some(self.description, |this, description| {
                        this.child(div().text_body_large().text_color(quiet).child(description))
                    })
                    .children(self.children),
            )
            .when_some(self.action, |this, action| {
                // The action sits on the title's line, centered on it.
                this.child(h_flex().flex_none().h_5().gap_1().child(action))
            })
    }
}

/// The last row of a card: status or meta at the start, buttons at the end.
#[derive(IntoElement, Default)]
pub struct CardFooter {
    children: Vec<AnyElement>,
    trailing: Vec<AnyElement>,
}

impl CardFooter {
    /// Create an empty footer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add something to the end of the row, usually a button.
    pub fn end(mut self, element: impl IntoElement) -> Self {
        self.trailing.push(element.into_any_element());
        self
    }
}

impl ParentElement for CardFooter {
    /// Status or meta, shown at the start of the row in quiet text.
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for CardFooter {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        h_flex()
            .flex_wrap()
            .gap_2()
            .min_w_0()
            .min_h_7()
            .text_body()
            .text_color(cx.theme().muted_foreground)
            .children(self.children)
            .when(!self.trailing.is_empty(), |this| {
                this.child(h_flex().ml_auto().gap_2().children(self.trailing))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[isonomic_ui::test]
    fn only_selectable_cards_announce_a_pressed_state(cx: &mut isonomic_ui::TestAppContext) {
        use isonomic_ui::{
            Context, Render, px,
            test::{TestQueryExt as _, TestWindowExt as _},
        };

        struct Choice(bool);
        impl Render for Choice {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                v_flex()
                    .w(px(320.))
                    .child(
                        Card::new("choice")
                            .header(CardHeader::new().title("Review"))
                            .selected(self.0)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.0 = !this.0;
                                cx.notify();
                            })),
                    )
                    .child(
                        Card::new("action")
                            .header(CardHeader::new().title("Details"))
                            .on_click(|_, _, _| {}),
                    )
            }
        }

        cx.update(isonomic_ui::init);
        let (_, cx) = cx.add_window_view(|_, _| Choice(false));
        cx.update(|window, cx| {
            window.render_frame(cx);
            let choice = window.find_by_label("Review");
            assert_eq!(choice.role(), Some(Role::Button));
            assert_eq!(choice.checked(), Some(false));
            assert_eq!(choice.selected(), None);
            let action = window.find_by_label("Details");
            assert_eq!(action.role(), Some(Role::Button));
            assert_eq!(action.checked(), None);
            assert_eq!(action.selected(), None);

            window.focus_next(cx);
            window.render_frame(cx);
            assert_eq!(window.find_by_label("Review").focused(), Some(true));
            window.press("space", cx);
            assert_eq!(window.find_by_label("Review").checked(), Some(true));
            window.press("enter", cx);
            assert_eq!(window.find_by_label("Review").checked(), Some(false));
            window.click("choice", cx);
            assert_eq!(window.find_by_label("Review").checked(), Some(true));
            assert_eq!(window.find_by_label("Details").checked(), None);
        });
    }

    #[test]
    fn a_card_is_not_selected_until_asked() {
        assert!(!Card::new("card").is_selected());
        assert!(Card::new("card").selected(true).is_selected());
    }

    #[test]
    fn a_text_title_names_the_card() {
        assert_eq!(
            CardHeader::new().title("Invoice sync").name.as_deref(),
            Some("Invoice sync")
        );
        assert!(
            CardHeader::new()
                .title_element("Invoice sync")
                .name
                .is_none()
        );
    }

    #[test]
    fn a_card_without_a_handler_is_not_a_click_target() {
        assert!(Card::new("card").on_click.is_none());
        assert!(Card::new("card").on_click(|_, _, _| {}).on_click.is_some());
    }
}
