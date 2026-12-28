// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{rc::Rc, sync::Arc};

use gpui::{
    App, Axis, ElementId, FocusHandle, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _, px, transparent_black,
};
use isonomic_ui_base::{
    ColorSwatch, LayoutDirection, LogicalStyledExt as _, RadioGroup as BaseRadioGroup,
};
use smallvec::SmallVec;

use crate::{
    ActiveTheme as _, Disableable, Icon, StyledExt as _, ThemeStyled as _, h_flex,
    look::ink,
    radio::{RadioStep, radio_step, radio_tab_stop},
    tooltip::Tooltip,
};

/// How large the part that takes a press is, with the ring inside it.
const CELL: Pixels = px(26.);

/// How large the dot of color is.
const DOT: Pixels = px(16.);

/// How wide the ring of the chosen color is, and how far it is from the dot.
const RING: Pixels = px(2.);

type ChangeHandler = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

/// One color of [`ColorSwatches`], or the choice of none.
#[derive(Clone, Debug)]
pub struct Swatch {
    name: SharedString,
    color: Option<Hsla>,
    edge: Option<Hsla>,
    outline: bool,
}

impl Swatch {
    /// A color with its name, which its tooltip shows and a screen reader
    /// says.
    pub fn new(name: impl Into<SharedString>, color: impl Into<Hsla>) -> Self {
        Self {
            name: name.into(),
            color: Some(color.into()),
            edge: None,
            outline: false,
        }
    }

    /// The choice of no color at all: an empty dot with a line across it.
    pub fn none(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            color: None,
            edge: None,
            outline: false,
        }
    }

    /// The color of the dot's edge. By default it is a hairline, which keeps
    /// a color near the page's own in sight.
    pub fn edge(mut self, edge: impl Into<Hsla>) -> Self {
        self.edge = Some(edge.into());
        self
    }

    /// Draws the color as a thick ring, for the color of an outline.
    pub fn outline(mut self) -> Self {
        self.outline = true;
        self
    }

    fn dot(self, cx: &App) -> impl IntoElement {
        let hairline = cx.theme().foreground.opacity(0.2);
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(DOT)
            .rounded_full_style(cx)
            .map(|this| match self.color {
                None => this.border_1().border_color(hairline).child(
                    Icon::empty()
                        .data(isonomic_ui_assets::__private::LineThin.1)
                        .size(px(12.))
                        .text_color(cx.theme().danger),
                ),
                // The hairline keeps a ring in the page's own color in sight.
                Some(color) if self.outline => this
                    .border_1()
                    .border_color(self.edge.unwrap_or(hairline))
                    .child(
                        div()
                            .size_full()
                            .rounded_full_style(cx)
                            .border_3()
                            .border_color(color),
                    ),
                Some(color) => this
                    .bg(color)
                    .border_1()
                    .border_color(self.edge.unwrap_or(hairline)),
            })
    }
}

/// A row of colors to choose one from, such as the fill of a shape.
///
/// For any color at all, use a [`ColorPicker`](crate::color_picker::ColorPicker).
///
/// ```
/// # mod isonomic_ui { pub extern crate isonomic_ui_component as component; }
/// use gpui::hsla;
/// use isonomic_ui::component::color_swatches::{ColorSwatches, Swatch};
///
/// let _ = ColorSwatches::new("fill")
///     .accessibility_label("Fill")
///     .child(Swatch::none("None"))
///     .child(Swatch::new("Blue", hsla(0.6, 0.8, 0.6, 1.)))
///     .selected_index(Some(1))
///     .on_click(|index, _, _| println!("color {index}"));
/// ```
#[derive(IntoElement)]
pub struct ColorSwatches {
    id: ElementId,
    swatches: SmallVec<[Swatch; 8]>,
    selected: Option<usize>,
    disabled: bool,
    accessibility_label: Option<SharedString>,
    style: StyleRefinement,
    on_click: Option<ChangeHandler>,
}

