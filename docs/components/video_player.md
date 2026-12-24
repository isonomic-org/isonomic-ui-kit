# Video player

A video with controls over its picture: play, a line to see and to seek in, the
time, and mute. Use it for a recording, a clip or a lesson.

## Usage

`VideoPlayerState` holds the video and `VideoPlayer` draws it.

```rust
use std::path::Path;

use isonomic_ui::component::video_player::{VideoPlayer, VideoPlayerState};
use isonomic_ui::*;

struct Clip {
    player: Entity<VideoPlayerState>,
}

impl Clip {
    fn new(cx: &mut Context<Self>) -> Self {
        let video = Path::new("clips/waves.mp4");
        Self {
            player: cx.new(|cx| VideoPlayerState::new(video, cx)),
        }
    }
}

impl Render for Clip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        VideoPlayer::new(&self.player)
            .accessibility_label("Waves at dusk")
            .loop_button()
    }
}
```

Before it plays, a video shows a picture with its length and a button to play it.
The player is as wide as its container and takes the shape of the video. It
never plays by itself. `loop_button` adds a button that makes the video start
over at its end; `looping` on the state does so from the start.

## The video

Turn on the `video` feature to play videos. It plays them with the system's own
player, on macOS only so far, and reads what the system reads, such as H.264,
HEVC and ProRes in MP4 and MOV files.

On other systems, and without the feature, a player needs an engine of its own,
see below. Otherwise it shows its still picture and says that the video cannot be
played.

Only one player in the app plays at a time, counting sounds: starting one pauses
the one before. A video pauses when its player is not shown any more, when its
window closes, and when the sound output goes away, such as when wireless
headphones are switched off.

## A still picture

Without a still picture the player opens the video and shows its first picture.
In a long list, store `loaded_info` and a still picture with each video and give
them back with `info` and `poster`. Then the player opens the video only when
the person plays it.

```rust
use std::path::Path;

use isonomic_ui::component::video_player::{VideoInfo, VideoPlayer, VideoPlayerState};
use isonomic_ui::*;

fn stored(
    info: VideoInfo,
    cx: &mut App,
) -> Entity<VideoPlayerState> {
    let video = Path::new("clips/waves.mp4");
    cx.new(|cx| VideoPlayerState::new(video, cx).info(info, cx))
}

fn clip(player: &Entity<VideoPlayerState>) -> impl IntoElement {
    VideoPlayer::new(player).poster(Path::new("clips/waves.png"))
}
```

## Mouse and keyboard

Press the picture to play or pause. While you drag on the line, the picture
follows without sound. The controls hide while the video plays and the pointer
rests or is elsewhere; they show again when the pointer moves or the keyboard is
on them.

With the keyboard on the line, the arrow keys go five seconds back or on, Home
and End go to the start and the end, and Space or Enter plays or pauses.

## From code

`play`, `pause`, `toggle`, `seek`, `set_volume`, `set_muted` and `set_looping` do
what the controls do. `VideoPlayerEvent` reports when the video starts, stands
still, ends, or goes to another place. `set_source` swaps the video.

## Your own engine

`VideoEngine` opens a video and `VideoPlayback` plays the opened one and gives
its pictures. Implement both to play in another way, and pass the engine to
`VideoPlayerState::with_engine`.

## A video that does not play

A video that cannot be read leaves a line that says so over its still picture,
with a button to try again. `error` says why. Without an engine there is no such
button.
