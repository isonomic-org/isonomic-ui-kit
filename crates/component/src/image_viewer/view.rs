// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{cell::Cell, rc::Rc};

use gpui::{
    AnyElement, App, ClickEvent, Entity, InteractiveElement as _, IntoElement, MouseButton,
    MouseMoveEvent, MouseUpEvent, ObjectFit, ParentElement as _, PinchEvent, Pixels, Point,
    RenderOnce, Role, ScrollEvent, SharedString, StatefulInteractiveElement as _, StyleRefinement,
    Styled, StyledImage as _, TouchPhase, Window, canvas, div, img, point,
    prelude::FluentBuilder as _, px,
};
use isonomic_ui_base::{ElementExt as _, LayoutDirection, PressableExt as _, TestSupportExt as _};
use rust_i18n::t;

use super::{ActualSize, CONTEXT, ImageViewerState, ZoomIn, ZoomOut, ZoomToFit};
use crate::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _,
    TextRole as _, WindowExt as _,
    actions::{
        SelectDown, SelectFirst, SelectLast, SelectLeft, SelectPageDown, SelectPageUp, SelectRight,
        SelectUp,
    },
    button::{Button, ButtonVariants as _},
    dialog::DialogEntrance,
    h_flex, look,
    picture::PictureLoad,
    spinner::Spinner,
    v_flex,
};

/// How far an arrow key moves a zoomed picture.
const KEY_PAN: Pixels = px(48.);

/// The space kept around the viewer when it opens over the window.
const DIALOG_MARGIN: Pixels = px(40.);

/// How many wheel pixels multiply the scale by about 2.7.
const WHEEL_PER_ZOOM: f32 = 240.;

type CloseHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// A large picture with zoom, its caption, and controls for the picture before
/// and after.
///
/// The picture first shows whole. Pinch, hold Command or Control and scroll,
/// double-click, or use the buttons to zoom; drag or scroll to move around.
/// With the keyboard: plus and minus zoom, 0 shows the whole picture, 1 its
/// actual size, the arrows move around a zoomed picture and otherwise change
/// picture, and Page Up and Page Down always change picture.
///
/// It fills the space it is given. [`ImageViewer::open`] shows it over the
/// window.
#[derive(IntoElement)]
pub struct ImageViewer {
    state: Entity<ImageViewerState>,
    on_close: Option<CloseHandler>,
    style: StyleRefinement,
}

impl ImageViewer {
    /// A viewer for `state`.
    pub fn new(state: &Entity<ImageViewerState>) -> Self {
        Self {
            state: state.clone(),
            on_close: None,
            style: StyleRefinement::default(),
        }
    }

    /// Show a close button that runs `handler`.
    pub fn on_close(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }

    /// Open the viewer over the window, in a dialog that Escape, the close
    /// button and a press outside close.
    pub fn open(state: &Entity<ImageViewerState>, window: &mut Window, cx: &mut App) {
        let state = state.clone();
        let first = Cell::new(true);
        window.open_dialog(cx, move |dialog, window, cx| {
            if first.replace(false) {
                let focus = state.read(cx).focus_handle.clone();
                focus.focus(window, cx);
            }
            let room = window.viewport_size();
            dialog
                .close_button(false)
                .entrance(DialogEntrance::Fade)
                .margin_top(DIALOG_MARGIN)
                .w((room.width - DIALOG_MARGIN * 2.).max(px(0.)))
                .max_w(room.width)
                // Content is clipped to a rectangle, so it keeps clear of the
                // dialog's round corners.
                .p_2()
                .child(
                    div()
                        .w_full()
                        .h((room.height - DIALOG_MARGIN * 2. - px(16.)).max(px(0.)))
                        .child(
                            ImageViewer::new(&state).on_close(|window, cx| window.close_dialog(cx)),
                        ),
                )
        });
    }
}

