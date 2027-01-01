# Message action bar

The faint row of buttons under an assistant's reply. Copy flips to a check,
Regenerate spins and opens a switcher between the versions of the answer,
the thumbs ask what was off, and Read aloud turns into a small moving
equalizer while it plays.

## When to use

- Under each assistant reply in a chat, to copy it, ask again, rate it or
  hear it without leaving the thread
- Wherever a model may answer more than once and readers should move
  between the answers
- When you gather feedback on replies and want a reason as well as a vote

## When not to use

- Under the person's own messages: editing and deleting suit those better
  than regenerating and voting
- For many actions: keep to these four and put the rest in a
  [`RowActionsMenu`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/row_actions_menu.rs)
- While the reply is still streaming: offer Stop, and bring the bar in once
  the reply is complete

## Usage

Keep the versions of each reply in your state, pass the one showing as
`text`, and give the reply's wrapper a hover `group` with the same name as
the bar's `hover_group`, so the faint bar brightens while the whole reply is
pointed at.

```rust
use isonomic_ui::component::v_flex;
use isonomic_ui::*;
use isonomic_ui_extra::message_action_bar::{MessageActionBar, Vote};

struct Reply {
    id: SharedString,
    versions: Vec<SharedString>,
    shown: usize,
}

impl Render for Reply {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (pick, again) = (cx.entity(), cx.entity());
        let text = self.versions[self.shown].clone();
        let reply_id = self.id.clone();
        v_flex().group("reply").gap_2().child(text.clone()).child(
            MessageActionBar::new("reply-actions")
                .text(text)
                .hover_group("reply")
                .versions(self.versions.len())
                .version(self.shown)
                .on_version_change(move |index, _, cx| {
                    pick.update(cx, |this, cx| {
                        this.shown = index;
                        cx.notify();
                    })
                })
                .on_regenerate(move |_, cx| {
                    again.update(cx, |_, _| println!("ask for another answer"))
                })
                .on_feedback(move |vote, reason, _, _| {
                    let vote = match vote {
                        Some(Vote::Up) => "up",
                        Some(Vote::Down) => "down",
                        None => "withdrawn",
                    };
                    println!("{reply_id}: {vote} {reason:?}");
                }),
        )
    }
}
```

## Examples

### Spinning while a new version is written

Pass `regenerating(true)` while the new answer is on its way; Regenerate
keeps turning and the bar stays bright. When it arrives, add it to the
list and show it.

```rust
use std::time::Duration;

use isonomic_ui::*;
use isonomic_ui_extra::message_action_bar::MessageActionBar;

struct Retry {
    versions: Vec<SharedString>,
    shown: usize,
    writing: bool,
}

impl Retry {
    fn write_again(&mut self, cx: &mut Context<Self>) {
        self.writing = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(2)).await;
            this.update(cx, |this, cx| {
                this.versions
                    .push("A tighter take on the same answer.".into());
                this.shown = this.versions.len() - 1;
                this.writing = false;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for Retry {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        MessageActionBar::new("retry-actions")
            .text(self.versions[self.shown].clone())
            .versions(self.versions.len())
            .version(self.shown)
            .regenerating(self.writing)
            .on_regenerate(move |_, cx| view.update(cx, |this, cx| this.write_again(cx)))
    }
}
```

### Real read aloud with your speech player

Without `speaking`, Read aloud plays for a time worked out from the text and
then stops by itself. To tie it to a real voice, pass `speaking` and start
or stop your player in `on_speak`.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::message_action_bar::{MessageAction, MessageActionBar};

struct Spoken {
    text: SharedString,
    speaking: bool,
}

