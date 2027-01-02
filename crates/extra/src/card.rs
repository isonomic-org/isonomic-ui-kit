// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Card: a self-contained surface with a header, content and a footer.
//!
//! A card with an [`Card::on_click`] handler is one click target: the whole
//! surface responds to the pointer, takes keyboard focus and draws its focus
//! ring around itself. Buttons placed inside stay separate targets.

use std::{rc::Rc, time::Duration};

use isonomic_ui::TestSupportExt as _;
use isonomic_ui::base::{Button as Pressable, LogicalStyledExt as _};
use isonomic_ui::component::look::spacing::{CHIP, CONTROL, PAIR, PANEL, ROW};
use isonomic_ui::component::{
    ActiveTheme as _, Colorize as _, Disableable, Selectable, StyledExt as _, ThemeStyled as _,
    h_flex, v_flex,
};
use isonomic_ui::component::{TextRole as _, look};
use isonomic_ui::{
    AnyElement, App, BoxShadow, ClickEvent, ElementId, Hsla, InteractiveElement as _, IntoElement,
    Length, ParentElement, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Toggled, Window, div, prelude::FluentBuilder as _, px,
};

use crate::common::{lifted_shadow, readable, resting_shadow};

const INSET_FADE: Duration = Duration::from_millis(160);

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
    inset: bool,
    disabled: bool,
    on_click: Option<ClickHandler>,
    accessibility_label: Option<SharedString>,
    accessibility_description: Option<SharedString>,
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
            inset: false,
            disabled: false,
            on_click: None,
            accessibility_label: None,
            accessibility_description: None,
            role: None,
        }
    }

    /// Place the header and content on an inner panel, with the footer in
    /// the surrounding tray. The standard card remains a single surface.
    pub fn inset(mut self, inset: bool) -> Self {
        self.inset = inset;
        self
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

    /// Describe the action or choice in addition to its accessible name.
    /// Use the plain text of a caption when the header contains rich elements.
    pub fn accessibility_description(mut self, description: impl Into<SharedString>) -> Self {
        self.accessibility_description = Some(description.into());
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

struct Frame {
    fill: Hsla,
    surface: Hsla,
    ink: Hsla,
    inset: bool,
    body: Vec<AnyElement>,
    footer: Option<CardFooter>,
}

impl Frame {
    fn mount<E: Styled + ParentElement>(self, element: E, shadow: Vec<BoxShadow>, cx: &App) -> E {
        let frame = element
            .relative()
            .flex()
            .flex_col()
            .items_stretch()
            .justify_start()
            .min_w_0()
            .bg(self.fill)
            .text_color(self.ink)
            .text_body();
        if !self.inset {
            return frame
                .p_4()
                .gap_3()
                .rounded(cx.theme().radius_lg)
                .shadow(shadow)
                .children(self.body)
                .children(self.footer);
        }

        let has_body = !self.body.is_empty();
        let inner = look::corner::panel(cx);
        let outer = look::corner::outer(inner, CHIP);
        let panel = has_body.then(|| {
            v_flex()
                .min_w_0()
                .flex_grow(1.)
                .gap(ROW)
                .p(PANEL)
                .rounded(inner)
                .bg(self.surface)
                .shadow(shadow)
                .children(self.body)
        });
        frame
            .p(CHIP)
            .rounded(outer)
            .children(panel)
            .children(self.footer.map(|footer| {
                footer
                    .row(self.fill, cx)
                    .ps(PANEL, cx)
                    .pe(PAIR, cx)
                    .when(has_body, |row| row.pt(CHIP))
            }))
    }
}

impl RenderOnce for Card {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let selected = self.is_selected();
        let inset = self.inset;
        let selection = if inset && self.selected.is_some() {
            look::fade_for(
                (self.id.clone(), "selection"),
                selected,
                INSET_FADE,
                window,
                cx,
            )
        } else {
            0.
        };
        let theme = cx.theme();
        // An inset card has a recessed tray and a lighter inner panel.
        // The compact, caller-spaced layout keeps its original single fill.
        let dark = theme.is_dark();
        let surface = if dark && inset {
            theme.popover.darken(0.20)
        } else {
            theme.background
        };
        let fill = if inset {
            look::surface::inset_tray(selection, cx)
        } else if selected {
            theme.background.blend(theme.secondary)
        } else {
            theme.background
        };
        let ink = if !inset {
            theme.foreground
        } else {
            readable(surface.blend(theme.foreground.opacity(0.85)), surface, cx)
        };
        let name = self
            .accessibility_label
            .or_else(|| self.header.as_ref().and_then(|header| header.name.clone()));

        let mut body = Vec::with_capacity(2);
        if let Some(mut header) = self.header {
            header.inset = inset;
            body.push(div().min_w_0().child(header).into_any_element());
        }
        if !self.children.is_empty() {
            body.push(div().min_w_0().children(self.children).into_any_element());
        }
        let frame = Frame {
            fill,
            surface,
            ink,
            inset,
            body,
            footer: self.footer,
        };

        // Tests find a card by `card-` and its id.
        let selector = format!("card-{}", self.id);
        let Some(on_click) = self.on_click else {
            let resting = if inset {
                look::surface::inset_panel(surface, selection, 0., cx)
            } else {
                resting_shadow(cx)
            };
            let plain = frame
                .mount(div().id(self.id), resting, cx)
                .debug_selector(move || selector)
                .refine_style(&self.style);
            return match self.role {
                Some(role) => plain
                    .test_support()
                    .role(role)
                    .when_some(name, |this, label| this.aria_label(label))
                    .when_some(self.accessibility_description, |this, text| {
                        this.aria_description(text)
                    })
                    .into_any_element(),
                None => plain.into_any_element(),
            };
        };

        let focus_handle = window
            .use_keyed_state((self.id.clone(), "focus"), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let is_focused = focus_handle.is_focused(window);
        let duration = if inset {
            INSET_FADE
        } else {
            cx.theme().motion.duration_fast
        };
        let (lift, lift_hover) = look::tracked_hover_for(
            (self.id.clone(), "lift"),
            (inset || !selected) && !self.disabled,
            duration,
            window,
            cx,
        );
        let resting = if inset {
            look::surface::inset_panel(surface, selection, lift, cx)
        } else {
            look::mix_shadows(&resting_shadow(cx), &lifted_shadow(cx), lift)
        };

        frame
            .mount(
                Pressable::new(self.id).track_focus(&focus_handle),
                resting,
                cx,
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
            .when_some(self.accessibility_description, |this, text| {
                this.aria_description(text)
            })
            .on_click(move |event, window, cx| on_click(event, window, cx))
            .when(self.disabled, |this| this.opacity(0.5))
            .on_hover(lift_hover)
            // Only a single-surface card uses a fill for press feedback.
            // An inset tray reserves its fill for the selection state.
            .when(!inset && !self.disabled, |this| {
                let (hover, held) = isonomic_ui::component::press_fills(fill, cx);
                if selected {
                    this.hover(move |style| style.bg(hover))
                        .active(move |style| style.bg(held))
                } else {
                    // A card that lifts on hover sinks back and darkens while held.
                    this.active(move |style| style.bg(hover))
                }
            })
            .when(is_focused, |this| {
                if inset && window.last_input_was_keyboard() && cx.theme().focus_ring {
                    // Draw the 2 px ring outside a transparent 2 px gap.
                    // An absolute child keeps the card and its hit box still.
                    let tray = look::corner::outer(look::corner::panel(cx), CHIP);
                    this.child(
                        div()
                            .absolute()
                            .top(-CHIP)
                            .bottom(-CHIP)
                            .left(-CHIP)
                            .right(-CHIP)
                            .rounded(look::corner::outer(tray, CHIP))
                            .border_2()
                            .border_color(cx.theme().ring),
                    )
                } else {
                    this.focus_ring_style(window, cx)
                }
            })
            .refine_style(&self.style)
            .into_any_element()
    }
}

/// The top of a card: a small mark, the title with a quiet line under it, and an action.
#[derive(IntoElement, Default)]
pub struct CardHeader {
    inset: bool,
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
            .when(self.inset, |this| this.flex_row_dir(cx))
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
                    .when(self.inset, |this| this.text_start(cx))
                    .when_some(self.title, |this, title| {
                        this.child(
                            div()
                                .when(self.inset, |this| this.text_body_large())
                                .font_medium()
                                .text_color(ink)
                                .child(title),
                        )
                    })
                    .when_some(self.description, |this, description| {
                        this.child(
                            div()
                                .text_body_large()
                                .when(self.inset, |this| this.text_body())
                                .text_color(quiet)
                                .child(description),
                        )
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

    /// Show a changing readout and announce updates without taking focus.
    pub fn status(mut self, text: impl Into<SharedString>) -> Self {
        let text = text.into();
        self.children.push(
            div()
                .id(("card-footer-status", self.children.len()))
                .role(Role::Status)
                .aria_label(text.clone())
                .a11y_synthetic_children(|tree| {
                    tree.parent_node()
                        .set_live(isonomic_ui::accesskit::Live::Polite)
                })
                .child(text)
                .into_any_element(),
        );
        self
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

impl CardFooter {
    fn row(self, fill: Hsla, cx: &App) -> isonomic_ui::Div {
        h_flex()
            .flex_row_dir(cx)
            .flex_wrap()
            .gap(CONTROL)
            .min_w_0()
            .min_h_10()
            .text_start(cx)
            .text_body_compact()
            .text_size(px(12.5))
            .text_color(readable(cx.theme().muted_foreground, fill, cx))
            .children(self.children)
            .when(!self.trailing.is_empty(), |this| {
                this.child(
                    h_flex()
                        .flex_row_dir(cx)
                        .ms(Length::Auto, cx)
                        .justify_flex_end()
                        .max_w_full()
                        .flex_wrap()
                        .gap(CONTROL)
                        .children(self.trailing),
                )
            })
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
    fn inset_edges_keep_their_width_and_stay_between_the_endpoints(
        cx: &mut isonomic_ui::TestAppContext,
    ) {
        use isonomic_ui::component::{Theme, ThemeMode};

        cx.update(isonomic_ui::init);
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            cx.update(|cx| {
                Theme::change(mode, None, cx);
                let surface = cx.theme().background;
                let sample = |selected, lift| {
                    look::surface::inset_panel(surface, selected, lift, cx)
                        .pop()
                        .expect("inset edge")
                };
                let quiet = sample(0., 0.).color;
                let selected = sample(1., 0.).color;
                assert_ne!(quiet, selected);
                assert_eq!(sample(0., 1.).color, selected);
                for t in [0., 0.25, 0.5, 0.75, 1.] {
                    for edge in [sample(t, 0.), sample(0., t)] {
                        assert_eq!(edge.spread_radius, px(1.));
                        assert_eq!(edge.color.a, 1.);
                        assert!(
                            (quiet.l.min(selected.l)..=quiet.l.max(selected.l))
                                .contains(&edge.color.l)
                        );
                    }
                }
            });
        }
    }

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
                            .accessibility_description("Check before sending")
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
            assert_eq!(choice.description(), Some("Check before sending"));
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
    fn inset_is_an_explicit_surface_choice() {
        assert!(!Card::new("card").inset);
        assert!(Card::new("card").inset(true).inset);
        assert!(!Card::new("card").inset(true).inset(false).inset);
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
