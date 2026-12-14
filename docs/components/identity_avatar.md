# Identity avatar

The face of a person or an assistant. A person shows their initials on a
soft colour of their own; an assistant shows a bot mark on a tinted rounded
square. A dot in the corner tells whether someone is around, and an overlay
shows what they are doing right now: a turning ring while working, three
dots while typing, a breathing ring while speaking. `IdentityStack`
overlaps a few faces and counts the rest.

## When to use

- Beside someone's name in comments, member lists, assignee fields or
  the account menu.
- An assistant in a thread or a list of agents, with a turning ring while
  it works.
- Who is in a call, on a review or on a task, in very little room: the
  stack layers the faces and counts whoever does not fit.

## When not to use

- A state on its own, with no person attached: use a badge.
- Marking a tool or an app within a sentence: an inline icon works
  better, as in the tool call card.
- Picking people: use a combobox, with a face in each option.

## Usage

Describe each face with an `Identity`, then draw one with `IdentityAvatar`
or several with `IdentityStack`. Ids keep each face's animation steady.

```rust
use isonomic_ui::component::h_flex;
use isonomic_ui::*;
use isonomic_ui_extra::identity_avatar::{Identity, IdentityAvatar, IdentityStack, Presence};

fn reviewers() -> impl IntoElement {
    let people = vec![
        Identity::person("Ines Duarte").presence(Presence::Online),
        Identity::person("Felix Wong"),
        Identity::person("Grace Achebe").presence(Presence::Away),
        Identity::person("Rafael Costa"),
        Identity::person("Yuki Sato"),
        Identity::agent("Triage"),
    ];
    let me = IdentityAvatar::new("me", Identity::person("Noor Haddad")).size(24.);
    h_flex()
        .gap_3()
        .child(me)
        .child(IdentityStack::new("reviewers", people).size(24.))
}
```

## Examples

### An assistant while it works

`working(true)` on an assistant draws a ring that turns around its mark.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::identity_avatar::{Identity, IdentityAvatar};

fn crawler(running: bool) -> impl IntoElement {
    IdentityAvatar::new("crawler", Identity::agent("Site crawler").working(running))
        .size(40.)
}
```

### Typing and speaking

`activity` shows what a person is doing: `Typing` adds three dots in a
bubble at the top corner, `Speaking` a soft ring that breathes.

```rust
use isonomic_ui::component::h_flex;
use isonomic_ui::*;
use isonomic_ui_extra::identity_avatar::{Activity, Identity, IdentityAvatar, Presence};

fn in_the_call() -> impl IntoElement {
    h_flex()
        .gap_3()
        .child(IdentityAvatar::new(
            "host",
            Identity::person("Sofia Lind")
                .presence(Presence::Online)
                .activity(Activity::Speaking),
        ))
        .child(IdentityAvatar::new(
            "guest",
            Identity::person("Omar Farouk").activity(Activity::Typing),
        ))
}
```

### Next to a visible name

When the name is already written beside the face, the avatar still names
itself for screen readers. Keep the written name short, or let it carry
the extra detail, such as a role.

```rust
use isonomic_ui::component::h_flex;
use isonomic_ui::*;
use isonomic_ui_extra::identity_avatar::{Identity, IdentityAvatar};

fn author_line() -> impl IntoElement {
    let face = IdentityAvatar::new("author", Identity::person("Lea Novak")).size(20.);
    h_flex().gap_2().child(face).child("Lea Novak, editor")
}
```

### A tight stack that spreads on hover

`limit` sets how many places the stack has, the last going to the count;
`overlap` sets how much each face covers the one before; and
`spread_on_hover` eases the faces apart while the pointer is over them.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::identity_avatar::{Identity, IdentityStack};

fn standup(names: &[&str]) -> impl IntoElement {
    let people = names
        .iter()
        .map(|name| Identity::person(name.to_string()))
        .collect();
    IdentityStack::new("standup", people)
        .limit(3)
        .overlap(0.5)
        .spread_on_hover(true)
}
```

## API reference

### IdentityAvatar

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `IdentityAvatar::new` | `(impl Into<ElementId>, Identity)` | none | Creates the avatar of one person or assistant. |
| `size` | `f32` | `32.` | Width and height in pixels, at least 16; the dot, the mark and the overlays scale with it. |
| `Identity::person` | `impl Into<SharedString>` | none | A person, shown by initials on a colour picked from them. |
| `Identity::agent` | `impl Into<SharedString>` | none | An assistant, shown by a bot mark on a tinted rounded square. |
| `Identity::presence` | `Presence` | `Unknown` | The dot in the corner. |
| `Identity::activity` | `Activity` | `Idle` | What they are doing right now, drawn over the face. |
| `Identity::working` | `bool` | `false` | Marks an assistant as working, which turns the ring. |