impl ColorSwatches {
    /// An empty row.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            swatches: SmallVec::new(),
            selected: None,
            disabled: false,
            accessibility_label: None,
            style: StyleRefinement::default(),
            on_click: None,
        }
    }

    /// Adds a color at the end.
    pub fn child(mut self, swatch: Swatch) -> Self {
        self.swatches.push(swatch);
        self
    }

    /// Adds colors at the end.
    pub fn children(mut self, swatches: impl IntoIterator<Item = Swatch>) -> Self {
        self.swatches.extend(swatches);
        self
    }

    /// The color that is chosen, if one is.
    pub fn selected_index(mut self, index: Option<usize>) -> Self {
        self.selected = index;
        self
    }

    /// Names the row for screen readers, such as "Fill".
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Runs with the index of the color that is pressed, or reached with the
    /// arrow keys.
    pub fn on_click(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl Disableable for ColorSwatches {
    fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl Styled for ColorSwatches {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ColorSwatches {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (selected, disabled) = (self.selected, self.disabled);
        let total = self.swatches.len();
        let enabled: Rc<[bool]> = vec![!disabled; total].into();
        // One handle for each color, so the arrow keys can move the focus
        // along with the choice.
        let handles = window.use_keyed_state(
            ElementId::NamedChild(Arc::new(self.id.clone()), "focus".into()),
            cx,
            |_, _| Vec::<FocusHandle>::new(),
        );
        handles.update(cx, |handles, cx| {
            handles.resize_with(total, || cx.focus_handle());
        });
        let handles = handles.read(cx).clone();
        // Tab stops at the row once, on the chosen color.
        let tab_stop = radio_tab_stop(selected, &enabled);
        let rtl = LayoutDirection::global(cx).is_rtl();
        let (ring, wash) = (cx.theme().ring, ink::wash_strong(cx));

        BaseRadioGroup::new(self.id)
            .axis(Axis::Horizontal)
            .when_some(self.accessibility_label, |this, label| {
                this.accessibility_label(label)
            })
            .when_some(self.on_click.clone(), |this, on_click| {
                let handles = handles.clone();
                this.on_key_down(move |event, window, cx| {
                    let Some(step) = RadioStep::from_key(event.keystroke.key.as_str(), rtl) else {
                        return;
                    };
                    if event.keystroke.modifiers.modified() {
                        return;
                    }
                    let from = handles.iter().position(|handle| handle.is_focused(window));
                    let Some(next) = radio_step(from.or(selected), step, &enabled) else {
                        return;
                    };
                    cx.stop_propagation();
                    handles[next].focus(window, cx);
                    on_click(&next, window, cx);
                })
            })
            .child(
                h_flex()
                    .flex_row_dir(cx)
                    .flex_wrap()
                    .gap_0p5()
                    .refine_style(&self.style)
                    .children(self.swatches.into_iter().enumerate().map(|(ix, swatch)| {
                        let on = selected == Some(ix);
                        let name = swatch.name.clone();
                        let color = swatch.color.unwrap_or(transparent_black());
                        ColorSwatch::new(ix, color)
                            .selected(on)
                            .disabled(disabled)
                            .accessibility_label(name.clone())
                            .track_focus(&handles[ix])
                            .tab_stop(tab_stop == Some(ix))
                            // Counted from zero; the platform layers add the one.
                            .aria_position_in_set(ix)
                            .aria_size_of_set(total)
                            .relative()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(CELL)
                            .rounded_full_style(cx)
                            .when(!disabled, |this| this.hover(|this| this.bg(wash)))
                            .when(disabled, |this| this.opacity(0.4))
                            .when_some(self.on_click.clone(), |this, on_click| {
                                this.on_click(move |_, _, window, cx| on_click(&ix, window, cx))
                            })
                            .tooltip(move |window, cx| Tooltip::new(name.clone()).build(window, cx))
                            .child(
                                // Clear of the dot, so that it reads beside
                                // any color.
                                div()
                                    .p(RING)
                                    .rounded_full_style(cx)
                                    .border(RING)
                                    .border_color(if on { ring } else { transparent_black() })
                                    .child(swatch.dot(cx)),
                            )
                            .when(handles[ix].is_focused(window), |this| {
                                this.focus_ring_style(window, cx)
                            })
                    })),
            )
    }
}
