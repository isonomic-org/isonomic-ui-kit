# Live cursors overlay

A shared document that shows who else is in it and what they are doing:
people and assistants each get a colour, a cursor bar with their name on a
flag, a tint over the words they have selected, and suggested edits with
the old words struck through beside the new ones.

## Overview

Assistants editing a document next to you, shown the way a multiplayer
editor shows teammates. The document is laid out word by word; the
header shows everyone present, and a side panel lists every open
suggestion with Accept and Reject buttons.

## When to use

- Assistants that draft or revise a document, a brief or a plan while you
  watch, when it helps to see where each of them is working.
- Several collaborators in one text at once, where every change stays a
  suggestion in its author's colour until someone accepts it.
- Making assistant work read like working with colleagues, using the
  cursors and name flags people already know from shared editors.

## When not to use

- A single assistant rewriting one reply: show the change as a diff.
- Edits to code or files: use the diff view.
- Showing which assistant started which: use the agent run tree.

## Usage

Give the overlay an id, a title and the document's paragraphs, then say who
is present and where. Positions count words: `after_word` is the index of
the word a cursor follows, and a selection is the first and last word it
covers.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::live_cursors_overlay::{Collaborator, LiveCursorsOverlay, Presence};

fn trip_plan() -> impl IntoElement {
    let paragraphs: Vec<SharedString> = vec![
        "Day one starts in Lisbon with a walking tour of the old town.".into(),
        "On day two the group takes the train north to Porto.".into(),
    ];
    LiveCursorsOverlay::new("trip", "Spring offsite plan", paragraphs).people(
        vec![
            Collaborator::person("ines", "Ines"),
            Collaborator::agent("planner", "Planner"),
        ],
        vec![
            Presence {
                who: "ines".into(),
                paragraph: 0,
                after_word: 11,
                selection: Some((8, 11)),
            },
            Presence {
                who: "planner".into(),
                paragraph: 1,
                after_word: 6,
                selection: None,
            },
        ],
    )
}
```

## Examples

### An assistant suggesting a change

A `WordSuggestion` replaces a run of words with new text. The overlay
strikes the old words through in place, shows the replacement in the
author's colour, and lists the suggestion at the side.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::live_cursors_overlay::{
    Collaborator, LiveCursorsOverlay, Presence, WordSuggestion,
};

fn with_suggestion() -> impl IntoElement {
    let paragraphs: Vec<SharedString> =
        vec!["Support replies within two working days to every ticket.".into()];
    LiveCursorsOverlay::new("policy", "Support policy", paragraphs)
        .people(
            vec![Collaborator::agent("editor", "Editor")],
            vec![Presence {
                who: "editor".into(),
                paragraph: 0,
                after_word: 4,
                selection: None,
            }],
        )
        .suggestions(vec![WordSuggestion {
            id: "faster".into(),
            who: "editor".into(),
            paragraph: 0,
            words: (2, 4),
            replacement: "within one working day".into(),
        }])
}
```

### Moving a cursor as an assistant works

The overlay draws whatever it is given, so moving a cursor is a matter of
rendering again with a new `after_word`. Here a view steps an assistant's
cursor along a paragraph on a timer.

```rust
use std::time::Duration;

use isonomic_ui::*;
use isonomic_ui_extra::live_cursors_overlay::{Collaborator, LiveCursorsOverlay, Presence};

struct Walkthrough {
    word: usize,
    _timer: Task<()>,
}

impl Walkthrough {
    fn new(cx: &mut Context<Self>) -> Self {
        let timer = cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(500))
                    .await;
                let moved = this.update(cx, |this, cx| {
                    this.word = (this.word + 1) % 9;
                    cx.notify();
                });
                if moved.is_err() {
                    break;
                }
            }
        });
        Self {
            word: 0,
            _timer: timer,
        }
    }
}

impl Render for Walkthrough {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let paragraphs: Vec<SharedString> =
            vec!["The new pricing page goes live on the first of June.".into()];
        LiveCursorsOverlay::new("launch", "Launch notes", paragraphs).people(
            vec![Collaborator::agent("writer", "Writer")],
            vec![Presence {
                who: "writer".into(),
                paragraph: 0,
                after_word: self.word,
                selection: None,
            }],
        )
    }
}
```

### Accepting and rejecting

`on_resolve` receives the suggestion's id and `true` for Accept or `false`
for Reject. Keep the suggestions in your own state, apply the accepted one
to your text, and drop it from the list. While some suggestions are out
of sight, in the Table view or marked past the end of their paragraph, a
Reject all button in the bar turns them all down at once.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::live_cursors_overlay::{Collaborator, LiveCursorsOverlay, WordSuggestion};