impl Render for Spoken {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        MessageActionBar::new("spoken-actions")
            .text(self.text.clone())
            .actions([MessageAction::Copy, MessageAction::ReadAloud])
            .speaking(self.speaking)
            .on_speak(move |play, _, cx| {
                view.update(cx, |this, cx| {
                    // Start or stop your text-to-speech here; set it back to
                    // false when the player reports the end.
                    this.speaking = play;
                    cx.notify();
                })
            })
    }
}
```

## API reference

### MessageActionBar

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `MessageActionBar::new` | `impl Into<ElementId>` | none | A bar under one reply. |
| `text` | `impl Into<SharedString>` | none | The reply's text: what Copy writes, and what times read aloud. |
| `actions` | `IntoIterator<Item = MessageAction>` | all four | Which of `Copy`, `Regenerate`, `Feedback` and `ReadAloud` show, in order. |
| `versions` | `usize` | `1` | How many versions exist; from two, a "‹ 2 / 3 ›" switcher opens beside Regenerate. |
| `version` | `usize` | none | The version showing, from zero, when you keep track. |
| `default_version` | `usize` | the newest | The first version when the bar keeps track itself. |
| `on_version_change` | `Fn(usize, &mut Window, &mut App)` | none | Receives the index chosen with the arrows or the map. |
| `on_copy` | `Fn(&mut Window, &mut App)` | none | Called after the text was copied. |
| `on_regenerate` | `Fn(&mut Window, &mut App)` | none | Called on Regenerate; add a version and it appears in the switcher. |
| `regenerating` | `bool` | `false` | Keeps Regenerate turning and the bar bright. |
| `on_feedback` | `Fn(Option<Vote>, Option<SharedString>, &mut Window, &mut App)` | none | Called with the vote at once, with `None` when withdrawn, and again with the reason once sent. |
| `on_feedback_detail` | `Fn(&FeedbackDetail, &mut Window, &mut App)` | none | Called with every chip picked and the note, when reasons are sent. |
| `reasons` / `up_reasons` | `IntoIterator<Item = impl Into<SharedString>>` | four quick reasons / none | Chips offered after a vote down, or up; a "Something else" field is added. |
| `multi_reason` / `feedback_note` | `bool` | `false` | Several chips at once; a note field always shown. |
| `thanks_message` / `keep_thanks` / `thank_on_vote` | text / `bool` / `bool` | "Thanks, that helps." | The closing line, whether it stays, and thanks straight after a vote with no reasons. |
| `on_speak` | `Fn(bool, &mut Window, &mut App)` | none | Receives `true` as playback begins and `false` as it ends. |
| `speaking` | `bool` | timed by the bar | Whether it is reading, tied to your player. |
| `speak_duration` | `Duration` | from the text | How long the bar's own read aloud plays. |
| `quiet` / `hover_group` | `bool` / group name | `true` / none | Faded until pointed at; the group that brightens it. |
| `label` | `(MessageActionLabel, impl Into<SharedString>)` | the default words | Rewords a button's spoken name and tooltip. |
| `button_size` / `icon_size` | `Size` | medium (28 px, 16 px icons) | The size of the buttons, and of their icons apart from them. |
| `pager_first` / `pager_quiet` | `bool` | `false` | Puts the switcher first; draws its arrows small and muted. |
| `branch_map` / `branch_labels` | `bool` / names | off / none | A map of dots, one per version, with names for their tooltips. |

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Goes from action to action, then the arrows of the switcher, then any open reason chips and Send |
| `Enter` or `Space` | Activates the focused action, toggles a reason chip, or sends |
| `Enter` | In the "Something else" field: sends |
| `Escape` | In the reasons row, closes it and returns focus to the vote that opened it |
| `Left`, `Right`, `Home`, `End` | In the branch map: moves between versions |

## Accessibility

- Each button carries a spoken name, which `label` can reword;
  the tooltips show the same words
- The branch map is a group whose name says which version of how many is
  showing, and each dot is a button named after its version
- The version arrows cannot be pressed at either end

## Motion

- After copying, the icon shows a check briefly before returning
- Regenerate turns once per press, and keeps turning while `regenerating`
- A vote opens the reasons row under the bar, which closes after the
  thank-you line unless `keep_thanks` is set
- The switcher's number slides in from the side of the switch, and
  `swap_in` slides the reply's text the same way
- Read aloud swaps the speaker for bouncing bars
- With reduced motion turned on, `swap_in` shows the new text in place

## Responsive behavior

- The bar is only as wide as its buttons; the reasons row fills its
  container and its chips wrap
- Colours come from the active theme, so light and dark follow the app

## Implementation notes

- Put a hover `group` on the element that wraps the reply and the bar, and
  the same name in `hover_group`: that is what brightens the faint bar
- Keep the versions of each reply in your state and pass `version` with
  `on_version_change`; after a regenerate, show the new last version
- `on_feedback` fires twice for a vote down with a reason: once with the
  vote, once with the reason. Update the stored vote for that reply and
  version rather than adding a second record
- No audio comes from the bar itself: set `speaking` and drive your speech
  engine from `on_speak`

## Related

- [`MessageActionBar`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/message_action_bar.rs):
  the source of this component
- [`ReactionBar`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/reaction_bar.rs):
  like, comment, share and their counts in one pill
- [`PromptComposer`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/prompt_composer.rs):
  the field for the next message
- [`SourcedAnswer`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/sourced_answer.rs):
  an answer with its sources and citations

## Guides

- Chat interfaces: the composer, the streamed reply, its sources and this
  bar each have their place; bring the bar in once a reply is complete.
- Streaming without the page jumping: reserve the bar's row under the reply
  from the start, so nothing shifts when it appears.

## Overview

With several versions, the bar can show where each one sits. `branch_map`
puts a row of dots beside the switcher, one per version with the current
one drawn as a short pill; a dot jumps to its version. `swap_in` slides the
reply's text in from the side the switch came from.

## Usage with your data

Name the versions with `branch_labels`, and use `swap_direction` and
`swap_in` so the text follows the switch.

```rust
use isonomic_ui::component::v_flex;
use isonomic_ui::*;
use isonomic_ui_extra::message_action_bar::{
    MessageAction, MessageActionBar, SwapDirection, swap_direction, swap_in,
};

