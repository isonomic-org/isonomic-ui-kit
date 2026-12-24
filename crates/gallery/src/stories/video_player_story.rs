// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    f32::consts::TAU,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use image::{Frame, RgbaImage};
use isonomic_ui::component::{
    v_flex,
    video_player::{
        VideoEngine, VideoError, VideoFrame, VideoInfo, VideoPlayback, VideoPlayer,
        VideoPlayerState, VideoSource, VideoStatus,
    },
};
use isonomic_ui::*;

use crate::section;

/// The size of the drawn pictures.
const SIZE: (u32, u32) = (320, 180);

const LENGTH: Duration = Duration::from_secs(12);

pub struct VideoPlayerStory {
    waves: Entity<VideoPlayerState>,
    paused: Entity<VideoPlayerState>,
    missing: Entity<VideoPlayerState>,
    still: Arc<RenderImage>,
}

impl super::Story for VideoPlayerStory {
    fn title() -> &'static str {
        "Video Player"
    }

    fn description() -> &'static str {
        "A video with controls over its picture."
    }

    fn new_view(_: &mut Window, cx: &mut App) -> Entity<impl Render> {
        cx.new(|cx| {
            let mut player = |engine: Rc<dyn VideoEngine>| {
                cx.new(|cx| VideoPlayerState::with_engine(source(), engine, cx))
            };
            let waves = player(Rc::new(Waves));
            let paused = player(Rc::new(Waves));
            let missing = player(Rc::new(Nothing));
            paused.update(cx, |paused, cx| paused.seek(Duration::from_secs(5), cx));
            Self {
                waves,
                paused,
                missing,
                still: wave(3.),
            }
        })
    }
}

impl Render for VideoPlayerStory {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap_3()
            .child(
                section("Before it plays").child(
                    VideoPlayer::new(&self.waves)
                        .accessibility_label("Waves")
                        .max_w(px(480.)),
                ),
            )
            .child(
                section("Paused, with a button to repeat")
                    .description("Starting one player pauses the other.")
                    .child(
                        VideoPlayer::new(&self.paused)
                            .accessibility_label("Waves at dusk")
                            .loop_button()
                            .max_w(px(480.)),
                    ),
            )
            .child(
                section("A video that cannot be played")
                    .description("Its still picture stays.")
                    .child(
                        VideoPlayer::new(&self.missing)
                            .poster(self.still.clone())
                            .max_w(px(480.)),
                    ),
            )
    }
}

/// The engines here draw what they show, so the file is only a name.
fn source() -> VideoSource {
    let name: std::path::PathBuf = "waves.mp4".into();
    name.into()
}

/// Has nothing to play.
struct Nothing;

impl VideoEngine for Nothing {
    fn open(&self, _: &VideoSource, _: &App) -> Result<Box<dyn VideoPlayback>, VideoError> {
        Err(VideoError::Unreadable("it is not there".into()))
    }
}

/// Draws waves that roll on, without sound.
struct Waves;

impl VideoEngine for Waves {
    fn open(&self, _: &VideoSource, _: &App) -> Result<Box<dyn VideoPlayback>, VideoError> {
        Ok(Box::new(Rolling {
            from: Duration::ZERO,
            since: None,
            shown: None,
        }))
    }
}

struct Rolling {
    /// Where it was when it last started or stood still.
    from: Duration,
    /// When it started, while it plays.
    since: Option<Instant>,
    /// The number of the picture shown last.
    shown: Option<u128>,
}

impl Rolling {
    fn position(&self) -> Duration {
        let on = self.since.map_or(Duration::ZERO, |since| since.elapsed());
        (self.from + on).min(LENGTH)
    }
}

impl VideoPlayback for Rolling {
    fn info(&self) -> Option<VideoInfo> {
        Some(VideoInfo {
            duration: LENGTH,
            ratio: SIZE.0 as f32 / SIZE.1 as f32,
        })
    }

    fn play(&mut self) {
        self.since.get_or_insert_with(Instant::now);
    }

    fn pause(&mut self) {
        self.from = self.position();
        self.since = None;
    }

    fn seek(&mut self, position: Duration) {
        self.from = position;
        self.since = self.since.map(|_| Instant::now());
    }

    fn set_volume(&mut self, _: f32) {}

    fn status(&mut self) -> VideoStatus {
        match (self.position(), self.since) {
            (LENGTH, Some(_)) => {
                self.pause();
                VideoStatus::Ended
            }
            (position, Some(_)) => VideoStatus::Playing(position),
            (position, None) => VideoStatus::Paused(position),
        }
    }

    fn frame(&mut self) -> Option<VideoFrame> {
        // Thirty pictures a second.
        let position = self.position();
        let number = position.as_millis() * 30 / 1000;
        if self.shown == Some(number) {
            return None;
        }
        self.shown = Some(number);
        Some(VideoFrame::Image(wave(position.as_secs_f32())))
    }
}

/// A picture of the waves at `time`, under a sun that goes down.
fn wave(time: f32) -> Arc<RenderImage> {
    let (width, height) = (SIZE.0 as f32, SIZE.1 as f32);
    let down = time / LENGTH.as_secs_f32();
    let sun = (width * 0.68, height * (0.25 + 0.3 * down));
    let picture = RgbaImage::from_fn(SIZE.0, SIZE.1, |x, y| {
        let (x, y) = (x as f32, y as f32);
        let mut shade = [235. - 90. * down, 200. - 90. * down, 170. - 50. * down].map(|top| {
            let fade = y / height;
            top * (1. - 0.25 * fade)
        });
        if (x - sun.0).hypot(y - sun.1) < 16. {
            shade = [255., 236., 190.];
        }
        for layer in 0..4 {
            let depth = layer as f32;
            let roll = (x / (90. - 12. * depth) * TAU / 2. + time * (0.6 + 0.35 * depth)).sin();
            if y > height * (0.55 + 0.11 * depth) + roll * (4. + 1.5 * depth) {
                let dark = 1. - 0.18 * depth - 0.3 * down;
                shade = [70., 120., 150.].map(|part| part * dark);
            }
        }
        // The window takes blue first.
        let [red, green, blue] = shade.map(|part| part.clamp(0., 255.) as u8);
        image::Rgba([blue, green, red, 255])
    });
    Arc::new(RenderImage::new([Frame::new(picture)]))
}
