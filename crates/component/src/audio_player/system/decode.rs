// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{fs::File, io::Cursor, sync::Arc, time::Duration};

use symphonia::core::{
    codecs::audio::{AudioDecoder, AudioDecoderOptions},
    errors::Error,
    formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType, probe::Hint},
    io::{MediaSource, MediaSourceStream},
    meta::MetadataOptions,
    units::{Time, TimeBase},
};

use super::super::{AudioError, AudioSource, AudioSummary};

/// How many levels a summary has.
const LEVELS: usize = 600;

/// How many places a second the loudness is first taken at.
const PLACES_A_SECOND: u32 = 100;

/// A piece of decoded sound.
pub(super) struct Piece {
    /// Where it starts, in seconds.
    pub(super) start: f64,
    pub(super) rate: u32,
    pub(super) channels: usize,
    /// Interleaved.
    pub(super) samples: Vec<f32>,
}

/// Reads a sound piece by piece.
pub(super) struct Decoder {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track: u32,
    time_base: Option<TimeBase>,
    /// Sound before this place, in seconds, is left out after a jump.
    from: f64,
    /// Where the next piece starts when the file does not say.
    next: f64,
}

impl Decoder {
    pub(super) fn open(source: &AudioSource) -> Result<Self, AudioError> {
        let mut hint = Hint::new();
        let media: Box<dyn MediaSource> = match source {
            AudioSource::File(path) => {
                if let Some(extension) = path.extension().and_then(|it| it.to_str()) {
                    hint.with_extension(extension);
                }
                Box::new(File::open(path).map_err(unreadable)?)
            }
            AudioSource::Bytes(bytes) => Box::new(Cursor::new(Shared(bytes.clone()))),
        };
        let format = symphonia::default::get_probe()
            .probe(
                &hint,
                MediaSourceStream::new(media, Default::default()),
                FormatOptions::default(),
                MetadataOptions::default(),
            )
            .map_err(unreadable)?;
        let track = format
            .default_track(TrackType::Audio)
            .ok_or_else(|| unreadable("it holds no sound"))?;
        let parameters = track
            .codec_params
            .as_ref()
            .and_then(|parameters| parameters.audio())
            .ok_or_else(|| unreadable("it does not say how it is encoded"))?;
        let decoder = symphonia::default::get_codecs()
            .make_audio_decoder(parameters, &AudioDecoderOptions::default())
            .map_err(unreadable)?;
        let (track, time_base) = (track.id, track.time_base);
        Ok(Self {
            format,
            decoder,
            track,
            time_base,
            from: 0.,
            next: 0.,
        })
    }

    /// The next piece, or none at the end. A damaged piece is left out.
    pub(super) fn next(&mut self) -> Result<Option<Piece>, AudioError> {
        loop {
            let packet = match self.format.next_packet() {
                Ok(Some(packet)) => packet,
                Ok(None) | Err(Error::ResetRequired) => return Ok(None),
                // A file that was cut short plays up to there.
                Err(Error::IoError(error)) if error.kind() == std::io::ErrorKind::UnexpectedEof => {
                    return Ok(None);
                }
                Err(error) => return Err(unreadable(error)),
            };
            if packet.track_id != self.track {
                continue;
            }
            let start = self
                .time_base
                .and_then(|base| base.calc_time(packet.pts))
                .map_or(self.next, |time| time.as_secs_f64().max(0.));
            let end = self
                .time_base
                .zip(packet.pts.checked_add(packet.dur))
                .and_then(|(base, end)| base.calc_time(end));
            // Decoding needs what comes shortly before a place, not all of it.
            if end.is_some_and(|end| end.as_secs_f64() < self.from - 0.5) {
                continue;
            }
            let decoded = match self.decoder.decode(&packet) {
                Ok(decoded) => decoded,
                Err(Error::DecodeError(_) | Error::IoError(_)) => continue,
                Err(error) => return Err(unreadable(error)),
            };
            let (rate, channels) = (decoded.spec().rate(), decoded.spec().channels().count());
            if decoded.is_empty() || rate == 0 || channels == 0 {
                continue;
            }
            let mut samples = Vec::new();
            decoded.copy_to_vec_interleaved(&mut samples);
            let frames = samples.len() / channels;
            self.next = start + frames as f64 / rate as f64;

            let early = ((self.from - start) * rate as f64).round().max(0.) as usize;
            if early >= frames {
                continue;
            }
            samples.drain(..early * channels);
            return Ok(Some(Piece {
                start: start + early as f64 / rate as f64,
                rate,
                channels,
                samples,
            }));
        }
    }

    /// Reads on up to a place that [`seek`](Self::seek) cannot find, so that the
    /// next piece starts there. It has to be new.
    pub(super) fn read_on_to(&mut self, seconds: f64) {
        self.from = seconds;
    }

    /// Goes to a place, so that the next piece starts there.
    pub(super) fn seek(&mut self, seconds: f64) -> Result<(), AudioError> {
        let time = Time::try_from_secs_f64(seconds).unwrap_or_default();
        let to = SeekTo::Time {
            time,
            track_id: Some(self.track),
        };
        self.from = seconds;
        match self.format.seek(SeekMode::Accurate, to) {
            Ok(seeked) => {
                self.next = self
                    .time_base
                    .and_then(|base| base.calc_time(seeked.actual_ts))
                    .map_or(seconds, |time| time.as_secs_f64());
                self.decoder.reset();
                Ok(())
            }
            Err(error) => Err(unreadable(error)),
        }
    }
}

