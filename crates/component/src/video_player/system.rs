// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The system's own player on macOS.

use std::{
    cell::Cell,
    panic::AssertUnwindSafe,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::Duration,
};

use block2::RcBlock;
use cpal::traits::{DeviceTrait as _, HostTrait as _};
use gpui::App;
use objc2::{
    AnyThread as _, MainThreadMarker,
    rc::Retained,
    runtime::{AnyObject, Bool},
};
use objc2_av_foundation::{
    AVAssetTrack, AVMediaTypeVideo, AVPlayer, AVPlayerItem, AVPlayerItemStatus,
    AVPlayerItemVideoOutput, AVVideoColorPrimaries_ITU_R_709_2, AVVideoColorPrimariesKey,
    AVVideoColorPropertiesKey, AVVideoComposition, AVVideoTransferFunction_ITU_R_709_2,
    AVVideoTransferFunctionKey, AVVideoYCbCrMatrix_ITU_R_601_4, AVVideoYCbCrMatrixKey,
};
use objc2_core_foundation::CFRetained;
use objc2_core_media::CMTime;
use objc2_core_video::{
    kCVPixelBufferIOSurfacePropertiesKey, kCVPixelBufferMetalCompatibilityKey,
    kCVPixelBufferPixelFormatTypeKey, kCVPixelFormatType_420YpCbCr8BiPlanarFullRange,
};
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSString, NSURL};

use super::{
    VideoEngine, VideoError, VideoFrame, VideoInfo, VideoPlayback, VideoSource, VideoStatus,
};
use crate::output_device::{Device, became_of};

/// Fine enough for every common frame rate.
const TIMESCALE: i32 = 90_000;

/// How often to ask whether the sound's device is still there.
const LOOK_AT_DEVICE: Duration = Duration::from_millis(500);

/// Plays videos with the system's own player, which decodes on the media
/// hardware. It reads what the system reads, such as H.264 and HEVC in MP4
/// and MOV.
#[derive(Clone, Debug, Default)]
pub struct SystemVideo {
    _private: (),
}

impl SystemVideo {
    /// The engine; it opens nothing until a video is shown or played.
    pub fn new() -> Self {
        Self::default()
    }
}

impl VideoEngine for SystemVideo {
    fn open(&self, source: &VideoSource, _: &App) -> Result<Box<dyn VideoPlayback>, VideoError> {
        let VideoSource::File(path) = source;
        Playback::open(path).map(|playback| Box::new(playback) as Box<dyn VideoPlayback>)
    }
}

struct Playback {
    player: Retained<AVPlayer>,
    item: Retained<AVPlayerItem>,
    output: Retained<AVPlayerItemVideoOutput>,
    info: Option<VideoInfo>,
    /// Whether the file has a video to show, once that is known.
    has_video: Option<bool>,
    playing: bool,
    /// Where it is on the way to.
    seeking: Option<Seek>,
    /// Where to go after that.
    next: Cell<Option<Duration>>,
    /// Looks after the sound's device while it plays.
    watch: Option<Watch>,
}

struct Seek {
    to: Duration,
    done: Arc<AtomicBool>,
}

impl Playback {
    fn open(path: &Path) -> Result<Self, VideoError> {
        let unreadable = |reason: &str| VideoError::Unreadable(reason.to_string().into());
        let main = MainThreadMarker::new().ok_or_else(|| unreadable("not on the main thread"))?;
        let path = std::path::absolute(path).map_err(|error| unreadable(&error.to_string()))?;
        let url = NSURL::from_file_path(&path).ok_or_else(|| unreadable("not a file"))?;
        // SAFETY: Every object is made and used on the main thread, and the
        // settings hold the types their keys ask for.
        unsafe {
            let item = AVPlayerItem::playerItemWithURL(&url, main);
            let output = output();
            item.addOutput(&output);
            let player = AVPlayer::playerWithPlayerItem(Some(&item), main);
            Ok(Self {
                player,
                item,
                output,
                info: None,
                has_video: None,
                playing: false,
                seeking: None,
                next: Cell::new(None),
                watch: None,
            })
        }
    }

    /// Reads the length and shape once the item is ready.
    fn learn(&mut self) {
        if self.info.is_some() {
            return;
        }
        // SAFETY: The item is ready, so its asset's tracks are loaded, and this
        // is the main thread.
        unsafe {
            if self.item.status() != AVPlayerItemStatus::ReadyToPlay {
                return;
            }
            let tracks = video_tracks(&self.item);
            self.has_video = Some(!tracks.is_empty());
            let (duration, size) = (self.item.duration().seconds(), self.item.presentationSize());
            if !(duration > 0. && size.width > 0. && size.height > 0.) {
                return;
            }
            if is_turned(&tracks) {
                // The output gives pictures as they are stored, which for a
                // phone that was held upright is on their side.
                #[allow(deprecated)]
                let upright =
                    AVVideoComposition::videoCompositionWithPropertiesOfAsset(&self.item.asset());
                self.item.setVideoComposition(Some(&upright));
                // Asks for the first picture again, turned.
                if self.seeking.is_none() && self.next.get().is_none() {
                    self.next.set(Some(place(self.player.currentTime())));
                }
            }
            self.info = Some(VideoInfo {
                duration: Duration::try_from_secs_f64(duration).unwrap_or_default(),
                ratio: (size.width / size.height) as f32,
            });
        }
    }

