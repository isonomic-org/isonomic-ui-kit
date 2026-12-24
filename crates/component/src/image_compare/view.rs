// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{rc::Rc, sync::Arc};

use gpui::{
    AnyElement, App, AppContext as _, Bounds, ContentMask, Context, ElementId, Entity, FocusHandle,
    ImageSource, InteractiveElement as _, IntoElement, Length, ObjectFit, ParentElement as _,
    Pixels, Refineable as _, RenderOnce, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, StyledImage as _, Subscription, Window, canvas, div, img, point,
    prelude::FluentBuilder as _, px, relative, size,
};
use isonomic_ui_base::{
    LayoutDirection, Slider as BaseSlider, SliderIndicator, SliderTrack,
    slider::{SliderEvent, SliderState},
};
use rust_i18n::t;

use crate::{
    ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, TextRole as _, look,
    picture::{Picture, PictureCache, PictureLoad},
    spinner::Spinner,
};

/// The width of the line between the pictures.
const LINE: Pixels = px(2.);

/// The diameter of the knob on the line.
const KNOB: Pixels = px(28.);

/// A side narrower than this share of the frame does not show its label.
const ROOM_FOR_LABEL: f32 = 0.2;

type ChangeHandler = Rc<dyn Fn(&f32, &mut Window, &mut App)>;

struct Side {
    source: ImageSource,
    alt: SharedString,
}

/// Two pictures in one frame with a line to drag between them.
///
/// The first picture shows before the line and the second after it, both in
/// the same place, so what changed between them stands out as the line moves.
/// Drag anywhere in the frame, or press where the line should go. With the
/// keyboard: the arrow keys, Page Up, Page Down, Home and End.
///
/// The frame has the shape of the first picture unless
/// [`ImageCompare::ratio`] gives another; both pictures are cropped to fill it.
#[derive(IntoElement)]
pub struct ImageCompare {
    id: ElementId,
    before: Side,
    after: Side,
    labels: Option<(SharedString, SharedString)>,
    ratio: Option<f32>,
    default_position: f32,
    accessibility_label: Option<SharedString>,
    on_change: Option<ChangeHandler>,
    style: StyleRefinement,
}

impl ImageCompare {
    /// Compares `before` with `after`. Each comes with a description for
    /// screen readers.
    pub fn new(
        id: impl Into<ElementId>,
        before: (impl Into<ImageSource>, impl Into<SharedString>),
        after: (impl Into<ImageSource>, impl Into<SharedString>),
    ) -> Self {
        Self {
            id: id.into(),
            before: Side {
                source: before.0.into(),
                alt: before.1.into(),
            },
            after: Side {
                source: after.0.into(),
                alt: after.1.into(),
            },
            labels: None,
            ratio: None,
            default_position: 0.5,
            accessibility_label: None,
            on_change: None,
            style: StyleRefinement::default(),
        }
    }

    /// Words over the corners of the two pictures, such as "Before" and
    /// "After".
    pub fn labels(
        mut self,
        before: impl Into<SharedString>,
        after: impl Into<SharedString>,
    ) -> Self {
        self.labels = Some((before.into(), after.into()));
        self
    }

    /// How many times as wide as high the frame is. Give it when the pictures'
    /// shape is known: the frame is otherwise square until the first picture is
    /// loaded.
    pub fn ratio(mut self, ratio: f32) -> Self {
        self.ratio = Some(ratio).filter(|ratio| ratio.is_finite() && *ratio > 0.);
        self
    }

    /// Where the line starts, from 0 to 1. Default the middle.
    pub fn default_position(mut self, position: f32) -> Self {
        if position.is_finite() {
            self.default_position = position.clamp(0., 1.);
        }
        self
    }

