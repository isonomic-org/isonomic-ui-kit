# Message

`Message` lays out one row of a conversation. It decides which edge the
row sits on and stacks up to four optional slots: who sent it, a line of
metadata, the body and a footer. It keeps no record of senders,
timestamps, delivery or reactions, and has no actions of its own.

Your application supplies those values and places the kit's other
components into the slots. That keeps one layout usable for direct
messages, group conversations, assistant replies, system notices and
generated content alike.

## Import

```rust
use isonomic_ui::component::avatar::Avatar;
use isonomic_ui::component::bubble::{Bubble, BubbleVariant};
use isonomic_ui::component::message::{
    Message, MessageAlignment, MessageAvatar, MessageContent, MessageFooter, MessageGroup,
    MessageHeader,
};
use isonomic_ui::*;
```

## Anatomy and basic usage

Every slot is optional. The smallest message is a body and nothing else:

```rust
use isonomic_ui::component::bubble::Bubble;
use isonomic_ui::component::message::{Message, MessageContent};
use isonomic_ui::*;

fn bare() -> impl IntoElement {
    Message::new().content(MessageContent::new().bubble(Bubble::new().child("Lunch at one?")))
}
```

A fuller row usually brings the sender, a time, the bubble and a delivery
line together:

```rust
use isonomic_ui::component::avatar::Avatar;
use isonomic_ui::component::bubble::{Bubble, BubbleVariant};
use isonomic_ui::component::message::{
    Message, MessageAvatar, MessageContent, MessageFooter, MessageHeader,
};
use isonomic_ui::*;

fn complete() -> impl IntoElement {
    let body = Bubble::new()
        .with_variant(BubbleVariant::Secondary)
        .child("The invoice is attached, due Friday.");
    Message::new()
        .avatar_slot(MessageAvatar::new().child(Avatar::new().name("Asha Rowan").size_8()))
        .header(MessageHeader::new().child("Asha").child("14:02"))
        .content(MessageContent::new().bubble(body))
        .footer(MessageFooter::new().child("Seen"))
}
```

Out of the box a message looks like this:

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `alignment` | `MessageAlignment` | `Start` | The row starts from the leading side. |
| `avatar` / `header` / `content` / `footer` | slots | none | Only the slots you set are drawn. |
| outer row | style | `gap_2`, `w_full`, `min_w_0` | Safe to place in a virtual list. |
| inner stack | layout | `rems(0.625)` gap | Spaces the header, body and footer. |
| `MessageHeader::content_inset` / `MessageFooter::content_inset` | `bool` | `true`, `px_3` | Lines the metadata up with a framed bubble. |
| typography | inherited | none | The header and footer set their own text; the body's text belongs to the bubble or to you. |
| `id` / `role` | `ElementId` / `Role` | none | Without them the row is presentational. |
| `MessageAvatar` | slot | `min_w_8`, round muted fill | Keeps a steady column for the sender. |

The alignment applies to the whole row and to the stack of slots. For
`End` the row is reversed, so the avatar and the stack move together as
one unit.

## Alignment

`Start` suits what others send and `End` suits what the reader sent:

```rust
use isonomic_ui::component::avatar::Avatar;
use isonomic_ui::component::bubble::{Bubble, BubbleVariant};
use isonomic_ui::component::message::{
    Message, MessageAlignment, MessageContent, MessageFooter, MessageHeader,
};
use isonomic_ui::*;

fn theirs() -> impl IntoElement {
    Message::new()
        .avatar(Avatar::new().name("Jonas").size_8())
        .header(MessageHeader::new().child("Jonas").child("08:40"))
        .content(
            MessageContent::new().bubble(
                Bubble::new()
                    .with_variant(BubbleVariant::Secondary)
                    .child("Train is late again."),
            ),
        )
}

fn mine() -> impl IntoElement {
    Message::new()
        .alignment(MessageAlignment::End)
        .header(MessageHeader::new().child("08:41"))
        .content(MessageContent::new().bubble(Bubble::new().child("No rush, see you at nine.")))
        .footer(MessageFooter::new().child("Sent"))
}
```

`Bubble` takes a `MessageAlignment` too. When the body is a bubble added
through `MessageContent::bubble`, the message passes its own alignment
down to it, so leave the bubble's alignment unset there and let the row
decide.

## Avatar, header, content, and footer

### Avatar

`avatar` wraps any element in a `MessageAvatar`. Reach for `avatar_slot`
when the slot itself needs a style or holds more than one child:

```rust
use isonomic_ui::component::avatar::Avatar;
use isonomic_ui::component::message::{Message, MessageAvatar, MessageContent};
use isonomic_ui::component::{ActiveTheme as _, IconName};
use isonomic_ui::*;

fn notice(cx: &App) -> impl IntoElement {
    let mark = Avatar::new().placeholder(IconName::Bot).size_8();
    Message::new()
        .avatar_slot(MessageAvatar::new().bg(cx.theme().transparent).child(mark))
        .content(MessageContent::new().child("Backups finished overnight."))
}
```