struct Branches {
    takes: Vec<(SharedString, SharedString)>,
    shown: usize,
    direction: SwapDirection,
    swaps: usize,
}

impl Render for Branches {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let still = cx.reduce_motion();
        let (_, text) = self.takes[self.shown].clone();
        let names: Vec<SharedString> = self.takes.iter().map(|(name, _)| name.clone()).collect();
        v_flex()
            .gap_2()
            .child(swap_in(
                ("take", self.swaps),
                self.direction,
                still,
                div().child(text.clone()),
            ))
            .child(
                MessageActionBar::new("take-actions")
                    .text(text)
                    .actions([MessageAction::Copy, MessageAction::Regenerate])
                    .versions(self.takes.len())
                    .version(self.shown)
                    .branch_map(true)
                    .branch_labels(names)
                    .on_version_change(move |index, _, cx| {
                        view.update(cx, |this, cx| {
                            this.direction = swap_direction(this.shown, index);
                            this.shown = index;
                            this.swaps += 1;
                            cx.notify();
                        })
                    }),
            )
    }
}
```

## Props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `versions` | `usize` | `1` | Every version of this reply, oldest first. |
| `version` | `usize` | none | The version showing; leave it out and the bar keeps track. |
| `default_version` | `usize` | the newest | The version shown first when the bar keeps track. |
| `on_version_change` | `Fn(usize, &mut Window, &mut App)` | none | Called on the arrows, a dot or the map's keys; switch the thread to that branch here. |
| `on_regenerate` | `Fn(&mut Window, &mut App)` | none | Shows Regenerate beside the switcher. |
| `branch_map` | `bool` | `false` | The inline "‹ 2 / 3 ›" switcher alone, or with a map of dots. |
| `branch_labels` | `IntoIterator<Item = impl Into<SharedString>>` | none | Names for the versions, used in the map's tooltips and spoken labels. |
| `swap_in` | `(id, SwapDirection, bool, impl IntoElement)` | none | Slides an element in from the side the switch came from. |
