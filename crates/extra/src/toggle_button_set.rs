// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Toggle button set: a row of buttons that each stay pressed or not, where either any number or at most one can be pressed at a time.
//!
//! In `Many` mode each button flips on its own, like bold and italic. In
//! `One` mode pressing a button releases the others, and pressing the
//! pressed one releases it unless the set must keep one pressed. Buttons
//! can be icons with a label for screen readers, or text.

use std::rc::Rc;

use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, PressTintExt as _, StyledExt as _, TextRole as _, ThemeStyled as _,
    h_flex, look, tooltip::Tooltip,
};
use isonomic_ui::{
    App, ElementId, FocusHandle, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, prelude::FluentBuilder as _, px,
};

/// How many buttons can be pressed at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PressMode {
    /// Any number.
    #[default]
    Many,
    /// At most one.
    One,
    /// Exactly one.
    ExactlyOne,
}

/// The pressed states after pressing button `ix`.
pub fn press(pressed: &[bool], ix: usize, mode: PressMode) -> Vec<bool> {
    let mut next = pressed.to_vec();
    if ix >= next.len() {
        return next;
    }
    match mode {
        PressMode::Many => next[ix] = !next[ix],
        PressMode::One | PressMode::ExactlyOne => {
            let was = next[ix];
            next.iter_mut().for_each(|p| *p = false);
            next[ix] = !was || mode == PressMode::ExactlyOne;
        }
    }
    next
}

/// One button in the set.
#[derive(Clone)]
pub struct ToggleItem {
    label: SharedString,
    icon: Option<Icon>,
}

impl ToggleItem {
    /// A text button.
    pub fn text(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: None,
        }
    }

    /// An icon button, with a label for screen readers and the tooltip.
    pub fn icon(icon: impl Into<Icon>, label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: Some(icon.into()),
        }
    }
}

type PressHandler = Rc<dyn Fn(Vec<bool>, &mut Window, &mut App)>;

/// A row of buttons that stay pressed.
#[derive(IntoElement)]
pub struct ToggleButtonSet {
    id: ElementId,
    style: StyleRefinement,
    items: Vec<ToggleItem>,
    pressed: Vec<bool>,
    mode: PressMode,
    label: SharedString,
    segmented: Option<bool>,
    on_change: Option<PressHandler>,
}

