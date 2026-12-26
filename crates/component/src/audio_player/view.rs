// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::{
    AnyElement, App, Bounds, Entity, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, canvas, div, fill, point, prelude::FluentBuilder as _, px,
    size,
};
use isonomic_ui_base::{
    LayoutDirection, Slider as BaseSlider, SliderIndicator, SliderTrack, TestSupportExt as _,
};
use rust_i18n::t;

use super::{
    AudioError, AudioPlayerState, CONTEXT, SeekBack, SeekForward, SeekLeft, SeekRight, Toggle,
    time::{clock, spoken},
};
use crate::{
    ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, TextRole as _,
    button::{Button, ButtonVariants as _},
    h_flex, look, now_playing,
    slider::Slider,
};

/// The width of one bar of the waveform and the space after it.
const BAR: Pixels = px(3.);
const GAP: Pixels = px(2.);

/// The height of the waveform.
const HEIGHT: Pixels = px(36.);

/// The width of the volume slider.
const VOLUME_WIDTH: Pixels = px(72.);

/// A sound to play: a button, its waveform to see and to seek in, and the time.
///
/// Press or drag on the waveform to go to a place. With the keyboard on the
/// waveform, the arrow keys go five seconds back or on, Home and End go to the
/// ends, and Space plays or pauses.
#[derive(IntoElement)]
pub struct AudioPlayer {
    state: Entity<AudioPlayerState>,
    label: Option<SharedString>,
    volume: bool,
    style: StyleRefinement,
}

impl AudioPlayer {
    /// A player for `state`.
    pub fn new(state: &Entity<AudioPlayerState>) -> Self {
        Self {
            state: state.clone(),
            label: None,
            volume: false,
            style: StyleRefinement::default(),
        }
    }

    /// Name the sound for screen readers, such as "Water and birds".
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Show a mute button and a volume slider.
    pub fn volume(mut self) -> Self {
        self.volume = true;
        self
    }
}

impl Styled for AudioPlayer {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for AudioPlayer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        now_playing::redraw_with(&self.state, window, cx);
        self.state.update(cx, |state, cx| state.load(window, cx));
        let label = self
            .label
            .unwrap_or_else(|| t!("AudioPlayer.label").to_string().into());
        let row = h_flex()
            .id(("audio-player", self.state.entity_id()))
            .test_support()
            .role(Role::Group)
            .aria_label(label.clone())
            .w_full()
            .gap_3()
            .items_center()
            .refine_style(&self.style);
        if self.state.read(cx).error().is_some() {
            return row.child(failed(&self.state, window, cx));
        }

        let state = self.state.read(cx);
        let playing = state.is_playing();
        let position = clock(state.position());
        let duration = state.duration().map(clock);
        // As wide as it gets, so the waveform does not move as time passes.
        let digits = duration.as_ref().map_or(4, String::len);
        let time = match &duration {
            Some(duration) => format!("{position} / {duration}"),
            None => position,
        };
        let waveform = waveform(&self.state, label, window, cx);
        let volume = self.volume.then(|| volume(&self.state, window, cx));

        row.child(
            Button::new("play")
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
                .on_click(window.listener_for(&self.state, |state, _, _, cx| {
                    state.toggle(cx);
                })),
        )
        .child(waveform)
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
        .children(volume)
    }
}