    /// Name the control for screen readers. By default it names both pictures.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Called with where the line is, from 0 to 1, when the person moves it.
    pub fn on_change(mut self, handler: impl Fn(&f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl Styled for ImageCompare {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// What a comparison keeps between frames.
struct Mount {
    slider: Entity<SliderState>,
    cache: Entity<PictureCache>,
    focus_handle: FocusHandle,
    on_change: Option<ChangeHandler>,
    _subscriptions: [Subscription; 3],
}

impl Mount {
    fn new(position: f32, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // In hundredths, which is how a screen reader says it, without steps.
        let slider = cx.new(|_| {
            SliderState::new()
                .min(0.)
                .max(100.)
                .step(0.)
                .default_value(position * 100.)
        });
        let cache = PictureCache::new(cx);
        Self {
            _subscriptions: [
                cx.observe(&slider, |_, _, cx| cx.notify()),
                cx.observe(&cache, |_, _, cx| cx.notify()),
                cx.subscribe_in(&slider, window, |this, _, event, window, cx| {
                    if let (SliderEvent::Change(value), Some(on_change)) =
                        (event, this.on_change.clone())
                    {
                        let position = value.end() / 100.;
                        // The handler may draw this again, so not from inside.
                        window.defer(cx, move |window, cx| on_change(&position, window, cx));
                    }
                }),
            ],
            slider,
            cache,
            focus_handle: cx.focus_handle(),
            on_change: None,
        }
    }
}

impl RenderOnce for ImageCompare {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let mount = window.use_keyed_state(
            ElementId::NamedChild(Arc::new(self.id.clone()), "compare".into()),
            cx,
            |window, cx| Mount::new(self.default_position, window, cx),
        );
        let (slider, focus_handle, before, after) = mount.update(cx, |mount, cx| {
            mount.on_change = self.on_change;
            let (before, after) = mount.cache.update(cx, |cache, cx| {
                let sources = [&self.before.source, &self.after.source];
                cache.keep_only(sources, window, cx);
                (
                    cache.load(sources[0], window, cx),
                    cache.load(sources[1], window, cx),
                )
            });
            (
                mount.slider.clone(),
                mount.focus_handle.clone(),
                before,
                after,
            )
        });

        let ratio = self.ratio.or_else(|| match &before {
            PictureLoad::Ready(Picture { pixels, .. }) if pixels.width * pixels.height > 0. => {
                Some(pixels.width / pixels.height)
            }
            _ => None,
        });
        let label = self.accessibility_label.unwrap_or_else(|| {
            t!(
                "ImageCompare.label",
                before = self.before.alt,
                after = self.after.alt
            )
            .to_string()
            .into()
        });
        let position = slider.read(cx).percentage().end;
        let rtl = LayoutDirection::global(cx).is_rtl();
        // Every layer is as round as the frame.
        let corners = {
            let mut corners = StyleRefinement::default().rounded(cx.theme().radius_lg);
            corners.corner_radii.refine(&self.style.corner_radii);
            corners
        };
        let loading =
            matches!(before, PictureLoad::Loading) || matches!(after, PictureLoad::Loading);
        let ringed = focus_handle.is_focused(window) && window.last_input_was_keyboard();

        let pictures = div()
            .absolute()
            .inset_0()
            .map(|this| match loading {
                true => this
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(Spinner::new()),
                false => this
                    .child(side(before, true, position, rtl, &corners, cx))
                    .child(side(after, false, position, rtl, &corners, cx)),
            })
            .when_some(self.labels.filter(|_| !loading), |this, (before, after)| {
                this.when(position >= ROOM_FOR_LABEL, |this| {
                    this.child(at_start(corner_label(before, cx), px(10.), rtl))
                })
                .when(position <= 1. - ROOM_FOR_LABEL, |this| {
                    this.child(at_start(corner_label(after, cx), px(10.), !rtl))
                })
            });

        // An empty child holds the shape and the rest lies over it. With the
        // ratio on the element itself, a row or a column that shrinks it would
        // not keep the shape, and a height limit would change the width.
        let has_height = self.style.size.height.is_some() || self.style.min_size.height.is_some();
        div()
            .id(self.id)
            .w_full()
            .flex()
            .flex_col()
            .refine_style(&corners)
            .refine_style(&self.style)
            .child(
                div()
                    .relative()
                    .w_full()
                    // Takes up a height that is set, and gives way to a limit.
                    .when(has_height, |this| this.flex_grow(1.))
                    .flex_shrink(1.)
                    .min_h_0()
                    .overflow_hidden()
                    .refine_style(&corners)
                    .bg(cx.theme().muted)
                    .child(div().w_full().aspect_ratio(ratio.unwrap_or(1.)))
                    .child(
                        BaseSlider::new(&slider)
                            .track_focus(&focus_handle.tab_stop(true))
                            .accessibility_label(label)
                            .absolute()
                            .inset_0()
                            .child(
                                SliderTrack::new(&slider)
                                    .group("compare")
                                    .relative()
                                    .size_full()
                                    .refine_style(&corners)
                                    .overflow_hidden()
                                    .cursor_ew_resize()
                                    .child(
                                        SliderIndicator::new(&slider)
                                            .absolute()
                                            .inset_0()
                                            .child(pictures)
                                            .child(line(position, rtl, cx)),
                                    )
                                    .when(ringed, |this| {
                                        this.child(
                                            div()
                                                .absolute()
                                                .inset_0()
                                                .refine_style(&corners)
                                                .border_2()
                                                .border_color(cx.theme().ring),
                                        )
                                    }),
                            ),
                    ),
            )
    }
}

/// The part of `frame` on one side of the line.
fn part(frame: Bounds<Pixels>, first: bool, position: f32, rtl: bool) -> Bounds<Pixels> {
    // The first side is on the left, or on the right in a layout that reads
    // that way.
    let left = first != rtl;
    let split = frame.size.width * if rtl { 1. - position } else { position };
    if left {
        Bounds::new(frame.origin, size(split, frame.size.height))
    } else {
        Bounds::new(
            point(frame.left() + split, frame.top()),
            size(frame.size.width - split, frame.size.height),
        )
    }
}

/// One of the pictures, filling the frame and showing on its side only.
fn side(
    load: PictureLoad,
    first: bool,
    position: f32,
    rtl: bool,
    corners: &StyleRefinement,
    cx: &App,
) -> AnyElement {
    let picture = match load {
        PictureLoad::Ready(picture) => picture,
        PictureLoad::Loading | PictureLoad::Failed => {
            return div()
                .absolute()
                .top_0()
                .bottom_0()
                .map(|this| match first {
                    true => at_start(this, px(0.), rtl).w(relative(position)),
                    false => at_start(this, px(0.), !rtl).w(relative(1. - position)),
                })
                .overflow_hidden()
                .flex()
                .items_center()
                .justify_center()
                .text_color(look::ink::subtle(cx))
                .child(Icon::new(IconName::NoImage).large())
                .into_any_element();
        }
    };
    let corners = corners.clone();
    canvas(
        move |frame, window, cx| {
            let pixels = picture.pixels;
            let ratio = pixels.width / pixels.height.max(1.);
            let width = f32::from(frame.size.width).max(f32::from(frame.size.height) * ratio);
            let image = picture.for_width(width * window.scale_factor());
            let mut element = img(image.clone())
                // An animation keeps its place under this id.
                .id(("picture", image.id.0))
                .w(frame.size.width)
                .h(frame.size.height)
                .refine_style(&corners)
                .object_fit(ObjectFit::Cover)
                .into_any_element();
            element.prepaint_as_root(frame.origin, frame.size.into(), window, cx);
            element
        },
        move |frame, mut element, window, cx| {
            let bounds = part(frame, first, position, rtl);
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                element.paint(window, cx);
            });
        },
    )
    .absolute()
    .inset_0()
    .size_full()
    .into_any_element()
}

/// Puts `element` this far from the side the first picture is on.
fn at_start(element: gpui::Div, offset: impl Into<Length> + Clone, rtl: bool) -> gpui::Div {
    match rtl {
        true => element.right(offset),
        false => element.left(offset),
    }
}

fn corner_label(text: SharedString, cx: &App) -> gpui::Div {
    div()
        .absolute()
        .bottom(px(10.))
        .max_w(relative(0.4))
        .px_2()
        .py_0p5()
        .rounded(cx.theme().radius)
        .bg(cx.theme().background.opacity(0.85))
        .text_color(cx.theme().foreground)
        .text_caption()
        .truncate()
        .child(text)
}

/// The line between the pictures and the knob on it.
fn line(position: f32, rtl: bool, cx: &App) -> gpui::Div {
    // The same in light and dark: it lies on pictures, not on the page.
    let (fill, ink) = match cx.theme().mode.is_dark() {
        true => (cx.theme().foreground, cx.theme().background),
        false => (cx.theme().background, cx.theme().foreground),
    };
    at_start(div().absolute(), relative(position), rtl)
        .top_0()
        .bottom_0()
        .w(px(0.))
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(-LINE / 2.)
                .w(LINE)
                .bg(fill)
                .shadow(look::surface::knob(cx)),
        )
        .child(
            div()
                .id("knob")
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .size(KNOB)
                .rounded_full()
                .bg(fill)
                .text_color(ink.opacity(0.7))
                .shadow(look::surface::knob(cx))
                .group_hover("compare", |style| style.text_color(ink))
                .group_active("compare", |style| style.bg(fill.opacity(0.85)))
                .child(Icon::new(IconName::ChevronLeft).xsmall())
                .child(Icon::new(IconName::ChevronRight).xsmall()),
        )
}

#[cfg(test)]
pub(super) fn part_for_test(first: bool, position: f32, rtl: bool) -> (f32, f32) {
    let frame = Bounds::new(point(px(10.), px(0.)), size(px(200.), px(100.)));
    let part = part(frame, first, position, rtl);
    (part.left().into(), part.right().into())
}