impl ToggleButtonSet {
    /// Create a set with each button's pressed state.
    pub fn new(id: impl Into<ElementId>, items: Vec<ToggleItem>, pressed: Vec<bool>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            items,
            pressed,
            mode: PressMode::Many,
            label: "Options".into(),
            segmented: None,
            on_change: None,
        }
    }

    /// Set how many can be pressed at once.
    pub fn mode(mut self, mode: PressMode) -> Self {
        self.mode = mode;
        self
    }

    /// Name the set for screen readers.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// Draw the buttons as one segmented strip, the pressed one raised,
    /// instead of separate outlined chips. Sets of icons are segmented
    /// unless this says otherwise.
    pub fn segmented(mut self, segmented: bool) -> Self {
        self.segmented = Some(segmented);
        self
    }

    /// Run with every button's new state.
    pub fn on_change(
        mut self,
        handler: impl Fn(Vec<bool>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl Styled for ToggleButtonSet {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Where focus goes from button `ix` of `count` for an arrow, Home or End
/// key, or `None` for any other key.
pub fn step_focus(key: &str, ix: usize, count: usize) -> Option<usize> {
    if count == 0 {
        return None;
    }
    let last = count - 1;
    match key {
        "right" | "down" => Some(if ix >= last { 0 } else { ix + 1 }),
        "left" | "up" => Some(if ix == 0 { last } else { ix - 1 }),
        "home" => Some(0),
        "end" => Some(last),
        _ => None,
    }
}

impl RenderOnce for ToggleButtonSet {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let count = self.items.len();
        let mut pressed = self.pressed.clone();
        pressed.resize(count, false);
        let segmented = self
            .segmented
            .unwrap_or_else(|| count > 0 && self.items.iter().all(|item| item.icon.is_some()));
        let ink = look::ink::strong(cx);
        let quiet = look::ink::muted(cx);
        let line = look::ink::hairline(cx);
        let tray = look::ink::tray(cx);
        let wash = look::ink::wash_strong(cx);
        let raised = cx.theme().background;
        let keyboard = window.last_input_was_keyboard();
        let handles: Vec<FocusHandle> = (0..count)
            .map(|ix| {
                window
                    .use_keyed_state(
                        ElementId::NamedChild(self.id.clone().into(), format!("focus-{ix}").into()),
                        cx,
                        |_, cx| cx.focus_handle().tab_stop(true),
                    )
                    .read(cx)
                    .clone()
            })
            .collect();
        let handles = Rc::new(handles);
        let buttons = self.items.into_iter().enumerate().map(|(ix, item)| {
            let square = item.icon.is_some();
            let on = pressed[ix];
            let change = self.on_change.clone();
            let now = pressed.clone();
            let mode = self.mode;
            let handle = handles[ix].clone();
            let ring = keyboard && handle.is_focused(window);
            let around = handles.clone();
            let rest = match (segmented, on) {
                (true, true) => raised,
                (false, true) => wash,
                _ => isonomic_ui::transparent_black(),
            };
            let button = h_flex()
                .id(ElementId::NamedChild(
                    self.id.clone().into(),
                    format!("toggle-{ix}").into(),
                ))
                .track_focus(&handle)
                .role(Role::Button)
                .aria_label(format!("{}, {}", item.label, if on { "on" } else { "off" }))
                .aria_selected(on)
                .flex_none()
                .justify_center()
                .cursor_pointer()
                .text_color(if on { ink } else { quiet })
                .when(on, |this| this.font_medium())
                .map(|this| {
                    if segmented {
                        this.h(px(28.))
                            .map(|this| {
                                // An icon sits in a square; a word gets room
                                // on either side.
                                if square {
                                    this.w(px(28.))
                                } else {
                                    this.px(px(10.))
                                }
                            })
                            .rounded(corner::md(cx))
                            .when(on, |this| this.shadow(look::surface::raised(cx)))
                    } else {
                        this.h(px(28.))
                            .px(px(10.))
                            .rounded(corner::md(cx))
                            .border_1()
                            .border_color(line)
                    }
                })
                .bg(rest)
                .press_tint_on(rest, cx)
                .when(ring, |this| this.focus_ring_style(window, cx))
                .on_key_down(move |event, window, cx| {
                    let key = event.keystroke.key.as_str();
                    if event.keystroke.modifiers.modified() {
                        return;
                    }
                    if let Some(next) = step_focus(key, ix, around.len()) {
                        around[next].focus(window, cx);
                        cx.stop_propagation();
                    }
                })
                .on_click(move |_, window, cx| {
                    if let Some(change) = &change {
                        change(press(&now, ix, mode), window, cx);
                    }
                });
            match item.icon {
                Some(icon) => button
                    .tooltip({
                        let label = item.label.clone();
                        move |window, cx| Tooltip::new(label.clone()).build(window, cx)
                    })
                    .child(icon)
                    .into_any_element(),
                None => button.child(item.label).into_any_element(),
            }
        });
        h_flex()
            .id(self.id.clone())
            .flex_none()
            .self_start()
            .text_body()
            .role(Role::Toolbar)
            .aria_label(self.label.clone())
            .map(|this| {
                if segmented {
                    this.gap_0p5().p_0p5().rounded(corner::lg(cx)).bg(tray)
                } else {
                    this.gap(px(8.))
                }
            })
            .children(buttons)
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use isonomic_ui::component::IconName;

    #[test]
    fn modes_press_differently() {
        assert_eq!(press(&[true, false], 1, PressMode::Many), [true, true]);
        assert_eq!(
            press(&[true, false, false], 2, PressMode::One),
            [false, false, true]
        );
        assert_eq!(press(&[false, true], 1, PressMode::One), [false, false]);
        assert_eq!(
            press(&[false, true], 1, PressMode::ExactlyOne),
            [false, true]
        );
        assert_eq!(press(&[false], 4, PressMode::Many), [false]);
        assert_eq!(step_focus("right", 2, 3), Some(0));
        assert_eq!(step_focus("left", 0, 3), Some(2));
        assert_eq!(step_focus("end", 0, 3), Some(2));
        assert_eq!(step_focus("a", 0, 3), None);
        let item = ToggleItem::icon(IconName::Search, "Find");
        assert_eq!(item.label, "Find");
    }
}