struct Review {
    paragraphs: Vec<SharedString>,
    open: Vec<WordSuggestion>,
}

impl Render for Review {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        LiveCursorsOverlay::new("review", "Annual newsletter", self.paragraphs.clone())
            .people(vec![Collaborator::agent("copy", "Copy editor")], Vec::new())
            .suggestions(self.open.clone())
            .on_resolve(move |id, accepted, _window, cx| {
                view.update(cx, |review, cx| {
                    if accepted {
                        println!("apply suggestion {id}");
                    }
                    review.open.retain(|suggestion| &suggestion.id != id);
                    cx.notify();
                })
            })
    }
}
```

## API reference

### LiveCursorsOverlay

[`LiveCursorsOverlay`] is a `RenderOnce` element that implements `Styled`.

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(impl Into<ElementId>, impl Into<SharedString>, Vec<SharedString>)` | required | The id, the document's title and its paragraphs. |
| `people` | `(Vec<Collaborator>, Vec<Presence>)` | empty | Everyone in the document and where each of them is; someone with no presence is listed as away. |
| `suggestions` | `Vec<WordSuggestion>` | empty | Changes waiting for a decision. |
| `place` | `impl Into<SharedString>` | none | Where the document lives, before its title. |
| `table` | `Vec<Vec<SharedString>>` | none | Rows for a Table tab beside the document; the first row is the header. |
| `on_resolve` | `Fn(&SharedString, bool, &mut Window, &mut App)` | none | Called with a suggestion's id and whether it was accepted. |

### Collaborator

| Field | Type | Description |
| --- | --- | --- |
| `id` | `SharedString` | Identifies them in presences and suggestions. |
| `name` | `SharedString` | Shown on their cursor flag and on their mark. |
| `agent` | `bool` | An assistant gets a bot icon, a person a user icon. |
| `doing` | `Option<SharedString>` | What they are doing, in the bubble at their cursor. |
| `cost` | `Option<SharedString>` | What they have spent, beside their name. |

`Collaborator::person(id, name)` and `Collaborator::agent(id, name)` build
one of each.

### Presence

| Field | Type | Description |
| --- | --- | --- |
| `who` | `SharedString` | The collaborator's id. |
| `paragraph` | `usize` | The paragraph they are in. |
| `after_word` | `usize` | The word their cursor follows. |
| `selection` | `Option<(usize, usize)>` | The first and last word they have selected. |

### WordSuggestion

| Field | Type | Description |
| --- | --- | --- |
| `id` | `SharedString` | Passed back to `on_resolve`. |
| `who` | `SharedString` | The collaborator who suggests it. |
| `paragraph` | `usize` | The paragraph it changes. |
| `words` | `(usize, usize)` | The first and last word it replaces. |
| `replacement` | `SharedString` | The text it would put there. |

`word_marks(words, paragraph, people, presence, suggestions)` returns, for
each word of a paragraph, whose selection covers it, which suggestion
replaces it and whose cursors follow it. It is the layout the overlay
draws, and is handy in tests.

[`LiveCursorsOverlay`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/live_cursors_overlay.rs

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves through the Doc and Table tabs, Reject all when shown, Accept all, and the Reject and Accept buttons of each suggestion |
| `Enter` or `Space` | Presses the focused button |

## Accessibility

- The document is real text; cursors, flags and selection tints are
  drawn decoration around the words.
- Every cursor carries its owner's name, so who is where does not rest on
  colour.
- Each suggestion shows its author's name, the old words and the new ones
  as text, with labelled Accept and Reject buttons.

## Motion

- The overlay itself does not animate: cursors and selections move when
  you render it with new positions.
- Moving a cursor a word at a time, as in the walkthrough example, reads
  as an assistant typing or reading along.

## Responsive behavior

- Paragraphs wrap word by word, so cursors and selections stay on their
  words at any width.
- The overlay is at most 900 px wide; when space runs short the side
  panel wraps below the document.
- Colours come from the theme's primary, success, warning, info and
  danger colours, in that order, so they follow light and dark themes.

## Notes

- Word indices count words split on whitespace in the paragraph as it
  is now. After applying a suggestion, recount positions against the new
  text.
- Pass fresh presences as your assistants report progress; the overlay
  needs only the latest position, not every step.
- A presence or suggestion whose `who` matches no collaborator is
  ignored.

## Related

- Diff: shows an edit to text or code as removed and added lines.
- Agent run tree: which assistant started which, with status and cost.
- Comments panel: threads of comments beside a document.

## Guides

- Give every collaborator a stable id so their colour stays the same
  between renders: colours follow the order of the `people` list.
- Keep suggestions in your own state and remove them in `on_resolve`;
  the overlay never edits the paragraphs itself.