impl Styled for ImageViewer {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ImageViewer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let load = self.state.update(cx, |state, cx| state.load(window, cx));
        let state = &self.state;
        let stage = stage(state, load, window, cx);
        let bar = bar(state, window, cx);
        let snapshot = state.read(cx);
        let focus_handle = snapshot.focus_handle.clone();
        let several = snapshot.images().len() > 1;
        let (has_previous, has_next) = (snapshot.has_previous(), snapshot.has_next());
        let rtl = LayoutDirection::global(cx).is_rtl();
        // The arrow that points on along the reading direction shows the next
        // picture.
        let (back, forward) = if rtl {
            (IconName::ChevronRight, IconName::ChevronLeft)
        } else {
            (IconName::ChevronLeft, IconName::ChevronRight)
        };
        let side = |leading: bool, button: Button| {
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .when(leading != rtl, |this| this.left(px(12.)))
                .when(leading == rtl, |this| this.right(px(12.)))
                .flex()
                .items_center()
                .child(button)
        };

        v_flex()
            .id(("image-viewer", state.entity_id()))
            .test_support()
            .role(Role::Region)
            .aria_label(t!("ImageViewer.label"))
            .key_context(CONTEXT)
            .map(|this| keys(this, state, rtl, window))
            .size_full()
            .overflow_hidden()
            .bg(cx.theme().background)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(stage.track_focus(&focus_handle.tab_stop(true)))
                    .when(several, |this| {
                        this.child(side(
                            true,
                            Button::new("previous")
                                .icon(back)
                                .accessibility_label(t!("ImageViewer.previous"))
                                .disabled(!has_previous)
                                .on_click(window.listener_for(state, |state, _, _, cx| {
                                    state.show_previous(cx);
                                })),
                        ))
                        .child(side(
                            false,
                            Button::new("next")
                                .icon(forward)
                                .accessibility_label(t!("ImageViewer.next"))
                                .disabled(!has_next)
                                .on_click(window.listener_for(state, |state, _, _, cx| {
                                    state.show_next(cx);
                                })),
                        ))
                    })
                    .when_some(self.on_close, |this, on_close| {
                        this.child(
                            div()
                                .absolute()
                                .top(px(12.))
                                .when(!rtl, |this| this.right(px(12.)))
                                .when(rtl, |this| this.left(px(12.)))
                                .child(
                                    Button::new("close")
                                        .icon(IconName::Close)
                                        .accessibility_label(t!("ImageViewer.close"))
                                        .on_click(move |_, window, cx| on_close(window, cx)),
                                ),
                        )
                    }),
            )
            .child(bar)
            .refine_style(&self.style)
    }
}

type Stage = isonomic_ui_base::ObservedElement<gpui::Stateful<gpui::Div>>;

/// The frame the picture sits in: it zooms, moves and says what it shows.
fn stage(
    state: &Entity<ImageViewerState>,
    load: PictureLoad,
    window: &mut Window,
    cx: &mut App,
) -> Stage {
    let snapshot = state.read(cx);
    let alt = snapshot
        .image()
        .map(|image| image.alt.clone())
        .unwrap_or_default();
    let (can_pan, held) = (snapshot.can_pan(), snapshot.is_held());
    let content: AnyElement = match load {
        PictureLoad::Loading => centred(Spinner::new()),
        PictureLoad::Failed if snapshot.image().is_none() => div().into_any_element(),
        PictureLoad::Failed => failed(state, window, cx),
        PictureLoad::Ready(picture) => match snapshot.placement() {
            Some(place) => {
                let device_width = f32::from(place.size.width) * window.scale_factor();
                img(picture.for_width(device_width))
                    .absolute()
                    .left(place.origin.x)
                    .top(place.origin.y)
                    .w(place.size.width)
                    .h(place.size.height)
                    .object_fit(ObjectFit::Fill)
                    .into_any_element()
            }
            None => div().into_any_element(),
        },
    };
    let ringed = snapshot.focus_handle.is_focused(window) && window.last_input_was_keyboard();

    div()
        .id("stage")
        .role(Role::Image)
        .aria_label(alt)
        .test_support()
        .absolute()
        .inset_0()
        .overflow_hidden()
        .bg(look::ink::tray(cx))
        .when(can_pan, |this| this.grabbable(held))
        .on_mouse_down(
            MouseButton::Left,
            window.listener_for(state, |state, event: &gpui::MouseDownEvent, _, cx| {
                state.hold(event.position, cx);
            }),
        )
        .on_click(
            window.listener_for(state, |state, event: &ClickEvent, _, cx| {
                if event.click_count() == 2 {
                    state.toggle_zoom(event.position(), cx);
                }
            }),
        )
        .on_scroll(
            window.listener_for(state, |state, event: &ScrollEvent, window, cx| {
                let delta = event.delta.pixel_delta(window.line_height());
                let zooming = event.modifiers.secondary(cx) || event.modifiers.control;
                if zooming {
                    let factor = (f32::from(delta.y) / WHEEL_PER_ZOOM).exp();
                    state.zoom_about(state.scale() * factor, event.position, cx);
                }
                // A picture that shows whole, or is at its edge, lets the
                // page behind it scroll.
                if zooming || state.pan_by(delta, cx) {
                    cx.stop_propagation();
                }
            }),
        )
        .on_pinch(
            window.listener_for(state, |state, event: &PinchEvent, _, cx| {
                if event.phase == TouchPhase::Moved {
                    let scale = state.scale() * (1. + event.delta).max(0.1);
                    state.zoom_about(scale, event.position, cx);
                }
                cx.stop_propagation();
            }),
        )
        .on_prepaint({
            let state = state.clone();
            move |bounds, _, cx| state.update(cx, |state, cx| state.set_frame(bounds, cx))
        })
        .child(content)
        // Over the picture rather than a border, which would shrink the frame.
        .when(ringed, |this| {
            this.child(
                div()
                    .absolute()
                    .inset_0()
                    .border_2()
                    .border_color(cx.theme().ring),
            )
        })
        .when(held, |this| this.child(follow_pointer(state)))
}