/// Reads all of a sound for its length and its levels.
pub(super) fn summarize(source: &AudioSource) -> Result<AudioSummary, AudioError> {
    let mut decoder = Decoder::open(source)?;
    let mut places: Vec<f32> = Vec::new();
    let mut end = 0f64;
    while let Some(piece) = decoder.next()? {
        for (ix, frame) in piece.samples.chunks_exact(piece.channels).enumerate() {
            let time = piece.start + ix as f64 / piece.rate as f64;
            let place = (time * PLACES_A_SECOND as f64) as usize;
            // A file can claim any time; the sound in it cannot jump far.
            if place > places.len() + PLACES_A_SECOND as usize * 60 {
                break;
            }
            if place >= places.len() {
                places.resize(place + 1, 0.);
            }
            let level = frame.iter().fold(0f32, |level, it| level.max(it.abs()));
            if level > places[place] {
                places[place] = level;
            }
            end = end.max(time + 1. / piece.rate as f64);
        }
    }
    if places.is_empty() {
        return Err(unreadable("it holds no sound"));
    }
    Ok(AudioSummary {
        // Sums of samples fall a little short of whole seconds.
        duration: Duration::from_millis((end * 1000.).round() as u64),
        levels: levels(&places).into(),
    })
}

/// [`LEVELS`] levels at most, the loudest of them 1, so that a quiet recording
/// can be read as well as a loud one.
fn levels(places: &[f32]) -> Vec<f32> {
    let loudest = places
        .iter()
        .copied()
        .filter(|level| level.is_finite())
        .fold(0f32, f32::max);
    // Below this it is noise, not a quiet recording.
    let scale = if loudest > 0.001 { 1. / loudest } else { 0. };
    let count = places.len().min(LEVELS);
    (0..count)
        .map(|ix| {
            let from = ix * places.len() / count;
            let to = (ix + 1) * places.len() / count;
            let level = places[from..to].iter().copied().fold(0f32, f32::max);
            (level * scale).clamp(0., 1.)
        })
        .collect()
}

fn unreadable(reason: impl ToString) -> AudioError {
    AudioError::Unreadable(reason.to_string().into())
}

struct Shared(Arc<[u8]>);

impl AsRef<[u8]> for Shared {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A WAV file at 8,000 samples a second: `seconds` long, silent in its
    /// first half and a steady level in the second.
    pub(in super::super) fn wav(seconds: f32, channels: u16) -> AudioSource {
        const RATE: u32 = 8_000;
        let frames = (seconds * RATE as f32) as usize;
        let mut data = Vec::new();
        for ix in 0..frames {
            let loud = if ix < frames / 2 { 0i16 } else { 8_000 };
            let value = if ix % 2 == 0 { loud } else { -loud };
            for _ in 0..channels {
                data.extend(value.to_le_bytes());
            }
        }
        let mut file = Vec::new();
        file.extend(b"RIFF");
        file.extend((36 + data.len() as u32).to_le_bytes());
        file.extend(b"WAVEfmt ");
        file.extend(16u32.to_le_bytes());
        file.extend(1u16.to_le_bytes());
        file.extend(channels.to_le_bytes());
        file.extend(RATE.to_le_bytes());
        file.extend((RATE * channels as u32 * 2).to_le_bytes());
        file.extend((channels * 2).to_le_bytes());
        file.extend(16u16.to_le_bytes());
        file.extend(b"data");
        file.extend((data.len() as u32).to_le_bytes());
        file.extend(data);
        file.into()
    }

    #[test]
    fn a_summary_has_the_length_and_the_levels() {
        for channels in [1, 2] {
            let summary = summarize(&wav(4., channels)).unwrap();
            assert_eq!(summary.duration, Duration::from_secs(4));
            let levels = &summary.levels;
            assert_eq!(levels.len(), 400);
            assert!(levels[..199].iter().all(|level| *level == 0.));
            assert!(levels[201..].iter().all(|level| *level == 1.));
        }
        assert_eq!(summarize(&wav(20., 1)).unwrap().levels.len(), LEVELS);
    }

    #[test]
    fn a_jump_lands_on_the_place_asked_for() {
        let mut decoder = Decoder::open(&wav(4., 2)).unwrap();
        for place in [1.234, 3.5, 0.] {
            decoder.seek(place).unwrap();
            let piece = decoder.next().unwrap().unwrap();
            assert!((piece.start - place).abs() < 0.001, "{}", piece.start);
            assert_eq!((piece.rate, piece.channels), (8_000, 2));
        }
        // Everything from there to the end, once.
        decoder.seek(3.).unwrap();
        let mut frames = 0;
        while let Some(piece) = decoder.next().unwrap() {
            frames += piece.samples.len() / piece.channels;
        }
        assert_eq!(frames, 8_000);
    }

    #[test]
    fn what_is_not_a_sound_is_an_error() {
        let AudioSource::Bytes(whole) = wav(1., 1) else {
            unreachable!()
        };
        for bytes in [&b""[..], b"not a sound at all", &whole[..20], &whole[..44]] {
            assert!(summarize(&bytes.to_vec().into()).is_err());
        }
        let missing = std::path::Path::new("missing.wav");
        assert!(summarize(&missing.into()).is_err());
        // One that is cut short plays up to there.
        let cut = summarize(&whole[..whole.len() / 2].to_vec().into()).unwrap();
        assert!(cut.duration < Duration::from_millis(600));
    }

    #[test]
    fn silence_stays_silent() {
        assert!(levels(&[0.0005; 50]).iter().all(|level| *level == 0.));
        assert_eq!(levels(&[0.1, 0.05]), [1., 0.5]);
    }
}
