// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::rc::Rc;

use gpui::{
    AnyElement, App, Axis, ElementId, InteractiveElement as _, IntoElement, ParentElement, Pixels,
    RenderOnce, Role, StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _, px,
};

use isonomic_ui_base::{LogicalStyledExt as _, TestSupportExt as _};

use crate::{ActiveTheme as _, AxisExt, Sizable, Size, StyledExt as _, look, stepper::StepperItem};

/// How tall a bar of a [`Stepper::bars`] stepper is at each size.
fn bar_height(size: Size) -> Pixels {
    match size {
        Size::XSmall => px(2.),
        Size::Small => px(4.),
        Size::Medium => px(6.),
        Size::Large => px(8.),
        Size::Size(height) => height,
    }
}

/// What a screen reader hears for a [`Stepper::bars`] stepper: `Step 2 of 5`.
/// With no steps there is nothing to say, and the stepper draws nothing.
pub fn spoken_step(step: usize, total: usize) -> String {
    if total == 0 {
        return String::new();
    }
    format!("Step {} of {}", (step + 1).min(total), total)
}

/// A step-by-step progress for users to navigate through a series of steps or stages.
#[derive(IntoElement)]
pub struct Stepper {
    id: ElementId,
    style: StyleRefinement,
    items: Vec<StepperItem>,
    step: usize,
    layout: Axis,
    disabled: bool,
    size: Size,
    text_center: bool,
    bars: bool,
    on_click: Rc<dyn Fn(&usize, &mut Window, &mut App) + 'static>,
}

impl Stepper {
    /// Creates a new stepper with the given ID.
    ///
    /// Default use is horizontal layout with step 0 selected.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            items: Vec::new(),
            step: 0,
            layout: Axis::Horizontal,
            disabled: false,
            size: Size::default(),
            text_center: false,
            bars: false,
            on_click: Rc::new(|_, _, _| {}),
        }
    }

    /// Set whether to center the text within each stepper item.
    pub fn text_center(mut self, center: bool) -> Self {
        self.text_center = center;
        self
    }

    /// Set the layout of the stepper, default is horizontal.
    pub fn layout(mut self, layout: Axis) -> Self {
        self.layout = layout;
        self
    }

    /// Sets the layout of the stepper to Vertical.
    pub fn vertical(mut self) -> Self {
        self.layout = Axis::Vertical;
        self
    }

    /// Sets the selected index of the stepper, default is 0.
    pub fn selected_index(mut self, index: usize) -> Self {
        self.step = index;
        self
    }

    /// Adds a stepper item to the stepper.
    pub fn item(mut self, item: StepperItem) -> Self {
        self.items.push(item);
        self
    }

    /// Add multiple stepper items to the stepper.
    pub fn items(mut self, items: impl IntoIterator<Item = StepperItem>) -> Self {
        self.items.extend(items);
        self
    }

    /// Draw the steps as a row of thin bars, one to a step, as a setup or
    /// onboarding flow's sidebar does: every bar up to and including the
    /// selected step is filled in the text colour, the rest are faint marks.
    /// The items' own labels are not drawn; screen readers hear the stepper
    /// as one progress indicator, "Step 2 of 5". Bars are 6px high, 4px when
    /// small and 8px when large. With no items nothing is drawn.
    ///
    /// Bars only show progress: [`disabled`](Self::disabled) and
    /// [`on_click`](Self::on_click) are ignored, and a bar cannot be pressed.
    pub fn bars(mut self) -> Self {
        self.bars = true;
        self
    }

    /// Set the disabled state of the stepper, default is false.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Add an on_click handler for when a step is clicked.
    ///
    /// The first parameter is the `step` of currently clicked item.
    pub fn on_click<F>(mut self, f: F) -> Self
    where
        F: Fn(&usize, &mut Window, &mut App) + 'static,
    {
        self.on_click = Rc::new(f);
        self
    }
}

impl Sizable for Stepper {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}

impl Styled for Stepper {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl Stepper {
    fn render_bars(self, cx: &App) -> AnyElement {
        let total = self.items.len();
        if total == 0 {
            return gpui::Empty.into_any_element();
        }
        let height = bar_height(self.size);
        let filled = cx.theme().foreground;
        let empty = look::ink::faint_mark(cx);
        let radius = cx.theme().radius_full();
        div()
            .id(self.id)
            .test_support()
            .role(Role::ProgressIndicator)
            .aria_label(spoken_step(self.step, total))
            .aria_min_numeric_value(0.)
            .aria_max_numeric_value(total as f64)
            .aria_numeric_value((self.step + 1).min(total) as f64)
            .w_full()
            .h_flex()
            .flex_row_dir(cx)
            .gap_2()
            .refine_style(&self.style)
            .children((0..total).map(|step| {
                div()
                    .flex_1()
                    .h(height)
                    .rounded(radius)
                    .bg(if step <= self.step { filled } else { empty })
            }))
            .into_any_element()
    }
}

impl RenderOnce for Stepper {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.bars {
            return self.render_bars(cx);
        }
        let total_items = self.items.len();
        div()
            .id(self.id)
            .w_full()
            .when(self.layout.is_horizontal(), |this| {
                this.h_flex().flex_row_dir(cx)
            })
            .when(self.layout.is_vertical(), |this| this.v_flex())
            .refine_style(&self.style)
            .children(self.items.into_iter().enumerate().map(|(step, item)| {
                let is_last = step + 1 == total_items;
                item.step(step)
                    .with_size(self.size)
                    .checked_step(self.step)
                    .layout(self.layout)
                    .text_center(self.text_center)
                    .when(self.disabled, |this| this.disabled(true))
                    .is_last(is_last)
                    .on_click({
                        let on_click = self.on_click.clone();
                        move |_, window, cx| {
                            on_click(&step, window, cx);
                        }
                    })
            }))
            .into_any_element()
    }
}