/// Follows the pointer anywhere in the window while it holds the picture.
fn follow_pointer(state: &Entity<ImageViewerState>) -> impl IntoElement {
    let state = state.clone();
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            window.on_mouse_event({
                let state = state.clone();
                move |event: &MouseMoveEvent, phase, _, cx| {
                    if !phase.bubble() {
                        return;
                    }
                    state.update(cx, |state, cx| {
                        if event.pressed_button == Some(MouseButton::Left) {
                            state.drag_to(event.position, cx);
                        } else {
                            state.let_go(cx);
                        }
                    });
                }
            });
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                if phase.bubble() {
                    state.update(cx, |state, cx| state.let_go(cx));
                }
            });
        },
    )
    .absolute()
    .size_0()
}

fn centred(child: impl IntoElement) -> AnyElement {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .child(child)
        .into_any_element()
}

fn failed(state: &Entity<ImageViewerState>, window: &Window, cx: &App) -> AnyElement {
    centred(
        v_flex()
            .items_center()
            .gap_2()
            .child(
                Icon::new(IconName::NoImage)
                    .size_5()
                    .text_color(look::ink::muted(cx)),
            )
            .child(
                div()
                    .text_body()
                    .text_color(look::ink::subtle(cx))
                    .child(t!("ImageViewer.failed").to_string()),
            )
            .child(
                Button::new("retry")
                    .small()
                    .label(t!("ImageViewer.retry"))
                    .on_click(window.listener_for(state, |state, _, _, cx| state.retry(cx))),
            ),
    )
}

