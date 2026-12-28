// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Onboarding frame: the fixed window a first run is drawn in, with a
//! sidebar for the step's art and where the person is, and a page with a
//! heading, a lead, a body and a footer of actions.
//!
//! Every colour is the theme's, so the frame follows dark mode; every text
//! size is a kit text role; corners are the theme's window corner. The art
//! in the sidebar and any motion are the app's: each part is `Styled`, so an
//! app can place a page or the step block where its animation has it.
//!
//! The parts:
//! - [`window_options`]: the window, fixed at [`size::WINDOW`], centred,
//!   with no title bar and a clear background behind the rounded corners.
//!   A press on the sidebar or on a page's header strip drags the window,
//!   as the kit's title bar does. There is no close button: the app closes
//!   the window itself (`window.remove_window()`) when the person finishes
//!   or declines, and binds its own quit key if it wants one.
//! - [`OnboardingFrame`]: the window's surface, sidebar then page.
//! - [`OnboardingSidebar`]: the sidebar, its art and, at its foot,
//!   [`OnboardingSteps`]: a step label, the step's name, a line about it and
//!   the kit [`Stepper`] drawn as bars.
//! - [`OnboardingPage`]: a heading and its lead, the body, and the footer
//!   with Back, a status line (muted, or in the danger colour with
//!   [`OnboardingPage::status_error`]) and Next, made by [`back_button`]
//!   and [`next_button`].
//!
//! What goes in a page's body is the kit's own: `Alert` for a note (info,
//! warning or success, with a title), `Input` for a field, `GroupBox` or
//! `Card` for a card, `CatalogCard` rows for a list of connectors, `Tag` for
//! a pill, `Switch` for a setting.

use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::stepper::{Stepper, StepperItem};
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use isonomic_ui::{
    AnyElement, App, Bounds, ElementId, InteractiveElement, IntoElement, MouseButton,
    ParentElement, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, WindowBackgroundAppearance, WindowBounds, WindowOptions, div,
    prelude::FluentBuilder as _,
};

/// The frame's layout sizes, in the window's own points. Colours, text and
/// corners are the theme's; only these lengths are the frame's.
pub mod size {
    use isonomic_ui::{Pixels, Size, px};

    /// The window's width.
    pub const WIDTH: Pixels = px(1280.);
    /// The window's height.
    pub const HEIGHT: Pixels = px(800.);
    /// The window: fixed, 1280 by 800.
    pub const WINDOW: Size<Pixels> = Size {
        width: WIDTH,
        height: HEIGHT,
    };
    /// The sidebar's width.
    pub const SIDEBAR_WIDTH: Pixels = px(400.);
    /// The step block's distance from the sidebar's left and bottom edges.
    pub const STEPS_INSET: Pixels = px(40.);
    /// The step block's width, and the width its words keep to.
    pub const STEPS_WIDTH: Pixels = px(320.);
    pub const STEPS_TEXT_WIDTH: Pixels = px(241.);
    /// The room on each side of a page's header and body.
    pub const PAGE_PAD: Pixels = px(48.);
    /// The room above and below a page's heading and lead.
    pub const HEADER_TOP: Pixels = px(40.);
    pub const HEADER_BOTTOM: Pixels = px(24.);
    /// The room between a page's heading and its lead: less when the header
    /// carries a list's tabs and search under them.
    pub const TITLE_GAP: Pixels = px(10.);
    pub const TITLE_GAP_LISTED: Pixels = px(6.);
    /// How wide a lead runs when there is no rule under the header.
    pub const LEAD_WIDTH: Pixels = px(568.);
    /// The room between the header and the body.
    pub const BODY_TOP: Pixels = px(20.);
    /// The footer's height and the room at its ends.
    pub const FOOTER_HEIGHT: Pixels = px(80.);
    pub const FOOTER_PAD: Pixels = px(32.);
    /// A footer button's height and the room beside its label.
    pub const FOOTER_BUTTON_HEIGHT: Pixels = px(38.);
    pub const FOOTER_BUTTON_PAD: Pixels = px(16.);
    /// How wide a note, a field and a field inside a row run.
    pub const NOTE_WIDTH: Pixels = px(520.);
    pub const FIELD_WIDTH: Pixels = px(360.);
    pub const ROW_FIELD_WIDTH: Pixels = px(220.);
}

