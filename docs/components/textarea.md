# Textarea

`Textarea` is the kit's field for plain text that runs over several lines,
such as notes, descriptions or chat messages. Reach for `Input` when one line
is enough, and for the code editor when the text is source code.

## Import

```rust
use isonomic_ui::component::input::{Textarea, TextareaState};
```

## Basic usage

The text lives in a `TextareaState` entity that the view creates once and
keeps. `rows` sets how many lines tall the field is.

```rust
use isonomic_ui::component::input::{Textarea, TextareaState};
use isonomic_ui::*;

struct Journal {
    entry: Entity<TextareaState>,
}

impl Journal {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let entry = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(6)
                .placeholder("What happened today?")
        });
        Self { entry }
    }
}

impl Render for Journal {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        Textarea::new(&self.entry)
    }
}
```

## Auto-grow

`auto_grow(min, max)` starts the field at `min` lines and lets it grow with
its text up to `max` lines. Past that height the text scrolls inside the
field.

```rust
use isonomic_ui::component::input::TextareaState;
use isonomic_ui::*;

fn reply_box(window: &mut Window, cx: &mut App) -> Entity<TextareaState> {
    cx.new(|cx| {
        TextareaState::new(window, cx)
            .auto_grow(1, 6)
            .placeholder("Reply to the thread")
    })
}
```

## Sizing to content

When your own layout decides the height, ask the state how many wrapped rows
its text takes: `display_map().wrap_row_count()` counts them after the text
has been laid out at the field's width, with the field's own font and size.

```rust
use isonomic_ui::component::input::TextareaState;
use isonomic_ui::*;

fn wrapped_rows(state: &Entity<TextareaState>, cx: &App) -> usize {
    state.read(cx).display_map().wrap_row_count()
}
```

## Scrolling

While the text is taller than the field, a scroll gesture over it moves the
text and stays there, even once the text reaches its first or last line, so
the surrounding page does not jump. When all the text fits, scrolling passes
through to the page.

## Scroll bounce

```rust
use isonomic_ui::component::input::TextareaState;
use isonomic_ui::*;

fn springy(window: &mut Window, cx: &mut App) -> Entity<TextareaState> {
    cx.new(|cx| TextareaState::new(window, cx).rows(8).scroll_bounce(true))
}
```

With `scroll_bounce(true)`, precise trackpad scrolling, or the momentum after
it, pulls tall text a little past its first or last line before it springs
back. A wheel that scrolls by whole lines never bounces, and the field's frame
does not move. macOS, iOS and Android, whose native scroll views behave this way,
enable bounce by default; other systems leave it off. With reduced motion
requested by the system, the text simply stops at its ends.

## Value and events

Read the text with `value`, replace it with `set_value`, and subscribe to the
state for `InputEvent::Change` to follow edits as they happen.

```rust
use isonomic_ui::component::input::{InputEvent, TextareaState};
use isonomic_ui::*;

struct Draft {
    body: Entity<TextareaState>,
    saved: SharedString,
    _changes: Subscription,
}

impl Draft {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let body = cx.new(|cx| TextareaState::new(window, cx).rows(4));
        let _changes = cx.subscribe(&body, |this, body, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.saved = body.read(cx).value();
                cx.notify();
            }
        });
        Self {
            body,
            saved: SharedString::default(),
            _changes,
        }
    }

    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.body
            .update(cx, |state, cx| state.set_value("", window, cx));
    }
}
```

`TextareaState` also offers `insert` and `replace` for edits at the caret,
`cursor_position`, `soft_wrap(false)` for long lines that scroll sideways,
`searchable(true)` for find in the field, and `submit_on_enter(true)` to turn
Enter into `InputEvent::PressEnter` while Shift+Enter adds a new line.

## Sizes

```rust
use isonomic_ui::component::Sizable as _;
use isonomic_ui::component::input::{Textarea, TextareaState};
use isonomic_ui::*;

fn large(state: &Entity<TextareaState>) -> impl IntoElement {
    Textarea::new(state).large()
}

fn medium(state: &Entity<TextareaState>) -> impl IntoElement {
    Textarea::new(state)
}

fn small(state: &Entity<TextareaState>) -> impl IntoElement {
    Textarea::new(state).small()
}
```

A size scales the text and the padding around it together; it never sets the
height. Give a fixed height with `h`, or leave it to `rows` and `auto_grow`.

## Appearance

```rust
use isonomic_ui::component::input::{Textarea, TextareaState};
use isonomic_ui::*;

fn framed(state: &Entity<TextareaState>, locked: bool) -> impl IntoElement {
    Textarea::new(state)
        .h(px(140.))
        .bordered(true)
        .disabled(false)
        .readonly(locked)
        .accessibility_label("Meeting notes")
}
```

A read-only field looks like an ordinary one: it can still take focus and
its text can be selected and copied, but typing does nothing. A disabled
field is dimmed and ignores input altogether. `invalid(true)` paints the ring
in the danger color, and `description` gives screen readers a hint read after
the field's name.

The textarea keeps to the text itself: there is no prefix, suffix, clear
button or reveal toggle as on `Input`. Place related buttons next to it
instead.

## Hiding the value

```rust
use isonomic_ui::component::button::Button;
use isonomic_ui::component::input::{Textarea, TextareaState};
use isonomic_ui::*;

fn private_key(window: &mut Window, cx: &mut App) -> Entity<TextareaState> {
    cx.new(|cx| TextareaState::new(window, cx).auto_grow(3, 8).masked(true))
}

fn key_field(state: &Entity<TextareaState>) -> impl IntoElement {
    let field = state.clone();
    div()
        .child(Textarea::new(state).accessibility_label("Private key"))
        .child(Button::new("show-key").label("Show or hide").on_click(
            move |_, window, cx| field.update(cx, |state, cx| state.toggle_masked(window, cx)),
        ))
}
```

Each line is drawn as asterisks, and line breaks still show. A character
outside ASCII takes more than one asterisk. As on a masked `Input`, Copy and
Cut do nothing, a double click picks the whole value, a screen reader is
not told what it is, and search and spelling find nothing in it.

## Atomic inline tokens

Tokens put mentions, file references or commands into a message as single
units that the caret steps over and backspace removes whole. Insert one with
`TextareaState::replace_with_token`, or bring back a saved draft, tokens
included, by passing an `InputContent` to `set_value`. Tokens draw with a
ready-made label; pass a renderer to `token` for an icon or other content.

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::component::input::{InlineToken, InputToken, Textarea, TextareaState};
use isonomic_ui::*;

fn with_file_chips(state: &Entity<TextareaState>) -> impl IntoElement {
    Textarea::new(state)
        .token(|token, _window, _cx| InputToken::new(token).icon(IconName::FileText))
        .on_token_hover(|event, _window, _cx| {
            if event.is_hovered() {
                println!("preview {}", event.token().id());
            }
        })
}

fn mention(state: &Entity<TextareaState>, window: &mut Window, cx: &mut App) {
    let token = InlineToken::new("person:sam", "@sam").with_label("Sam");
    state.update(cx, |state, cx| {
        let _ = state.replace_with_token(token, window, cx);
    });
}
```

A token moves to the next line as one piece when it does not fit, and an
auto-growing field grows to make room. Line breaks belong in the plain text around tokens, not inside them. `on_token_hover` is the place for a tooltip or a preview, and hovering
never selects or edits; disabled tokens never report the pointer entering, and
disabling a token under the pointer reports it leaving. `on_token_click`
opens what a token points to after a completed click.
