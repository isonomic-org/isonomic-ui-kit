# Audio player

A sound with a button to play it, its waveform to see and to seek in, and the
time. Use it for a recording, a voice message or a piece of music.

## Usage

`AudioPlayerState` holds the sound and `AudioPlayer` draws it.

```rust
use std::path::Path;

use isonomic_ui::component::audio_player::{AudioPlayer, AudioPlayerState};
use isonomic_ui::*;

struct Note {
    player: Entity<AudioPlayerState>,
}

impl Note {
    fn new(cx: &mut Context<Self>) -> Self {
        let sound = Path::new("sounds/note.m4a");
        Self {
            player: cx.new(|cx| AudioPlayerState::new(sound, cx)),
        }
    }
}

impl Render for Note {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        AudioPlayer::new(&self.player)
            .accessibility_label("Note from Tuesday")
            .volume()
    }
}
```

`volume` adds a mute button and a volume slider.

## The sound

Turn on the `audio` feature to play sounds. Without it a player needs an engine
of its own, see below, and otherwise says that the sound cannot be played.

A sound is a file on the machine or the bytes of one. The player reads WAV,
FLAC, MP3, AAC and ALAC in MP4, and Ogg Vorbis. It does not read Opus. Decoding
happens as the sound plays and away from the window's thread, so a long sound
starts as quickly as a short one.

It plays on the system's default output. When the person chooses another output,
the sound moves there. When the output goes away, such as when wireless
headphones are switched off, the sound pauses. On Linux the sound server decides
both: the player sees one output there, and cannot tell that the server moved the
sound from headphones to loudspeakers.

Only one player in the app sounds at a time: starting one pauses the one
before. A sound goes on while its state is alive, also when the player is
scrolled out of sight. Drop the state to stop it.

## The waveform

The first time a player shows, it reads the whole sound for its length and its
levels. Store `loaded_summary` with the sound and give it back with `summary`,
and it does not read the sound again to show it.

```rust
use std::path::Path;

use isonomic_ui::component::audio_player::{AudioPlayerState, AudioSummary};
use isonomic_ui::*;

fn stored(
    summary: AudioSummary,
    cx: &mut App,
) -> Entity<AudioPlayerState> {
    let sound = Path::new("sounds/note.m4a");
    cx.new(|cx| AudioPlayerState::new(sound, cx).summary(summary, cx))
}
```

## Mouse and keyboard

Press or drag on the waveform to go to a place. While you drag, the sound plays
on and the time shows where it will go.

With the keyboard on the waveform, the arrow keys go five seconds back or on,
Home and End go to the start and the end, and Space or Enter plays or pauses.

## From code

`play`, `pause`, `toggle`, `seek` and `set_volume` do what the controls do.
`AudioPlayerEvent` reports when the sound starts, stands still, ends, or goes to
another place. `set_source` swaps the sound.

## Your own engine

`AudioEngine` reads a sound's length and levels, and opens it to play.
`AudioPlayback` plays the opened one. Implement both to play in another way, and
pass the engine to `AudioPlayerState::with_engine`.

## A sound that does not play

A sound that cannot be read, or a machine without an output, leaves a line that
says so with a button to try again. `error` says why. In a build without an
engine there is no such button.