The slot holds the shared `size_8` footprint and stays level with the
bottom of the body. The footer is drawn under the avatar row, indented to
the body's column. Leave the avatar out for assistant replies, compact
group chats or system rows where the sender is clear already.

### Header

`MessageHeader` is a free row for metadata. It starts small, medium weight
and muted, inset by `px_3`:

```rust
use isonomic_ui::component::message::MessageHeader;
use isonomic_ui::*;

fn byline() -> MessageHeader {
    MessageHeader::new()
        .child("Release bot")
        .child("·")
        .child("yesterday")
}
```

It formats no dates and guesses no names: write them in your application,
and wrap a time in a `Tooltip` when the full date helps.

### Content

`MessageContent` is a full-width vertical stack that is safe at small
widths. It takes any element, and `bubble` adds a typed bubble so the
message knows whether a ghost bubble is present:

```rust
use isonomic_ui::component::bubble::Bubble;
use isonomic_ui::component::message::MessageContent;
use isonomic_ui::*;

fn two_parts() -> MessageContent {
    MessageContent::new()
        .bubble(Bubble::new().child("Found the cause."))
        .bubble(Bubble::new().child("A cache key ignored the locale."))
}
```

Use `child` for files, code, images or anything richer:

```rust
use isonomic_ui::component::attachment::{Attachment, AttachmentContent, AttachmentTitle};
use isonomic_ui::component::bubble::Bubble;
use isonomic_ui::component::message::MessageContent;
use isonomic_ui::*;

fn with_file() -> MessageContent {
    let file = AttachmentContent::new().title(AttachmentTitle::new("floor-plan.png"));
    MessageContent::new()
        .bubble(Bubble::new().child("The new layout:"))
        .child(Attachment::new().content(file))
}
```

A typed bubble matters when the header and footer should follow the
`Ghost` variant. Plain children compose just as well, but once their type
is erased the message cannot tell whether they look like a ghost surface.

### Footer

`MessageFooter` is a second free row for metadata. Put the delivery state,
reactions or a few actions there, built from the kit's controls:

```rust
use isonomic_ui::component::Sizable as _;
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::message::MessageFooter;
use isonomic_ui::*;

fn actions() -> MessageFooter {
    MessageFooter::new()
        .child("Read 14:05")
        .child(Button::new("quote").ghost().xsmall().label("Quote"))
        .child(Button::new("pin").ghost().xsmall().label("Pin"))
}
```

It shares the header's small muted look and `px_3` inset. It has no notion
of delivery states or of what an action means.

## Rich content and actions

Put each behaviour in the component built for it:

```rust
use isonomic_ui::component::attachment::{Attachment, AttachmentContent, AttachmentTitle};
use isonomic_ui::component::bubble::Bubble;
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::link::Link;
use isonomic_ui::component::message::{Message, MessageContent, MessageFooter};
use isonomic_ui::*;

fn report_ready() -> impl IntoElement {
    let file = AttachmentContent::new().title(AttachmentTitle::new("march-usage.csv"));
    Message::new()
        .content(
            MessageContent::new()
                .bubble(Bubble::new().child("Your usage report has been built."))
                .child(Attachment::new().content(file)),
        )
        .footer(
            MessageFooter::new()
                .child(Button::new("open-report").primary().label("Open"))
                .child(
                    Link::new("report-help")
                        .href("https://example.com/help")
                        .child("Help"),
                ),
        )
}
```

`Button` runs commands, `Link` opens addresses, `Attachment` shows files and
`Bubble` draws the conversational surface. Each keeps its own disabled,
loading, focus, keyboard and accessible-name handling. Holding a button
does not make the message itself clickable.

Wrapping long or multi-line text is the child's job. Give your own
children `min_w_0` when they hold long text or a horizontal layout; the
message's row and stack already have `w_full` and `min_w_0`.

## Grouping

`MessageGroup` stacks consecutive messages and can be styled. It does not
work out who sent what, and it removes no metadata by itself:

```rust
use isonomic_ui::component::ActiveTheme as _;
use isonomic_ui::component::avatar::Avatar;
use isonomic_ui::component::bubble::{Bubble, BubbleVariant};
use isonomic_ui::component::message::{
    Message, MessageAvatar, MessageContent, MessageGroup, MessageHeader,
};
use isonomic_ui::*;

fn burst(cx: &App) -> impl IntoElement {
    let note = |text: &'static str| {
        MessageContent::new().bubble(Bubble::new().with_variant(BubbleVariant::Muted).child(text))
    };
    MessageGroup::new()
        .child(
            Message::new()
                .avatar(Avatar::new().name("Lee").size_8())
                .header(MessageHeader::new().child("Lee"))
                .content(note("Three things before the demo.")),
        )
        .child(
            Message::new()
                .avatar_slot(MessageAvatar::new().bg(cx.theme().transparent))
                .content(note("The staging data is a week old.")),
        )
}
```

