// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A run's progress, outputs and context in a side pane. The owner supplies
//! a snapshot and opens a section or item when the panel sends an action.

use std::rc::Rc;

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::base::{
    LayoutDirection, LogicalStyledExt as _, PressableExt as _, TestSupportExt as _,
};
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, PressTintExt as _, Sizable as _, StyledExt as _,
    TextRole as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    look::{corner, surface},
    separator::Separator,
    skeleton::Skeleton,
    spinner::Spinner,
    v_flex,
};
use isonomic_ui::{
    AnyElement, App, Div, ElementId, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, div, prelude::FluentBuilder as _, px, relative,
};

use crate::common::KeyStopExt as _;

/// A heading opens the full list for its section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunSection {
    Progress,
    Outputs,
    Context,
}

/// Requests from the panel. A row carries its owner's stable id, including
/// when an output moves from the preview card into the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunAction {
    OpenSection(RunSection),
    OpenStep(SharedString),
    OpenOutput(SharedString),
    OpenContext(SharedString),
    Close,
}

/// The state of a single step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepState {
    Done,
    Current,
    Waiting,
}

/// A row of the progress list.
pub struct RunStep {
    id: SharedString,
    name: SharedString,
    state: StepState,
}

impl RunStep {
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        state: StepState,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            state,
        }
    }
}

/// A result. Supply outputs newest first. The first gets a preview card.
pub struct RunOutput {
    id: SharedString,
    icon: Icon,
    name: SharedString,
    description: SharedString,
    state: Option<SharedString>,
    writing: bool,
}

impl RunOutput {
    pub fn new(
        id: impl Into<SharedString>,
        icon: impl Into<Icon>,
        name: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            icon: icon.into(),
            name: name.into(),
            description: SharedString::default(),
            state: None,
            writing: false,
        }
    }

    /// The short line under the newest output's title.
    pub fn description(mut self, text: impl Into<SharedString>) -> Self {
        self.description = text.into();
        self
    }

    /// Set a trailing state such as "Ready" or "Saved".
    pub fn state(mut self, text: impl Into<SharedString>) -> Self {
        self.state = Some(text.into());
        self
    }

    /// Show skeleton lines in the preview and default the row state to
    /// "Still writing" until the output is ready.
    pub fn writing(mut self, writing: bool) -> Self {
        self.writing = writing;
        self
    }
}

/// A file, skill or other item used by a run.
pub struct RunContext {
    id: SharedString,
    icon: Icon,
    name: SharedString,
    kind: SharedString,
}

impl RunContext {
    pub fn new(
        id: impl Into<SharedString>,
        icon: impl Into<Icon>,
        name: impl Into<SharedString>,
        kind: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            icon: icon.into(),
            name: name.into(),
            kind: kind.into(),
        }
    }
}

/// Visible labels and the words read aloud with each step's name.
#[derive(Clone)]
pub struct RunPanelLabels {
    pub panel: SharedString,
    pub progress: SharedString,
    pub outputs: SharedString,
    pub context: SharedString,
    pub close: SharedString,
    pub done: SharedString,
    pub current: SharedString,
    pub waiting: SharedString,
    pub writing: SharedString,
}

impl Default for RunPanelLabels {
    fn default() -> Self {
        Self {
            panel: "Run details".into(),
            progress: "Progress".into(),
            outputs: "Outputs".into(),
            context: "Context".into(),
            close: "Close run details".into(),
            done: "Done".into(),
            current: "In progress".into(),
            waiting: "Waiting".into(),
            writing: "Still writing".into(),
        }
    }
}

type Handler = Rc<dyn Fn(&RunAction, &mut Window, &mut App)>;

/// A full-height panel as wide as the theme's side pane. The close button
/// stays in view while the lists scroll. Each heading opens its full list.
#[derive(IntoElement)]
pub struct RunPanel {
    id: ElementId,
    labels: RunPanelLabels,
    steps: Vec<RunStep>,
    outputs: Vec<RunOutput>,
    context: Vec<RunContext>,
    handler: Handler,
    style: StyleRefinement,
}

