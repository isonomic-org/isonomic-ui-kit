// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::{
    AnyElement, App, Entity, ImageSource, InteractiveElement as _, IntoElement, ObjectFit,
    ParentElement as _, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, StyledImage as _, Window, canvas, div, img,
    prelude::FluentBuilder as _, px,
};
use isonomic_ui_base::{LayoutDirection, TestSupportExt as _};
use rust_i18n::t;

use super::{
    CONTEXT, SeekBack, SeekForward, SeekLeft, SeekRight, Toggle, VideoError, VideoFrame,
    VideoPlayerState,
};
use crate::ThemeStyled as _;
use crate::{
    ActiveTheme as _, Icon, IconName, Selectable as _, Sizable as _, StyledExt as _, TextRole as _,
    audio_player::time::{clock, spoken},
    button::{Button, ButtonVariants as _},
    h_flex, look, now_playing,
    slider::Slider,
};

/// The shape of a video until its own is known.
const RATIO: f32 = 16. / 9.;

/// The diameter of the button on a still picture.
const START: Pixels = px(56.);

/// The space between the controls and the edges of the picture.
const INSET: Pixels = px(8.);

/// A video to play: its picture, with controls over it.
///
/// It is as wide as its container and has the shape of the video. Press the
/// picture to play or pause. The controls hide while the video plays and the
/// pointer rests or is elsewhere.
#[derive(IntoElement)]
pub struct VideoPlayer {
    state: Entity<VideoPlayerState>,
    label: Option<SharedString>,
    poster: Option<ImageSource>,
    loop_button: bool,
    style: StyleRefinement,
}

impl VideoPlayer {
    /// A player for `state`.
    pub fn new(state: &Entity<VideoPlayerState>) -> Self {
        Self {
            state: state.clone(),
            label: None,
            poster: None,
            loop_button: false,
            style: StyleRefinement::default(),
        }
    }

    /// Name the video for screen readers, such as "Waves at dusk".
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The still picture to show until the video plays, and where it cannot.
    /// Without one the video's first picture shows.
    pub fn poster(mut self, poster: impl Into<ImageSource>) -> Self {
        self.poster = Some(poster.into());
        self
    }

    /// Show a button that makes the video start over at its end.
    pub fn loop_button(mut self) -> Self {
        self.loop_button = true;
        self
    }
}

impl Styled for VideoPlayer {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for VideoPlayer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let still = self.poster.is_some();
        now_playing::redraw_with(&self.state, window, cx);
        self.state
            .update(cx, |state, cx| state.move_slider(window, cx));
        let state = self.state.read(cx);
        let label = self
            .label
            .unwrap_or_else(|| t!("VideoPlayer.label").to_string().into());
        let ratio = state.loaded_info().map_or(RATIO, |info| info.ratio);
        let failed = state.error().is_some();
        let playing = state.is_playing();
        // Its own picture takes over once it was played.
        let picture = match (state.frame(), self.poster) {
            (Some(frame), None) => Some(draw(frame, ratio)),
            (Some(frame), Some(_)) if state.is_started() && !failed => Some(draw(frame, ratio)),
            (_, Some(poster)) => Some(
                img(poster)
                    .size_full()
                    .object_fit(ObjectFit::Contain)
                    .into_any_element(),
            ),
            (None, None) => None,
        };
        let controls = state.is_started().then(|| {
            let seen = !playing
                || state.is_scrubbing()
                || state.is_pointed(cx)
                || (window.last_input_was_keyboard()
                    && state.controls.contains_focused(window, cx));
            controls(
                &self.state,
                label.clone(),
                self.loop_button,
                seen,
                window,
                cx,
            )
        });

        div()
            .id(("video-player", self.state.entity_id()))
            .test_support()
            .role(Role::Group)
            .aria_label(label)
            .relative()
            .w_full()
            .aspect_ratio(ratio)
            .overflow_hidden()
            .bg(cx.theme().muted)
            .refine_style(&self.style)
            .on_mouse_move(window.listener_for(&self.state, |state, _, _, cx| {
                state.point_at_controls(false, cx);
            }))
            .on_hover(
                window.listener_for(&self.state, |state, inside: &bool, _, cx| {
                    state.point(*inside, cx);
                }),
            )
            .child(watch(&self.state, still))
            .children(picture.map(|picture| div().absolute().inset_0().child(picture)))
            .map(|this| match failed {
                true => this.child(cannot_play(&self.state, window, cx)),
                false => this
                    .child(press(&self.state, playing, controls.is_none(), window, cx))
                    .children(controls),
            })
    }
}