When only bubbles are grouped, with no header, avatar or footer, use
`BubbleGroup`. Use `MessageGroup` when every item is a complete row.

## Ghost surfaces and content insets

When `MessageContent::bubble` holds a ghost bubble, the message drops the
default insets of the header and footer so the metadata lines up with the
unframed text:

```rust
use isonomic_ui::component::bubble::{Bubble, BubbleVariant};
use isonomic_ui::component::message::{Message, MessageContent, MessageFooter, MessageHeader};
use isonomic_ui::*;

fn unframed() -> impl IntoElement {
    Message::new()
        .header(MessageHeader::new().child("Assistant").child("now"))
        .content(
            MessageContent::new().bubble(
                Bubble::new()
                    .with_variant(BubbleVariant::Ghost)
                    .child("Here is a summary of the call."),
            ),
        )
        .footer(MessageFooter::new().child("Generated from the transcript"))
}
```

Either metadata slot can override that choice:

```rust
use isonomic_ui::component::message::{MessageFooter, MessageHeader};
use isonomic_ui::*;

fn keep_inset() -> MessageHeader {
    MessageHeader::new()
        .content_inset(true)
        .child("Inset stays")
}

fn flush() -> MessageFooter {
    MessageFooter::new()
        .content_inset(false)
        .child("Flush with a custom surface")
}
```

An explicit `content_inset` wins over anything inherited. The inheritance
only works with a typed ghost bubble; a plain child that merely looks
unframed cannot be inspected.

The stack inside the message can be refined on its own as well:

```rust
use isonomic_ui::component::message::{Message, MessageContent};
use isonomic_ui::*;

fn airy() -> impl IntoElement {
    Message::new()
        .with_stack_style(StyleRefinement::default().gap_4())
        .content(MessageContent::new().child("More room between the parts"))
}
```

## Custom styling and theme tokens

`Message`, `MessageGroup`, `MessageAvatar`, `MessageHeader`,
`MessageContent` and `MessageFooter` all implement `Styled`. Apply a style to
whichever part is responsible for the look you are after:

```rust
use isonomic_ui::component::ActiveTheme as _;
use isonomic_ui::component::message::{Message, MessageContent, MessageFooter, MessageHeader};
use isonomic_ui::*;

fn boxed(cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    Message::new()
        .p_4()
        .rounded(theme.radius)
        .bg(theme.secondary)
        .header(MessageHeader::new().px_0().child("Maintenance"))
        .content(MessageContent::new().child("Sync paused until 22:00"))
        .footer(
            MessageFooter::new()
                .px_0()
                .child("Posted by the platform team"),
        )
}
```

The vertical stack is refined through `with_stack_style`, the spacing and
text of a slot through that slot's own style, and bubbles, attachments or
buttons through their own APIs. `Message` leaves text size and line height
alone, which lets Markdown or other rich text inside a `Ghost` bubble keep
its renderer's typography. Take radius, spacing, type and colour from the
active theme or the shared scale rather than fixed values; one row then
suits both a light theme and a dark one.

## Accessibility and state guidance

- Write the sender's name and the content as readable text; an avatar on
  its own should never be the only sign of who wrote something.
- Rows are presentational until told otherwise. Give each transcript row an
  `id` plus `role(Role::ListItem)`; screen readers can then move from row
  to row. The role only takes effect together with the id.
- Put commands in `Button` or `Link`. Give a footer button a visible
  `label` so it has an accessible name; a tooltip only adds to it.
- Say delivered, failed, streaming or unread in words or with a control,
  never only through alignment, colour or opacity.
- Keep the header and footer inset where it ties the metadata to the
  bubble. When your own surface drops it, check that reading order and
  keyboard order still follow what is on screen.
- Make sure long content stays readable at your narrowest window: use
  `min_w_0` on nested rows and avoid actions that only appear on hover.
- Leave animation of generated text to `ShimmerText` or another component that
  respects reduced motion, so the words stay present and clear.

```rust
use isonomic_ui::component::bubble::Bubble;
use isonomic_ui::component::message::{Message, MessageContent, MessageHeader};
use isonomic_ui::*;

fn transcript_row(ix: usize, author: SharedString, text: SharedString) -> impl IntoElement {
    Message::new()
        .id(("transcript-row", ix))
        .role(Role::ListItem)
        .header(MessageHeader::new().child(author))
        .content(MessageContent::new().bubble(Bubble::new().child(text)))
}
```