The avatar implements `Styled`. `Presence` is one of:

- `Unknown`: no dot.
- `Online`: a dot in the success tone.
- `Busy`: a dot in the danger tone.
- `Away`: a dot in the warning tone.
- `Offline`: a hollow muted dot.
- `DoNotDisturb`: a dot in the danger tone with a bar across it.

`Activity` is `Idle`, `Working`, `Typing` or `Speaking`.

### IdentityStack

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `IdentityStack::new` | `(impl Into<ElementId>, Vec<Identity>)` | none | Creates a stack of these faces. |
| `limit` | `usize` | `4` | How many places show; when there are more people, the last place becomes "+N". |
| `size` | `f32` | `32.` | The size of every face in the stack. |
| `overlap` | `f32` | `0.3` | How much of a face the next one covers, from 0 to 0.9. |
| `spread_on_hover` | `bool` | `false` | Eases the faces apart while the pointer is over the stack. |

## Accessibility

- Each avatar is an image named by who it is and what they are doing,
  such as "Triage, assistant, working" or "Grace Achebe, away".
- A stack is a group named by how many there are, who, and how many are
  online or busy with something: "6 people: Ines Duarte, Felix Wong, ...;
  1 online, 1 working".
- The "+N" count names the people it hides in a tooltip.
- Presence and activity are always part of the spoken name, so the dot's
  colour is never the only sign.

## Motion

- The working ring turns once every 1.4 seconds.
- The typing dots lift one after another, and the speaking ring breathes
  between faint and full.
- With `spread_on_hover`, the faces ease apart over the theme's hover fade.
- When the system asks for reduced motion, each overlay is drawn still.

## Responsive behavior

- Initials take the first letter of the first two words, or the first two
  letters of a single word.
- Rings around the faces in a stack and around the dot are drawn in the
  theme's background colour, so place them on that colour.
- Colours come from the active theme, so light and dark modes follow the
  rest of the app.

## Implementation notes

A short list of what matters when wiring the avatar up.

- Assistants always use `Identity::agent`, never initials made from their
  name.
- Use `working(true)` for an assistant that is busy, and `activity` for
  what a person is doing.
- Give every avatar and stack an id that stays the same between frames.

## Related

- [Badge](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/badge.rs):
  a small label with a tone, for a state on its own.
- [Comment thread](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/comment_thread.rs):
  a comment and its replies, each with a face.
- [Avatar](https://github.com/isonomic-org/isonomic-ui-kit/tree/main/crates/component/src/avatar):
  the kit's plain avatar this one builds on.
- [Source of the avatar](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/identity_avatar.rs).

## Overview

Faces for people and assistants: initials or a bot mark, presence and
activity, and stacks that overlap and count the rest.

## Usage with your data

Map your own records onto `Identity`, keeping the assistants apart from the
people, and pass the list to a stack.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::identity_avatar::{Activity, Identity, IdentityStack, Presence};

struct Participant {
    name: SharedString,
    is_bot: bool,
    presence: Presence,
    activity: Activity,
}

fn participants(list: &[Participant]) -> impl IntoElement {
    let faces = list
        .iter()
        .map(|p| {
            let who = if p.is_bot {
                Identity::agent(p.name.clone())
            } else {
                Identity::person(p.name.clone())
            };
            who.presence(p.presence).activity(p.activity)
        })
        .collect();
    IdentityStack::new("participants", faces).limit(5)
}
```

## More props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `Identity::spoken` | `fn(&self) -> String` | none | The words a screen reader hears for one face. |
| `Identity::shown_activity` | `fn(&self) -> Activity` | none | What the face draws: `Working` for a working assistant, otherwise its activity. |
| `Presence::word` / `Activity::word` | `fn(self) -> &'static str` | none | The state in lower-case words, empty when there is none. |
| `stack_split` | `fn(usize, usize) -> (usize, usize)` | none | How many faces show and how many the count holds, for a number of people and a limit. |
| `stack_spoken` | `fn(&[Identity]) -> String` | none | What a screen reader hears for a stack. |