/// Tells the state when the person can see the player: a player that is scrolled
/// out of sight is drawn too.
fn watch(state: &Entity<VideoPlayerState>, still: bool) -> impl IntoElement + use<> {
    let state = state.clone();
    canvas(
        move |bounds, window, cx| {
            let seen = window.content_mask().bounds.intersect(&bounds);
            if seen.size.width > px(0.) && seen.size.height > px(0.) {
                // A change that is made while the window draws would not show.
                window.defer(cx, move |window, cx| {
                    state.update(cx, |state, cx| state.seen(still, window, cx));
                });
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
}

#[cfg_attr(not(target_os = "macos"), allow(unused_variables))]
fn draw(frame: &VideoFrame, ratio: f32) -> AnyElement {
    match frame {
        // Not every buffer has the shape its picture is shown in.
        #[cfg(target_os = "macos")]
        VideoFrame::Surface(gpui::SurfaceSource::Surface(buffer)) => {
            let buffer = buffer.clone();
            canvas(
                move |bounds, _, _| fit(bounds, ratio),
                move |_, bounds, window, _| window.paint_surface(bounds, buffer),
            )
            .size_full()
            .into_any_element()
        }
        #[cfg(not(target_os = "macos"))]
        VideoFrame::Surface(_) => div().into_any_element(),
        VideoFrame::Image(image) => img(image.clone())
            .size_full()
            .object_fit(ObjectFit::Contain)
            .into_any_element(),
    }
}

/// The largest place of this `ratio` in the middle of `bounds`.
#[cfg(any(target_os = "macos", test))]
fn fit(bounds: gpui::Bounds<Pixels>, ratio: f32) -> gpui::Bounds<Pixels> {
    let width = bounds.size.width.min(bounds.size.height * ratio);
    gpui::Bounds::centered_at(bounds.center(), gpui::size(width, width / ratio))
}

/// The whole picture is a button. Before the first play it says so.
fn press(
    state: &Entity<VideoPlayerState>,
    playing: bool,
    first: bool,
    window: &mut Window,
    cx: &App,
) -> AnyElement {
    let name = match playing {
        true => t!("AudioPlayer.pause"),
        false => t!("AudioPlayer.play"),
    };
    div()
        .id("picture")
        .test_support()
        .role(Role::Button)
        .aria_label(name)
        // Later the time line takes the keyboard.
        .when(first, |this| {
            this.track_focus(&state.read(cx).focus_handle.clone().tab_stop(true))
        })
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|style| style.bg(look::ink::wash(cx)))
        .active(|style| style.bg(look::ink::wash_strong(cx)))
        .focus_visible(|style| style.border_2().border_color(cx.theme().ring))
        .on_click(window.listener_for(state, |state, _, _, cx| state.toggle(cx)))
        .when(first, |this| {
            this.child(
                div()
                    .size(START)
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full_style(cx)
                    .bg(cx.theme().popover)
                    .text_color(cx.theme().popover_foreground)
                    .shadow(look::surface::floating(cx))
                    .child(Icon::new(IconName::Play).large()),
            )
            .children(state.read(cx).duration().map(|duration| {
                div()
                    .absolute()
                    .bottom(INSET)
                    .right(INSET)
                    .px_1()
                    .rounded(cx.theme().radius)
                    .bg(cx.theme().popover)
                    .text_color(cx.theme().popover_foreground)
                    .text_caption()
                    .font_family(cx.theme().mono_font_family.clone())
                    .child(clock(duration))
            }))
        })
        .into_any_element()
}

fn panel(cx: &App) -> gpui::Div {
    h_flex()
        .absolute()
        .bottom(INSET)
        .left(INSET)
        .right(INSET)
        .px_2()
        .py_1()
        .gap_2()
        .rounded(cx.theme().radius)
        .bg(cx.theme().popover)
        .text_color(cx.theme().popover_foreground)
        .shadow(look::surface::floating(cx))
}

fn controls(
    entity: &Entity<VideoPlayerState>,
    label: SharedString,
    loop_button: bool,
    seen: bool,
    window: &mut Window,
    cx: &App,
) -> AnyElement {
    let state = entity.read(cx);
    let playing = state.is_playing();
    let muted = state.is_muted();
    let looping = state.is_looping();
    let duration = state.duration();
    let position = state.position();
    let time = match duration {
        Some(duration) => format!("{} / {}", clock(position), clock(duration)),
        None => clock(position),
    };
    let digits = duration.map_or(4, |duration| clock(duration).len());

    panel(cx)
        .id("controls")
        .track_focus(&state.controls)
        // Hidden, it still takes the keyboard, which brings it back.
        .when(!seen, |this| this.opacity(0.))
        .occlude()
        // Over them the pointer has left the picture.
        .on_hover(window.listener_for(entity, |state, inside: &bool, _, cx| {
            state.point_at_controls(*inside, cx);
        }))
        .child(
            Button::new("play")
                .ghost()
                .small()
                .icon(if playing {
                    IconName::Pause
                } else {
                    IconName::Play
                })
                .accessibility_label(if playing {
                    t!("AudioPlayer.pause")
                } else {
                    t!("AudioPlayer.play")
                })
                .on_click(window.listener_for(entity, |state, _, _, cx| state.toggle(cx))),
        )
        .child(timeline(entity, label, window, cx))
        .child(
            div()
                .flex_none()
                .min_w(px((digits * 2 + 3) as f32 * 7.))
                .text_caption()
                .font_family(cx.theme().mono_font_family.clone())
                .text_color(look::ink::muted(cx))
                .text_right()
                .child(time),
        )
        .child(
            Button::new("mute")
                .ghost()
                .small()
                .icon(if muted {
                    IconName::VolumeMute
                } else {
                    IconName::VolumeUp
                })
                .accessibility_label(if muted {
                    t!("AudioPlayer.unmute")
                } else {
                    t!("AudioPlayer.mute")
                })
                .on_click(window.listener_for(entity, |state, _, _, cx| state.toggle_muted(cx))),
        )
        .when(loop_button, |this| {
            this.child(
                Button::new("loop")
                    .ghost()
                    .small()
                    .icon(IconName::Repeat)
                    .selected(looping)
                    .accessibility_label(t!("VideoPlayer.loop"))
                    .on_click(window.listener_for(entity, |state, _, _, cx| {
                        state.set_looping(!state.is_looping(), cx);
                    })),
            )
        })
        .into_any_element()
}

/// The line to seek in, once the video's length is known.
fn timeline(
    entity: &Entity<VideoPlayerState>,
    label: SharedString,
    window: &mut Window,
    cx: &App,
) -> AnyElement {
    let state = entity.read(cx);
    let frame = div().flex_1().min_w_0();
    let (Some(slider), Some(duration)) = (&state.seek_slider, state.duration()) else {
        return frame.into_any_element();
    };
    let rtl = LayoutDirection::global(cx).is_rtl();
    let key = |forward: bool| {
        let state = entity.clone();
        move |cx: &mut App| {
            state.update(cx, |state, cx| state.step(forward, cx));
        }
    };
    let (left, right, on, back) = (key(rtl), key(!rtl), key(true), key(false));
    frame
        .key_context(CONTEXT)
        .on_action(move |_: &SeekLeft, _, cx| left(cx))
        .on_action(move |_: &SeekRight, _, cx| right(cx))
        .on_action(move |_: &SeekForward, _, cx| on(cx))
        .on_action(move |_: &SeekBack, _, cx| back(cx))
        .on_action(window.listener_for(entity, |state, _: &Toggle, _, cx| state.toggle(cx)))
        .child(
            Slider::new(slider)
                .track_focus(&state.focus_handle)
                .accessibility_label(label)
                .accessibility_value(spoken(state.position(), duration)),
        )
        .into_any_element()
}

/// What stands over the still picture of a video that does not play.
fn cannot_play(state: &Entity<VideoPlayerState>, window: &mut Window, cx: &App) -> AnyElement {
    panel(cx)
        .text_body()
        .child(Icon::new(IconName::WarningAlt).small())
        .child(
            div()
                .id("failed")
                .test_support()
                .role(Role::Label)
                .aria_label(t!("VideoPlayer.failed"))
                .flex_1()
                .min_w_0()
                .truncate()
                .child(t!("VideoPlayer.failed").to_string()),
        )
        // Without an engine there is nothing to try.
        .when(
            state.read(cx).error() != Some(&VideoError::NoEngine),
            |this| {
                this.child(
                    Button::new("retry")
                        .ghost()
                        .small()
                        .label(t!("AudioPlayer.retry"))
                        .on_click(window.listener_for(state, |state, _, _, cx| state.retry(cx))),
                )
            },
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, point, size};

    use super::*;

    #[test]
    fn a_picture_fits_in_the_middle() {
        let bounds = Bounds::new(point(px(10.), px(0.)), size(px(400.), px(100.)));
        let wide = fit(bounds, 2.);
        assert_eq!(wide.size, size(px(200.), px(100.)));
        assert_eq!(wide.origin, point(px(110.), px(0.)));
        assert_eq!(fit(bounds, 8.).size, size(px(400.), px(50.)));
    }
}