/// How the onboarding window opens: centred, fixed at [`size::WINDOW`],
/// with no title bar. The background is clear, so the frame's rounded
/// corners (the theme's window corner) show the desktop behind them.
///
/// The window is movable: a press on the sidebar or on a page's header
/// strip drags it. Nothing draws a close button; the app closes the window
/// with `window.remove_window()` when the flow ends or the person declines.
pub fn window_options(cx: &App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size::WINDOW,
            cx,
        ))),
        titlebar: None,
        is_resizable: false,
        is_minimizable: false,
        is_movable: true,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    }
}

/// Lets a press on `this` itself drag the window once the pointer moves, as
/// the kit's title bar does: the onboarding window has no title bar of its
/// own. A control inside that took the press (a button, a field) prevents
/// the default, and keeps its click.
fn drags_window<E: InteractiveElement>(
    this: E,
    key: ElementId,
    window: &mut Window,
    cx: &mut App,
) -> E {
    let should_move = window.use_keyed_state(key, cx, |_, _| false);
    this.on_mouse_down_out(window.listener_for(&should_move, |state, _, _, _| {
        *state = false;
    }))
    .on_mouse_down(
        MouseButton::Left,
        window.listener_for(&should_move, |state, _, window, _| {
            *state = !window.default_prevented();
        }),
    )
    .on_mouse_up(
        MouseButton::Left,
        window.listener_for(&should_move, |state, _, _, _| {
            *state = false;
        }),
    )
    .on_mouse_move(window.listener_for(&should_move, |state, _, window, _| {
        if *state {
            *state = false;
            window.start_window_move();
        }
    }))
}

/// The window's surface: the sidebar, then the page, at the window's size,
/// on the theme's background with the theme's window corner.
#[derive(IntoElement)]
pub struct OnboardingFrame {
    id: ElementId,
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl OnboardingFrame {
    /// An empty frame. Add an [`OnboardingSidebar`] and an
    /// [`OnboardingPage`], or layers of the app's own placed over them.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            children: Vec::new(),
        }
    }
}

impl ParentElement for OnboardingFrame {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for OnboardingFrame {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for OnboardingFrame {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        h_flex()
            .id(self.id)
            .relative()
            .w(size::WIDTH)
            .h(size::HEIGHT)
            .items_start()
            .overflow_hidden()
            .rounded(theme.window_radius)
            .bg(theme.background)
            .text_color(theme.foreground)
            .text_body()
            .refine_style(&self.style)
            .children(self.children)
    }
}

/// The sidebar: [`size::SIDEBAR_WIDTH`] wide, the window's height, on the
/// theme's sidebar colour with a hairline on its inner edge. Its children
/// are the step's art, placed by the app; the step block sits at its foot.
/// A press on it drags the window.
#[derive(IntoElement)]
pub struct OnboardingSidebar {
    style: StyleRefinement,
    steps: Option<OnboardingSteps>,
    children: Vec<AnyElement>,
}

impl OnboardingSidebar {
    /// An empty sidebar.
    pub fn new() -> Self {
        Self {
            style: StyleRefinement::default(),
            steps: None,
            children: Vec::new(),
        }
    }

    /// The step block at the sidebar's foot.
    pub fn steps(mut self, steps: OnboardingSteps) -> Self {
        self.steps = Some(steps);
        self
    }
}

impl Default for OnboardingSidebar {
    fn default() -> Self {
        Self::new()
    }
}

impl ParentElement for OnboardingSidebar {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for OnboardingSidebar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for OnboardingSidebar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let surface = drags_window(div(), "onboarding-sidebar-drag".into(), window, cx);
        let theme = cx.theme();
        // GPUI clips to a rectangle, so the corners at the window's edge are
        // rounded here as well as on the frame.
        let corner = theme.window_radius;
        surface
            .relative()
            .flex_none()
            .w(size::SIDEBAR_WIDTH)
            .h_full()
            .rounded_tl(corner)
            .rounded_bl(corner)
            .border_r_1()
            .border_color(theme.sidebar_border)
            .bg(theme.sidebar)
            .text_color(theme.sidebar_foreground)
            .refine_style(&self.style)
            .children(self.children)
            .when_some(self.steps, |this, steps| {
                this.child(
                    div()
                        .absolute()
                        .left(size::STEPS_INSET)
                        .bottom(size::STEPS_INSET)
                        .child(steps),
                )
            })
    }
}