/// What stands in for a sound that does not play.
fn failed(state: &Entity<AudioPlayerState>, window: &mut Window, cx: &App) -> AnyElement {
    h_flex()
        .w_full()
        .h(HEIGHT)
        .gap_2()
        .text_body()
        .text_color(look::ink::muted(cx))
        .child(Icon::new(IconName::WarningAlt).small())
        .child(
            div()
                .id("failed")
                .role(Role::Label)
                .aria_label(t!("AudioPlayer.failed"))
                .flex_1()
                .min_w_0()
                .truncate()
                .child(t!("AudioPlayer.failed").to_string()),
        )
        // Without an engine there is nothing to try.
        .when(
            state.read(cx).error() != Some(&AudioError::NoEngine),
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

fn volume(state: &Entity<AudioPlayerState>, window: &mut Window, cx: &App) -> AnyElement {
    let muted = state.read(cx).is_muted(cx);
    h_flex()
        .flex_none()
        .gap_1()
        .child(
            Button::new("mute")
                .ghost()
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
                .on_click(window.listener_for(state, |state, _, window, cx| {
                    state.toggle_muted(window, cx);
                })),
        )
        .child(
            Slider::new(&state.read(cx).volume_slider)
                .accessibility_label(t!("AudioPlayer.volume"))
                .w(VOLUME_WIDTH),
        )
        .into_any_element()
}

/// The waveform, which is a slider once the sound's length is known.
fn waveform(
    entity: &Entity<AudioPlayerState>,
    label: SharedString,
    window: &mut Window,
    cx: &App,
) -> AnyElement {
    let state = entity.read(cx);
    let summary = state.loaded_summary();
    let levels = summary.map(|summary| summary.levels.clone());
    let duration = state.duration().unwrap_or_default();
    let played = match duration.as_secs_f32() {
        length if length > 0. => state.position().as_secs_f32() / length,
        _ => 0.,
    };
    let rtl = LayoutDirection::global(cx).is_rtl();
    let (front, back) = (cx.theme().primary, look::ink::faint_mark(cx));
    let bars = canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let levels = levels.as_deref().unwrap_or_default();
            for (rect, at) in bars(bounds, levels, rtl) {
                let colour = if at < played { front } else { back };
                paint_bar(rect, colour, window);
            }
        },
    )
    .absolute()
    .inset_0()
    .size_full();
    let frame = div().flex_1().min_w_0().h(HEIGHT).relative();
    let Some(slider) = &state.seek_slider else {
        return frame.child(bars).into_any_element();
    };

    let ringed = state.focus_handle.is_focused(window) && window.last_input_was_keyboard();
    let key = |forward: bool| {
        let state = entity.clone();
        move |cx: &mut App| {
            state.update(cx, |state, cx| state.step(forward, cx));
        }
    };
    let (left, right, on, back_by) = (key(rtl), key(!rtl), key(true), key(false));
    frame
        .key_context(CONTEXT)
        .on_action(move |_: &SeekLeft, _, cx| left(cx))
        .on_action(move |_: &SeekRight, _, cx| right(cx))
        .on_action(move |_: &SeekForward, _, cx| on(cx))
        .on_action(move |_: &SeekBack, _, cx| back_by(cx))
        .on_action(window.listener_for(entity, |state, _: &Toggle, _, cx| {
            state.toggle(cx);
        }))
        .child(
            BaseSlider::new(slider)
                .track_focus(&state.focus_handle.clone().tab_stop(true))
                .accessibility_label(label)
                .accessibility_value(spoken(state.position(), duration))
                .size_full()
                .child(
                    SliderTrack::new(slider)
                        .relative()
                        .size_full()
                        .rounded(cx.theme().radius)
                        .cursor_pointer()
                        .map(|track| match state.is_scrubbing() {
                            true => track.bg(look::ink::wash_strong(cx)),
                            false => track.hover(|style| style.bg(look::ink::wash(cx))),
                        })
                        .child(
                            SliderIndicator::new(slider)
                                .absolute()
                                .inset_0()
                                .child(bars),
                        )
                        .when(ringed, |this| {
                            this.child(
                                div()
                                    .absolute()
                                    .inset_0()
                                    .rounded(cx.theme().radius)
                                    .border_2()
                                    .border_color(cx.theme().ring),
                            )
                        }),
                ),
        )
        .into_any_element()
}

fn paint_bar(rect: Bounds<Pixels>, colour: Hsla, window: &mut Window) {
    window.paint_quad(fill(rect, colour).corner_radii(BAR / 2.));
}

/// The bars that fit in `bounds`, each with its place in the sound from 0 to
/// 1. Each is as high as the loudest level it stands for, and a dot where it is
/// silent.
fn bars(bounds: Bounds<Pixels>, levels: &[f32], rtl: bool) -> Vec<(Bounds<Pixels>, f32)> {
    let pitch = BAR + GAP;
    let count = ((bounds.size.width + GAP) / pitch).floor().max(0.) as usize;
    let middle = bounds.center().y;
    (0..count)
        .map(|ix| {
            let from = ix * levels.len() / count;
            let to = ((ix + 1) * levels.len()).div_ceil(count).min(levels.len());
            let level = levels[from..to]
                .iter()
                .fold(0f32, |loudest, level| loudest.max(*level))
                .clamp(0., 1.);
            let height = (bounds.size.height * level).max(BAR);
            let offset = pitch * ix as f32;
            let left = match rtl {
                true => bounds.right() - offset - BAR,
                false => bounds.left() + offset,
            };
            let rect = Bounds::new(point(left, middle - height / 2.), size(BAR, height));
            (rect, (ix as f32 + 0.5) / count as f32)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bars_fill_the_width_and_keep_the_loudest_level() {
        let bounds = Bounds::new(point(px(10.), px(0.)), size(px(48.), px(40.)));
        let mut levels = vec![0.; 100];
        levels[37] = 0.5;
        let left = bars(bounds, &levels, false);
        assert_eq!(left.len(), 10);
        assert_eq!(left[0].0.left(), px(10.));
        assert_eq!(left[9].0.right(), px(58.));
        assert_eq!(left[3].0.size.height, px(20.));
        assert_eq!(left[4].0.size.height, BAR);
        let right = bars(bounds, &levels, true);
        assert_eq!(right[0].0.right(), px(58.));
        assert_eq!(right[9].0.left(), px(10.));
    }

    #[test]
    fn few_levels_or_none_still_give_bars() {
        let bounds = Bounds::new(point(px(0.), px(0.)), size(px(48.), px(40.)));
        assert!(
            bars(bounds, &[], false)
                .iter()
                .all(|(rect, _)| rect.size.height == BAR)
        );
        assert!(
            bars(bounds, &[1., 1.], false)
                .iter()
                .all(|(rect, _)| rect.size.height == px(40.))
        );
        let none = Bounds::new(point(px(0.), px(0.)), size(px(0.), px(40.)));
        assert!(bars(none, &[1.], false).is_empty());
    }
}