impl RunPanel {
    /// The handler receives mouse and keyboard activations. It owns navigation
    /// and the visibility of the panel.
    pub fn new(
        id: impl Into<ElementId>,
        handler: impl Fn(&RunAction, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            labels: RunPanelLabels::default(),
            steps: Vec::new(),
            outputs: Vec::new(),
            context: Vec::new(),
            handler: Rc::new(handler),
            style: StyleRefinement::default(),
        }
    }

    pub fn labels(mut self, labels: RunPanelLabels) -> Self {
        self.labels = labels;
        self
    }

    pub fn step(mut self, step: RunStep) -> Self {
        self.steps.push(step);
        self
    }

    /// Append an output. Add the newest first.
    pub fn output(mut self, output: RunOutput) -> Self {
        self.outputs.push(output);
        self
    }

    pub fn context(mut self, item: RunContext) -> Self {
        self.context.push(item);
        self
    }
}

impl Styled for RunPanel {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

fn button(
    element: Div,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    action: RunAction,
    handler: &Handler,
    cx: &App,
) -> AnyElement {
    let handler = handler.clone();
    element
        .id(id)
        .test_support()
        .role(Role::Button)
        .aria_label(label.into())
        .pressable(true)
        .press_tint(cx)
        .key_stop_inside(cx)
        .on_click(move |_, window, cx| handler(&action, window, cx))
        .into_any_element()
}

fn line(cx: &App) -> Div {
    h_flex()
        .flex_row_dir(cx)
        .flex_none()
        .min_w_0()
        .h(px(30.))
        .gap(cx.theme().spacing_tokens().sm)
        .rounded(corner::md(cx))
        .text_body()
        .text_start(cx)
}

fn heading(section: RunSection, name: SharedString, handler: &Handler, cx: &App) -> AnyElement {
    let id = match section {
        RunSection::Progress => "progress",
        RunSection::Outputs => "outputs",
        RunSection::Context => "context",
    };
    let chevron = if LayoutDirection::global(cx).is_rtl() {
        CatalogIcon::ChevronLeft
    } else {
        CatalogIcon::ChevronRight
    };
    let label = line(cx)
        .h(cx.theme().layout.bar_button)
        .gap(cx.theme().spacing_tokens().xs)
        .font_semibold()
        .child(div().min_w_0().truncate().child(name.clone()))
        .child(Icon::new(chevron).size(px(16.)).flex_none());
    button(
        label,
        id,
        name,
        RunAction::OpenSection(section),
        handler,
        cx,
    )
}

fn step_row(step: RunStep, labels: &RunPanelLabels, handler: &Handler, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let (state, icon) = match step.state {
        StepState::Done => (
            &labels.done,
            Icon::new(CatalogIcon::CheckmarkFilled)
                .size(px(16.))
                .flex_none()
                .into_any_element(),
        ),
        StepState::Current => (
            &labels.current,
            Spinner::new()
                .with_size(px(16.))
                .color(theme.foreground)
                .into_any_element(),
        ),
        StepState::Waiting => (
            &labels.waiting,
            Icon::new(CatalogIcon::RadioButton)
                .size(px(16.))
                .flex_none()
                .text_color(theme.muted_foreground)
                .into_any_element(),
        ),
    };
    let label = format!("{}, {state}", step.name);
    let row = line(cx)
        .when(step.state == StepState::Done, |row| {
            row.text_color(theme.muted_foreground)
        })
        .child(icon)
        .child(div().min_w_0().truncate().child(step.name));
    button(
        row,
        format!("step-{}", step.id),
        label,
        RunAction::OpenStep(step.id),
        handler,
        cx,
    )
}

fn detail_row(icon: Icon, name: SharedString, detail: SharedString, cx: &App) -> Div {
    line(cx)
        .child(icon.size(px(16.)).flex_none())
        .child(div().flex_1().min_w_0().truncate().child(name))
        .child(
            div()
                .max_w(relative(0.45))
                .truncate()
                .text_caption()
                .text_color(cx.theme().muted_foreground)
                .child(detail),
        )
}

fn output_row(
    item: RunOutput,
    newest: bool,
    labels: &RunPanelLabels,
    handler: &Handler,
    cx: &App,
) -> AnyElement {
    let state = item
        .state
        .or_else(|| item.writing.then(|| labels.writing.clone()))
        .unwrap_or_default();
    let mut label = item.name.to_string();
    if !state.is_empty() {
        label.push_str(&format!(", {state}"));
    }
    let row = if newest {
        let spacing = cx.theme().spacing_tokens();
        let description = if item.description.is_empty() {
            state
        } else {
            label.push_str(&format!(", {}", item.description));
            item.description
        };
        v_flex()
            .flex_none()
            .rounded(corner::lg(cx))
            .shadow(surface::resting(cx))
            .p(spacing.md)
            .gap(spacing.xs)
            .my(spacing.sm)
            .text_start(cx)
            .child(div().text_title().truncate().child(item.name))
            .when(!description.is_empty(), |card| {
                card.child(
                    div()
                        .text_caption()
                        .truncate()
                        .text_color(cx.theme().muted_foreground)
                        .child(description),
                )
            })
            .when(item.writing, |card| {
                card.child(
                    v_flex()
                        .id("preview")
                        .test_support()
                        .mt(spacing.sm)
                        .gap(spacing.xs)
                        .children(
                            [1., 0.84, 0.56]
                                .map(|width| Skeleton::new().w(relative(width)).h(spacing.sm)),
                        ),
                )
            })
    } else {
        detail_row(item.icon, item.name, state, cx)
    };
    button(
        row,
        format!("output-{}", item.id),
        label,
        RunAction::OpenOutput(item.id),
        handler,
        cx,
    )
}

impl RenderOnce for RunPanel {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let spacing = theme.spacing_tokens();
        let labels = self.labels;
        let handler = self.handler;
        let close = handler.clone();
        let divider = || Separator::horizontal().my(spacing.lg);
        let header = h_flex()
            .flex_row_dir(cx)
            .flex_none()
            .justify_between()
            .child(heading(
                RunSection::Progress,
                labels.progress.clone(),
                &handler,
                cx,
            ))
            .child(
                Button::new("close")
                    .ghost()
                    .icon(IconName::Close)
                    .accessibility_label(labels.close.clone())
                    .tooltip(labels.close.clone())
                    .on_click(move |_, window, cx| close(&RunAction::Close, window, cx)),
            );
        let body = v_flex()
            .id("run-lists")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(spacing.xs)
            .mx(-spacing.xs)
            .children(
                self.steps
                    .into_iter()
                    .map(|step| step_row(step, &labels, &handler, cx)),
            )
            .child(divider())
            .child(heading(
                RunSection::Outputs,
                labels.outputs.clone(),
                &handler,
                cx,
            ))
            .children(
                self.outputs
                    .into_iter()
                    .enumerate()
                    .map(|(i, item)| output_row(item, i == 0, &labels, &handler, cx)),
            )
            .child(divider())
            .child(heading(
                RunSection::Context,
                labels.context.clone(),
                &handler,
                cx,
            ))
            .children(self.context.into_iter().map(|item| {
                let label = format!("{}, {}", item.name, item.kind);
                button(
                    detail_row(item.icon, item.name, item.kind, cx),
                    format!("context-{}", item.id),
                    label,
                    RunAction::OpenContext(item.id),
                    &handler,
                    cx,
                )
            }));

        v_flex()
            .id(self.id)
            .test_support()
            .role(Role::Region)
            .aria_label(labels.panel)
            .w(theme.layout.side_pane_width)
            .max_w_full()
            .h_full()
            .min_h_0()
            .min_w_0()
            .flex_none()
            .p(spacing.lg)
            .bg(theme.background)
            .text_color(theme.foreground)
            .rounded(corner::xl(cx))
            .shadow(surface::resting(cx))
            .refine_style(&self.style)
            .child(header)
            .child(body)
    }
}

#[cfg(test)]
mod tests;