/// Where the person is: a small label such as "STEP 2", the step's name,
/// a line about it, and one bar to a step, filled up to this one.
#[derive(IntoElement)]
pub struct OnboardingSteps {
    id: ElementId,
    style: StyleRefinement,
    label: SharedString,
    title: SharedString,
    about: Option<SharedString>,
    total: usize,
    current: usize,
}

impl OnboardingSteps {
    /// Step `current` (counted from 0) of `total`, named `title`.
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        current: usize,
        total: usize,
    ) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            label: format!("STEP {}", current + 1).into(),
            title: title.into(),
            about: None,
            total,
            current,
        }
    }

    /// The small label over the name, in place of "STEP n". Pass it in
    /// capitals; the element does not change case.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// The line under the step's name.
    pub fn about(mut self, about: impl Into<SharedString>) -> Self {
        self.about = Some(about.into());
        self
    }
}

impl Styled for OnboardingSteps {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for OnboardingSteps {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let words = v_flex()
            .w(size::STEPS_TEXT_WIDTH)
            .gap_2()
            .text_color(theme.muted_foreground)
            .child(
                div()
                    .text_label_small()
                    .font_family(theme.mono_font_family.clone())
                    .child(self.label),
            )
            .child(
                div()
                    .text_step_title()
                    .text_color(theme.foreground)
                    .child(self.title),
            )
            .when_some(self.about, |this, about| {
                this.child(div().text_caption().child(about))
            });
        let bar_id = ElementId::NamedChild(self.id.clone().into(), "bars".into());
        v_flex()
            .id(self.id)
            .w(size::STEPS_WIDTH)
            .gap_6()
            .refine_style(&self.style)
            .child(words)
            .child(
                Stepper::new(bar_id)
                    .bars()
                    .items((0..self.total).map(|_| StepperItem::new()))
                    .selected_index(self.current),
            )
    }
}

/// A page: its heading and lead, the body, and a footer with Back, a
/// status line and Next. It fills what the sidebar leaves; the body scrolls.
#[derive(IntoElement)]
pub struct OnboardingPage {
    id: ElementId,
    style: StyleRefinement,
    heading: SharedString,
    lead: Option<SharedString>,
    header_extra: Option<AnyElement>,
    ruled: bool,
    back: Option<AnyElement>,
    status: Option<AnyElement>,
    status_error: bool,
    next: Option<AnyElement>,
    children: Vec<AnyElement>,
}

impl OnboardingPage {
    /// A page headed `heading`. Tests find it by `id`.
    pub fn new(id: impl Into<ElementId>, heading: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            heading: heading.into(),
            lead: None,
            header_extra: None,
            ruled: true,
            back: None,
            status: None,
            status_error: false,
            next: None,
            children: Vec::new(),
        }
    }

    /// The lead under the heading.
    pub fn lead(mut self, lead: impl Into<SharedString>) -> Self {
        self.lead = Some(lead.into());
        self
    }

    /// What sits under the lead, above the rule: a list's tabs and search.
    pub fn header_extra(mut self, extra: impl IntoElement) -> Self {
        self.header_extra = Some(extra.into_any_element());
        self
    }

    /// Whether a hairline divides the header from the body (default on).
    /// Without it the lead keeps to a narrower column.
    pub fn ruled(mut self, ruled: bool) -> Self {
        self.ruled = ruled;
        self
    }

    /// The footer's start: going back, or declining. See [`back_button`].
    pub fn back(mut self, back: impl IntoElement) -> Self {
        self.back = Some(back.into_any_element());
        self
    }

    /// A line between the footer's buttons, such as "Downloading 2 of 3",
    /// in the muted text colour. For what went wrong, use
    /// [`status_error`](Self::status_error).
    pub fn status(mut self, status: impl IntoElement) -> Self {
        self.status = Some(status.into_any_element());
        self.status_error = false;
        self
    }

    /// A line between the footer's buttons saying what went wrong, in the
    /// theme's danger colour.
    pub fn status_error(mut self, status: impl IntoElement) -> Self {
        self.status = Some(status.into_any_element());
        self.status_error = true;
        self
    }

    /// The footer's end: going on. See [`next_button`].
    pub fn next(mut self, next: impl IntoElement) -> Self {
        self.next = Some(next.into_any_element());
        self
    }
}