    fn start_seek(&mut self, to: Duration) {
        let done = Arc::new(AtomicBool::new(false));
        let finished = done.clone();
        let block = RcBlock::new(move |_: Bool| finished.store(true, Relaxed));
        self.seeking = Some(Seek { to, done });
        // SAFETY: The block only stores to an atomic it shares, so any thread
        // may run it.
        unsafe {
            let exactly = CMTime::with_seconds(0., TIMESCALE);
            self.player
                .seekToTime_toleranceBefore_toleranceAfter_completionHandler(
                    CMTime::with_seconds(to.as_secs_f64(), TIMESCALE),
                    exactly,
                    exactly,
                    &block,
                );
        }
    }

    /// Goes on to the newest place asked for once it reached the one before.
    fn go_on(&mut self) {
        let done = self
            .seeking
            .as_ref()
            .is_none_or(|seek| seek.done.load(Relaxed));
        if done {
            let arrived = self.seeking.take().is_some();
            if let Some(next) = self.next.take() {
                self.start_seek(next);
            } else if arrived && self.playing {
                // Told to play at the end of the video, it stayed there.
                // SAFETY: Called on the main thread.
                unsafe { self.player.play() };
            }
        }
    }

    fn is_ready(&self) -> bool {
        // SAFETY: Called on the main thread.
        unsafe { self.item.status() == AVPlayerItemStatus::ReadyToPlay }
    }
}

impl VideoPlayback for Playback {
    fn info(&self) -> Option<VideoInfo> {
        self.info
    }

    fn play(&mut self) {
        self.playing = true;
        self.watch = Watch::start();
        // SAFETY: Called on the main thread.
        unsafe { self.player.play() };
    }

    fn pause(&mut self) {
        self.playing = false;
        self.watch = None;
        // SAFETY: Called on the main thread.
        unsafe { self.player.pause() };
    }

    fn seek(&mut self, position: Duration) {
        self.next.set(Some(position));
        if self.is_ready() {
            self.go_on();
        }
    }

    fn set_volume(&mut self, volume: f32) {
        // SAFETY: Called on the main thread.
        unsafe { self.player.setVolume(volume) };
    }

    fn status(&mut self) -> VideoStatus {
        // SAFETY: Called on the main thread.
        unsafe {
            if self.item.status() == AVPlayerItemStatus::Failed {
                let reason = self.item.error().map_or("unknown".into(), |error| {
                    error.localizedDescription().to_string()
                });
                return VideoStatus::Failed(VideoError::Unreadable(reason.into()));
            }
            self.learn();
            if self.has_video == Some(false) {
                return VideoStatus::Failed(VideoError::Unreadable("it has no video".into()));
            }
            if self.is_ready() {
                self.go_on();
            }
            if self.watch.as_ref().is_some_and(Watch::is_gone) {
                self.pause();
            }
            let on_the_way = self
                .next
                .get()
                .or(self.seeking.as_ref().map(|seek| seek.to));
            let position = on_the_way.unwrap_or_else(|| place(self.player.currentTime()));
            if !self.playing {
                return VideoStatus::Paused(position);
            }
            // The player stops by itself at the end, a little short of it when
            // the last picture is long.
            let stopped = on_the_way.is_none() && self.is_ready() && self.player.rate() == 0.;
            if !stopped {
                return VideoStatus::Playing(position);
            }
            self.pause();
            match self.info {
                Some(info) if position + Duration::from_millis(250) < info.duration => {
                    VideoStatus::Paused(position)
                }
                _ => VideoStatus::Ended,
            }
        }
    }

    fn frame(&mut self) -> Option<VideoFrame> {
        // SAFETY: Called on the main thread; the display time is not asked for.
        unsafe {
            let now = self.player.currentTime();
            if !self.output.hasNewPixelBufferForItemTime(now) {
                return None;
            }
            let buffer = self
                .output
                .copyPixelBufferForItemTime_itemTimeForDisplay(now, std::ptr::null_mut())?;
            Some(VideoFrame::Surface(CFRetained::from(buffer).into()))
        }
    }
}

impl Drop for Playback {
    fn drop(&mut self) {
        self.pause();
    }
}