/// The caption and the zoom controls, under the picture.
fn bar(state: &Entity<ImageViewerState>, window: &Window, cx: &App) -> impl IntoElement {
    let snapshot = state.read(cx);
    let total = snapshot.images().len();
    let caption = snapshot.image().and_then(|image| image.caption.clone());
    let position: Option<SharedString> = (total > 1).then(|| {
        t!(
            "ImageViewer.position",
            current = snapshot.index() + 1,
            total = total
        )
        .into()
    });
    let percent = (snapshot.scale() * 100.).round() as i32;

    h_flex()
        .flex_none()
        .h(px(44.))
        .px_3()
        .gap_3()
        .border_t_1()
        .border_color(look::ink::hairline(cx))
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .gap_2()
                .text_body()
                .when_some(caption, |this, caption| {
                    this.child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_color(look::ink::strong(cx))
                            .child(caption),
                    )
                })
                .when_some(position, |this, position| {
                    this.child(
                        div()
                            .id("position")
                            .role(Role::Status)
                            .aria_label(position.clone())
                            .test_support()
                            .flex_none()
                            .text_color(look::ink::subtle(cx))
                            .child(position),
                    )
                }),
        )
        .child(
            h_flex()
                .flex_none()
                .gap_0p5()
                .child(
                    Button::new("zoom-out")
                        .ghost()
                        .icon(IconName::ZoomOut)
                        .tooltip(t!("ImageViewer.zoom_out"))
                        .accessibility_label(t!("ImageViewer.zoom_out"))
                        .disabled(!snapshot.can_zoom_out())
                        .on_click(window.listener_for(state, |state, _, _, cx| {
                            state.zoom_out(cx);
                        })),
                )
                .child(
                    Button::new("actual-size")
                        .ghost()
                        // Wide enough for "800%", so the row stays still.
                        .w(px(56.))
                        .label(format!("{percent}%"))
                        .accessibility_label(t!("ImageViewer.actual_size", percent = percent))
                        .disabled(!snapshot.is_loaded())
                        .on_click(window.listener_for(state, |state, _, _, cx| {
                            state.zoom_to(1., cx);
                        })),
                )
                .child(
                    Button::new("zoom-in")
                        .ghost()
                        .icon(IconName::ZoomIn)
                        .tooltip(t!("ImageViewer.zoom_in"))
                        .accessibility_label(t!("ImageViewer.zoom_in"))
                        .disabled(!snapshot.can_zoom_in())
                        .on_click(window.listener_for(state, |state, _, _, cx| {
                            state.zoom_in(cx);
                        })),
                )
                .child(
                    Button::new("fit")
                        .ghost()
                        .icon(IconName::ZoomFit)
                        .tooltip(t!("ImageViewer.fit"))
                        .accessibility_label(t!("ImageViewer.fit"))
                        .disabled(snapshot.is_fit())
                        .on_click(window.listener_for(state, |state, _, _, cx| {
                            state.zoom_to_fit(cx);
                        })),
                ),
        )
}

fn keys<E: gpui::InteractiveElement>(
    element: E,
    state: &Entity<ImageViewerState>,
    rtl: bool,
    window: &Window,
) -> E {
    /// Moves a zoomed picture, or else changes picture.
    fn arrow(
        state: &mut ImageViewerState,
        delta: Point<Pixels>,
        next: Option<bool>,
        cx: &mut gpui::Context<ImageViewerState>,
    ) {
        if state.can_pan() {
            state.pan_by(delta, cx);
            return;
        }
        match next {
            Some(true) if state.has_next() => state.show_next(cx),
            Some(false) if state.has_previous() => state.show_previous(cx),
            _ => cx.propagate(),
        }
    }

    element
        .on_action(window.listener_for(state, |state, _: &ZoomIn, _, cx| state.zoom_in(cx)))
        .on_action(window.listener_for(state, |state, _: &ZoomOut, _, cx| state.zoom_out(cx)))
        .on_action(window.listener_for(state, |state, _: &ZoomToFit, _, cx| {
            state.zoom_to_fit(cx);
        }))
        .on_action(window.listener_for(state, |state, _: &ActualSize, _, cx| {
            state.zoom_to(1., cx);
        }))
        .on_action(
            window.listener_for(state, move |state, _: &SelectLeft, _, cx| {
                arrow(state, point(KEY_PAN, px(0.)), Some(rtl), cx);
            }),
        )
        .on_action(
            window.listener_for(state, move |state, _: &SelectRight, _, cx| {
                arrow(state, point(-KEY_PAN, px(0.)), Some(!rtl), cx);
            }),
        )
        .on_action(window.listener_for(state, |state, _: &SelectUp, _, cx| {
            arrow(state, point(px(0.), KEY_PAN), None, cx);
        }))
        .on_action(window.listener_for(state, |state, _: &SelectDown, _, cx| {
            arrow(state, point(px(0.), -KEY_PAN), None, cx);
        }))
        .on_action(
            window.listener_for(state, |state, _: &SelectPageUp, _, cx| {
                state.show_previous(cx);
            }),
        )
        .on_action(
            window.listener_for(state, |state, _: &SelectPageDown, _, cx| {
                state.show_next(cx);
            }),
        )
        .on_action(window.listener_for(state, |state, _: &SelectFirst, _, cx| state.show(0, cx)))
        .on_action(window.listener_for(state, |state, _: &SelectLast, _, cx| {
            state.show(state.images().len().saturating_sub(1), cx);
        }))
}