impl ParentElement for OnboardingPage {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for OnboardingPage {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for OnboardingPage {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let header_drag = ElementId::NamedChild(self.id.clone().into(), "header-drag".into());
        let header = drags_window(v_flex(), header_drag, window, cx);
        let theme = cx.theme();
        let corner = theme.window_radius;
        let listed = self.header_extra.is_some();
        let heading_id = ElementId::NamedChild(self.id.clone().into(), "heading".into());
        let titles = v_flex()
            .gap(if listed {
                size::TITLE_GAP_LISTED
            } else {
                size::TITLE_GAP
            })
            .child(
                div()
                    .id(heading_id)
                    .role(Role::Heading)
                    .aria_level(1)
                    .text_display()
                    .text_color(theme.foreground)
                    .child(self.heading.clone()),
            )
            .when_some(self.lead, |this, lead| {
                this.child(
                    div()
                        .when(!self.ruled, |this| this.max_w(size::LEAD_WIDTH))
                        .text_lead()
                        .text_color(theme.muted_foreground)
                        .child(lead),
                )
            });
        // A press on the header strip, off its controls, drags the window.
        let header = header
            .flex_none()
            .w_full()
            .px(size::PAGE_PAD)
            .pt(size::HEADER_TOP)
            .when(self.ruled, |this| {
                this.pb(size::HEADER_BOTTOM)
                    .border_b_1()
                    .border_color(theme.border)
            })
            .gap_6()
            .child(titles)
            .children(self.header_extra);
        let body_id = ElementId::NamedChild(self.id.clone().into(), "body".into());
        let body = div()
            .id(body_id)
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .px(size::PAGE_PAD)
            .when(!listed, |this| this.pt(size::BODY_TOP))
            .pb(size::BODY_TOP)
            .flex()
            .flex_col()
            .children(self.children);
        let has_footer = self.back.is_some() || self.next.is_some() || self.status.is_some();
        let footer = h_flex()
            .flex_none()
            .w_full()
            .h(size::FOOTER_HEIGHT)
            .px(size::FOOTER_PAD)
            .gap_4()
            .justify_between()
            .border_t_1()
            .border_color(theme.border)
            .child(div().flex_none().children(self.back))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_center()
                    .text_caption()
                    .text_color(if self.status_error {
                        theme.danger
                    } else {
                        theme.muted_foreground
                    })
                    .children(self.status),
            )
            .child(div().flex_none().children(self.next));
        v_flex()
            .id(self.id)
            .flex_1()
            .min_w_0()
            .h_full()
            .rounded_tr(corner)
            .rounded_br(corner)
            .bg(theme.background)
            .text_color(theme.foreground)
            .refine_style(&self.style)
            .child(header)
            .child(body)
            .when(has_footer, |this| this.child(footer))
    }
}

/// A footer's Back (or Decline): an outlined button with the arrow before
/// its label, at the footer's height.
pub fn back_button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    Button::new(id)
        .outline()
        .large()
        .label(label)
        .icon(Icon::new(IconName::ArrowLeft))
        .h(size::FOOTER_BUTTON_HEIGHT)
        .px(size::FOOTER_BUTTON_PAD)
}

/// A footer's Next (or Accept and continue): the primary button with the
/// arrow after its label, at the footer's height.
pub fn next_button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    Button::new(id)
        .primary()
        .large()
        .label(label)
        .child(Icon::new(IconName::ArrowRight))
        .h(size::FOOTER_BUTTON_HEIGHT)
        .px(size::FOOTER_BUTTON_PAD)
}