fn place(time: CMTime) -> Duration {
    // SAFETY: This only does arithmetic.
    let seconds = unsafe { time.seconds() };
    Duration::try_from_secs_f64(seconds.max(0.)).unwrap_or_default()
}

/// The parts of the item that are video.
///
/// # Safety
///
/// The item is ready to play.
unsafe fn video_tracks(item: &AVPlayerItem) -> Retained<NSArray<AVAssetTrack>> {
    // SAFETY: The tracks of a ready item are loaded.
    unsafe {
        #[allow(deprecated)]
        AVMediaTypeVideo.map_or_else(NSArray::new, |video| {
            item.asset().tracksWithMediaType(video)
        })
    }
}

/// Whether the pictures have to be turned or mirrored to be shown.
fn is_turned(tracks: &NSArray<AVAssetTrack>) -> bool {
    tracks.iter().any(|track| {
        // SAFETY: The track is loaded.
        let how = unsafe { track.preferredTransform() };
        (how.a, how.b, how.c, how.d) != (1., 0., 0., 1.)
    })
}

/// Gives the pictures in the colours the window's renderer expects. Should a
/// system refuse to convert the colours, they are only close.
fn output() -> Retained<AVPlayerItemVideoOutput> {
    let output = |settings: &NSDictionary<NSString, AnyObject>| {
        let settings = AssertUnwindSafe(settings);
        // SAFETY: The settings hold the types their keys ask for.
        objc2::exception::catch(move || unsafe {
            AVPlayerItemVideoOutput::initWithOutputSettings(
                AVPlayerItemVideoOutput::alloc(),
                Some(*settings),
            )
        })
    };
    output(&settings(true))
        .or_else(|_| {
            log::warn!("the system does not convert the colours of videos");
            output(&settings(false))
        })
        // SAFETY: Without settings there is nothing to refuse.
        .unwrap_or_else(|_| unsafe { AVPlayerItemVideoOutput::new() })
}

/// What the window's renderer draws: full-range 4:2:0 in the BT.601 matrix,
/// whatever the file has, so that the colours come out right.
fn settings(convert: bool) -> Retained<NSDictionary<NSString, AnyObject>> {
    // SAFETY: These are constants of the system's.
    unsafe {
        let colours: [(Option<&NSString>, Option<&NSString>); 3] = [
            (AVVideoColorPrimariesKey, AVVideoColorPrimaries_ITU_R_709_2),
            (
                AVVideoTransferFunctionKey,
                AVVideoTransferFunction_ITU_R_709_2,
            ),
            (AVVideoYCbCrMatrixKey, AVVideoYCbCrMatrix_ITU_R_601_4),
        ];
        let (keys, values): (Vec<&NSString>, Vec<&NSString>) = colours
            .into_iter()
            .filter_map(|(key, value)| key.zip(value))
            .unzip();
        let colours = NSDictionary::from_slices(&keys, &values);
        let format = NSNumber::new_u32(kCVPixelFormatType_420YpCbCr8BiPlanarFullRange);
        let metal = NSNumber::new_bool(true);
        let surface = NSDictionary::<NSString, AnyObject>::new();

        let format_key: &NSString = kCVPixelBufferPixelFormatTypeKey.as_ref();
        let metal_key: &NSString = kCVPixelBufferMetalCompatibilityKey.as_ref();
        let surface_key: &NSString = kCVPixelBufferIOSurfacePropertiesKey.as_ref();
        let mut keys: Vec<&NSString> = vec![format_key, metal_key, surface_key];
        let mut values: Vec<&AnyObject> = vec![&format, &metal, &surface];
        if convert && let Some(key) = AVVideoColorPropertiesKey {
            keys.push(key);
            values.push(&colours);
        }
        NSDictionary::from_slices(&keys, &values)
    }
}

/// Finds out, away from the window's thread, when the sound's device is taken
/// away. The system's player would go on through the loudspeakers.
struct Watch {
    gone: Arc<AtomicBool>,
}

impl Watch {
    fn start() -> Option<Self> {
        let gone = Arc::new(AtomicBool::new(false));
        let flag = Arc::downgrade(&gone);
        std::thread::Builder::new()
            .name("video-device".into())
            .spawn(move || {
                let name = || cpal::default_host().default_output_device()?.name().ok();
                let mut device = name();
                loop {
                    std::thread::sleep(LOOK_AT_DEVICE);
                    // Nobody plays any more.
                    let Some(gone) = flag.upgrade() else {
                        return;
                    };
                    match became_of(device.as_deref()) {
                        Device::Same => {}
                        // The system's player follows by itself.
                        Device::Other => device = name(),
                        Device::Gone => return gone.store(true, Relaxed),
                    }
                }
            })
            .ok()?;
        Some(Self { gone })
    }

    fn is_gone(&self) -> bool {
        self.gone.load(Relaxed)
    }
}