## Component boundaries

The component deliberately stops at layout:

- `Message` owns the row's alignment and how the slots are placed.
- Your application owns sender records, timestamps, delivery, reactions,
  permissions, message ids and storage.
- `Bubble`, `Attachment`, `Button`, `Link` and `Marker` keep their own
  look and behaviour and are composed into the slots.
- `MessageGroup` is only a vertical stack. It notices no change of sender
  and folds no headers.

When a product needs a fixed kind of row, such as an assistant reply or a
group chat line with set metadata rules, wrap `Message` in a component of
your own and keep those rules there.

```rust
use isonomic_ui::component::bubble::{Bubble, BubbleVariant};
use isonomic_ui::component::message::{Message, MessageContent, MessageHeader};
use isonomic_ui::*;

#[derive(IntoElement)]
struct AssistantReply {
    text: SharedString,
    took: SharedString,
}

impl RenderOnce for AssistantReply {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        Message::new()
            .header(MessageHeader::new().child("Assistant").child(self.took))
            .content(
                MessageContent::new().bubble(
                    Bubble::new()
                        .with_variant(BubbleVariant::Ghost)
                        .child(self.text),
                ),
            )
    }
}
```

## API reference

### `Message`

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `()` | `Start`, no slots | Creates a message row. |
| `alignment` | `MessageAlignment` | `Start` | Leading or trailing edge. |
| `id` | `impl Into<ElementId>` | none | An identity that keeps element state and lets the row join the accessibility tree. |
| `role` | `impl Into<RoleOverride>` | presentational | The role announced for the row, such as `Role::ListItem`; needs `id`. |
| `with_stack_style` | `StyleRefinement` | the stack's defaults | Refines the inner vertical stack. |
| `avatar` | `impl IntoElement` | none | Wraps an element in a `MessageAvatar`. |
| `avatar_slot` | `MessageAvatar` | none | Sets a fully built avatar slot. |
| `header` | `MessageHeader` | none | The sender and metadata line. |
| `content` | `MessageContent` | none | The body. |
| `actions` | `(id, impl IntoElement)` | none | Place compact controls beside the body. Hover or keyboard focus reveals them. |
| `footer` | `MessageFooter` | none | The footer row. |

The outer row can be styled too, since `Message` implements `Styled`.

### Actions and captions

Give each action slot a stable id. Buttons stay in the tab order and
appear beside the message without adding a row below it. Place a
`Caption` under a composer for a quiet note in the theme's muted text.

```rust
use isonomic_ui::*;
use isonomic_ui::component::{
    button::Button,
    message::{Caption, Message, MessageAlignment, MessageContent},
    v_flex,
};

fn prompt() -> impl IntoElement {
    v_flex()
        .child(Message::new()
            .alignment(MessageAlignment::End)
            .content(MessageContent::new().child("Show the latest invoices"))
            .actions("prompt-actions", Button::new("edit").label("Edit")))
        .child(Caption::new("Check the details before continuing."))
}
```

### `MessageGroup`

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `()` | an empty vertical stack | Creates a group. |
| `child` / `children` | `impl IntoElement` | none | Adds whole messages. |
| `Styled` methods | `StyleRefinement` | `gap_2` | Refines spacing and layout. |

### `MessageAvatar`

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `()` | an empty round `size_8` slot | Creates the sender slot. |
| `child` | `impl IntoElement` | none | An `Avatar` or another mark. |
| `Styled` methods | `StyleRefinement` | muted fill, full radius | Refines size, fill and alignment. |

### `MessageHeader` and `MessageFooter`

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `()` | an empty small metadata row | Creates the slot. |
| `content_inset` | `bool` | inherited, else `true` | Keeps or removes the `px_3` inset. |
| `child` | `impl IntoElement` | none | Text, metadata, reactions or controls. |
| `Styled` methods | `StyleRefinement` | muted, medium weight, `text_xs` | Refines the slot. |

### `MessageContent`

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `()` | an empty full-width stack | Creates the body slot. |
| `bubble` | `Bubble` | none | Adds a typed bubble and passes on whether it is a ghost. |
| `child` | `impl IntoElement` | none | Adds any rich content. |
| `Styled` methods | `StyleRefinement` | `min_w_0`, `rems(0.625)` gap | Refines the body. |

### Related types

- [`MessageAlignment`]: the two edges, `Start` and `End`.
- [`Bubble`]: the conversational surface.
- [`Attachment`]: files and media.
- [`MessageScroller`]: a virtualised list of rows that follows the newest.

[`MessageAlignment`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/message.rs
[`Bubble`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/bubble.rs
[`Attachment`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/attachment.rs
[`MessageScroller`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/message_scroller.rs
