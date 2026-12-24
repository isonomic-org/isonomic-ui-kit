// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::f32::consts::TAU;

use isonomic_ui::component::{
    audio_player::{AudioPlayer, AudioPlayerState, AudioSource},
    v_flex,
};
use isonomic_ui::*;

use crate::section;

pub struct AudioPlayerStory {
    chimes: Entity<AudioPlayerState>,
    pulse: Entity<AudioPlayerState>,
    missing: Entity<AudioPlayerState>,
}

impl super::Story for AudioPlayerStory {
    fn title() -> &'static str {
        "Audio Player"
    }

    fn description() -> &'static str {
        "A sound with its waveform to see and to seek in."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        cx.new(|cx| {
            let mut player =
                |source: AudioSource| cx.new(|cx| AudioPlayerState::new(source, window, cx));
            Self {
                chimes: player(chimes()),
                pulse: player(pulse()),
                missing: player(std::path::Path::new("missing.wav").into()),
            }
        })
    }
}

impl Render for AudioPlayerStory {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap_3()
            .child(
                section("Sound").child(
                    AudioPlayer::new(&self.chimes)
                        .accessibility_label("Chimes")
                        .max_w(px(560.)),
                ),
            )
            .child(
                section("With volume")
                    .description("Starting one player pauses the other.")
                    .child(
                        AudioPlayer::new(&self.pulse)
                            .accessibility_label("Pulse")
                            .volume()
                            .max_w(px(560.)),
                    ),
            )
            .child(
                section("A sound that cannot be read")
                    .child(AudioPlayer::new(&self.missing).max_w(px(560.))),
            )
    }
}

/// Bells that ring one after the other and fade.
fn chimes() -> AudioSource {
    const NOTES: [f32; 8] = [523.3, 659.3, 784., 1046.5, 880., 784., 659.3, 523.3];
    wav(12., |time| {
        (0..NOTES.len())
            .map(|ix| {
                let since = time - ix as f32 * 1.3;
                if since < 0. {
                    return 0.;
                }
                let tone = (since * NOTES[ix] * TAU).sin() + (since * NOTES[ix] * 2.7 * TAU).sin();
                tone * 0.2 * (since * 40.).min(1.) * (-since * 2.2).exp()
            })
            .sum()
    })
}

/// A low tone that swells and rests, over more than a minute.
fn pulse() -> AudioSource {
    wav(75., |time| {
        let swell = (time * 0.35 * TAU).sin().max(0.) * (0.5 + 0.5 * (time * 0.09 * TAU).cos());
        (time * 196. * TAU).sin() * 0.4 * swell
    })
}

/// A WAV file with one channel of 16-bit samples.
fn wav(seconds: f32, sound: impl Fn(f32) -> f32) -> AudioSource {
    const RATE: u32 = 22_050;
    let samples = (seconds * RATE as f32) as u32;
    let mut file = Vec::with_capacity(44 + samples as usize * 2);
    file.extend(b"RIFF");
    file.extend((36 + samples * 2).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16u32.to_le_bytes());
    file.extend(1u16.to_le_bytes());
    file.extend(1u16.to_le_bytes());
    file.extend(RATE.to_le_bytes());
    file.extend((RATE * 2).to_le_bytes());
    file.extend(2u16.to_le_bytes());
    file.extend(16u16.to_le_bytes());
    file.extend(b"data");
    file.extend((samples * 2).to_le_bytes());
    for ix in 0..samples {
        let level = sound(ix as f32 / RATE as f32).clamp(-1., 1.);
        file.extend(((level * i16::MAX as f32) as i16).to_le_bytes());
    }
    file.into()
}
