# Avatar

A small picture that stands for a person or an organisation. Without a
picture it falls back to the person's initials on a colour of their own,
and with no name either it shows a placeholder icon. Avatars come in the
kit's shared sizes and can be stacked into an overlapping group.

## Import

```rust
use isonomic_ui::component::avatar::{Avatar, AvatarGroup};
```

## Usage

### Basic avatar

Give an [`Avatar`] a name and a picture. The name doubles as the avatar's
alternative text.

```rust
use isonomic_ui::component::avatar::Avatar;
use isonomic_ui::*;

fn author() -> impl IntoElement {
    Avatar::new()
        .name("Asha Rowan")
        .src("https://images.example.org/team/priya.png")
}
```

### Initials as a fallback

Leave out `src` and the avatar writes the initials of the first two words
of the name on a tinted background:

```rust
use isonomic_ui::component::avatar::Avatar;
use isonomic_ui::component::h_flex;
use isonomic_ui::*;

fn initials() -> impl IntoElement {
    h_flex()
        .gap_2()
        .child(Avatar::new().name("Tomás Ferreira"))
        .child(Avatar::new().name("Ines Okafor"))
}
```

The tint is picked from the initials, so one person keeps the same colour
everywhere. The colours sit on a ring of twelve hues spaced evenly in OkLCH
at one lightness and chroma, so no avatar looks heavier than another and
the initials stay readable in light and dark themes. The thin outline
shares the tint; an avatar showing a picture keeps a neutral outline.

### Placeholder icon

With neither a name nor a picture the avatar shows a person icon. Swap it
for another icon with `placeholder`, for example for a company:

```rust
use isonomic_ui::assets::IconName;
use isonomic_ui::component::avatar::Avatar;
use isonomic_ui::*;

fn unknown_person() -> impl IntoElement {
    Avatar::new()
}

fn company() -> impl IntoElement {
    Avatar::new().placeholder(IconName::Enterprise)
}
```

### Sizes

`Sizable` gives four steps: `xsmall()` is 16 px, `small()` 24 px, the
default `medium()` 48 px and `large()` 80 px. `with_size` takes any width
in pixels.

```rust
use isonomic_ui::component::Sizable as _;
use isonomic_ui::component::avatar::Avatar;
use isonomic_ui::component::h_flex;
use isonomic_ui::*;

fn sizes() -> impl IntoElement {
    h_flex()
        .gap_3()
        .items_center()
        .child(Avatar::new().name("Lena Brandt").xsmall())
        .child(Avatar::new().name("Lena Brandt").small())
        .child(Avatar::new().name("Lena Brandt"))
        .child(Avatar::new().name("Lena Brandt").large())
        .child(Avatar::new().name("Lena Brandt").with_size(px(120.)))
}
```

### Custom styling

An avatar takes `Styled` methods, so a border, a shadow or square corners
are one call each. Colours come from the theme.

```rust
use isonomic_ui::component::avatar::Avatar;
use isonomic_ui::component::{ActiveTheme as _, Sizable as _};
use isonomic_ui::*;

fn framed(cx: &App) -> impl IntoElement {
    Avatar::new()
        .name("Studio North")
        .src("https://images.example.org/brands/studio-north.png")
        .with_size(px(96.))
        .border_2()
        .border_color(cx.theme().primary)
        .shadow_md()
        .rounded(px(18.))
}
```

## AvatarGroup

An [`AvatarGroup`] lays several avatars out in a row that overlaps, the
first one on top.

### Basic group

```rust
use isonomic_ui::component::avatar::{Avatar, AvatarGroup};
use isonomic_ui::*;

fn reviewers() -> impl IntoElement {
    AvatarGroup::new()
        .child(Avatar::new().name("Ada Nwosu"))
        .child(Avatar::new().name("Kenji Mori"))
        .child(Avatar::new().name("Sara Lindgren"))
}
```

### Limiting how many show

`limit` sets how many avatars are drawn; the rest are left out. A group
shows three unless told otherwise.

```rust
use isonomic_ui::component::avatar::{Avatar, AvatarGroup};
use isonomic_ui::*;

fn first_two() -> impl IntoElement {
    AvatarGroup::new()
        .limit(2)
        .child(Avatar::new().name("Marta Kowalska"))
        .child(Avatar::new().name("Yusuf Demir"))
        .child(Avatar::new().name("Hana Sato"))
}
```

### Showing that some are hidden

Add `ellipsis` and, when the limit leaves some avatars out, the group ends
with one more avatar showing a three-dot mark.

```rust
use isonomic_ui::component::avatar::{Avatar, AvatarGroup};
use isonomic_ui::*;

fn with_more_mark() -> impl IntoElement {
    AvatarGroup::new()
        .limit(3)
        .ellipsis()
        .child(Avatar::new().name("Olu Bello"))
        .child(Avatar::new().name("Camille Roy"))
        .child(Avatar::new().name("Raj Mehta"))
        .child(Avatar::new().name("Nora Haddad"))
        .child(Avatar::new().name("Pablo Ruiz"))
}
```

### Group sizes

A size set on the group applies to every avatar in it.

```rust
use isonomic_ui::component::Sizable as _;
use isonomic_ui::component::avatar::{Avatar, AvatarGroup};
use isonomic_ui::*;

fn tiny_group() -> impl IntoElement {
    AvatarGroup::new()
        .xsmall()
        .child(Avatar::new().name("R"))
        .child(Avatar::new().name("Q"))
}

fn big_group() -> impl IntoElement {
    AvatarGroup::new()
        .large()
        .child(Avatar::new().name("Rhea Mehta"))
        .child(Avatar::new().name("Quinn Adler"))
}
```

### Adding avatars from a list

`children` takes any iterator of avatars.

```rust
use isonomic_ui::component::avatar::{Avatar, AvatarGroup};
use isonomic_ui::*;

fn watchers(names: &[&'static str]) -> impl IntoElement {
    AvatarGroup::new()
        .children(names.iter().map(|name| Avatar::new().name(*name)))
        .limit(4)
        .ellipsis()
}
```

## API Reference

- [`Avatar`]: one person or organisation, as a picture, initials or an icon.
- [`AvatarGroup`]: a row of overlapping avatars with an optional limit.

[`Avatar`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/avatar/avatar.rs
[`AvatarGroup`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/avatar/avatar_group.rs

## Examples

### Project members

A heading over a group that stops at four and marks the rest.

```rust
use isonomic_ui::component::avatar::{Avatar, AvatarGroup};
use isonomic_ui::component::v_flex;
use isonomic_ui::*;

fn project_members() -> impl IntoElement {
    v_flex().gap_2().child("Mobile app").child(
        AvatarGroup::new()
            .limit(4)
            .ellipsis()
            .child(Avatar::new().name("Femi Adeyemi"))
            .child(Avatar::new().name("Greta Holm"))
            .child(Avatar::new().name("Hugo Lambert"))
            .child(Avatar::new().name("Isla Moreno"))
            .child(Avatar::new().name("Jon Arnesen")),
    )
}
```

### Profile header

A large avatar beside the person's name and role.

```rust
use isonomic_ui::component::avatar::Avatar;
use isonomic_ui::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use isonomic_ui::*;

fn profile_header(cx: &App) -> impl IntoElement {
    h_flex()
        .gap_3()
        .items_center()
        .child(Avatar::new().name("Yuki Mori").large())
        .child(
            v_flex().child("Yuki Mori").child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child("Product designer"),
            ),
        )
}
```

### A guest

No name and no picture: a placeholder icon at a small size.

```rust
use isonomic_ui::assets::IconName;
use isonomic_ui::component::Sizable as _;
use isonomic_ui::component::avatar::Avatar;
use isonomic_ui::*;

fn guest() -> impl IntoElement {
    Avatar::new().placeholder(IconName::UserAvatar).small()
}
```

### Colours from names

Different initials land on different hues of the ring, with no setup.

```rust
use isonomic_ui::component::avatar::Avatar;
use isonomic_ui::component::h_flex;
use isonomic_ui::*;

fn palette() -> impl IntoElement {
    h_flex()
        .gap_2()
        .children(["Arlo", "Bea", "Cyrus", "Dina"].map(|name| Avatar::new().name(name)))
}
```

## Overview

A picture or initials in a soft tint of the person's own, for people next
to their name, and a placeholder icon for a team, a company or a guest.
Several of them overlap in a group that can stop at a limit.

## When to use

- Next to a person's name: in comments, member lists, assignee fields or
  the account menu.
- For a team or a company, with its logo as the picture or an icon as the
  placeholder.
- Showing who is involved in very little room: a group overlaps them and
  stops at a limit.

## When not to use

- A status with no person attached: use a badge.
- An app or tool logo inside running text: use an inline icon.
- Choosing people: use a combobox or a tag field, and put an avatar in
  each option.

## Usage with your data

Map your own member records to avatars, passing the picture when there is
one so the others fall back to initials.

```rust
use isonomic_ui::component::Sizable as _;
use isonomic_ui::component::avatar::{Avatar, AvatarGroup};
use isonomic_ui::*;

struct Member {
    name: SharedString,
    photo: Option<SharedString>,
}

fn member_avatar(member: &Member) -> Avatar {
    let avatar = Avatar::new().name(member.name.clone());
    match &member.photo {
        Some(url) => avatar.src(url.to_string()),
        None => avatar,
    }
}

fn assignees(members: &[Member]) -> impl IntoElement {
    AvatarGroup::new()
        .small()
        .limit(4)
        .ellipsis()
        .children(members.iter().map(member_avatar))
}
```

## More examples

### Beside a name that is already written

When the name is printed next to the avatar, a small avatar is enough.

```rust
use isonomic_ui::component::Sizable as _;
use isonomic_ui::component::avatar::Avatar;
use isonomic_ui::component::h_flex;
use isonomic_ui::*;

fn byline(name: SharedString) -> impl IntoElement {
    h_flex()
        .gap_2()
        .items_center()
        .child(Avatar::new().name(name.clone()).small())
        .child(name)
}
```

## More API reference

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `Avatar::name` | `impl Into<SharedString>` | none | Who it is; gives the initials, the tint and the alternative text. Without it the placeholder icon shows. |
| `Avatar::src` | `impl Into<ImageSource>` | none | The picture. The initials or the icon show until it loads, and stay if it fails. |
| `Avatar::placeholder` | `impl Into<Icon>` | `IconName::User` | The icon used when there is no name. |
| `xsmall` / `small` / `medium` / `large` | `Sizable` | `medium` | 16, 24, 48 or 80 px across. |
| `with_size` | `impl Into<Size>` | `Size::Medium` | Any size, such as `px(64.)`. |
| `AvatarGroup::child` / `children` | `Avatar` / `IntoIterator<Item = Avatar>` | none | The avatars, first one on top. |
| `AvatarGroup::limit` | `usize` | `3` | How many avatars are drawn. |
| `AvatarGroup::ellipsis` | none | off | Ends the row with a three-dot avatar when some are left out. |
| `AvatarGroup` size methods | `Sizable` | `medium` | Applies one size to every avatar in the group. |

Both types also take `Styled` and `InteractiveElement` methods.

## Accessibility

- An avatar with a name carries that name as its alternative text, the way
  an image is described.
- Without a name the avatar has no text of its own; give the surrounding
  element a label.
- Initials keep readable contrast against their tint in both themes.

## Motion

- Avatars do not animate. A picture replaces the initials once it has
  loaded, so there is never an empty circle while it loads.

## Responsive behavior

- Initials are the first letter of each of the first two words, upper
  cased; a single word gives its first two letters.
- In a right-to-left layout the group's overlap mirrors, keeping the first
  avatar on the start side.
- Avatars never shrink inside a row that runs short of room.
- Colours come from the active theme, so light and dark themes need no
  extra setup.

## Implementation notes

- Pass a picture only when you have one; the initials are the fallback.
- The tint follows the initials, so two people with the same initials share
  a colour.

## Related

- [Badge](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/badge.rs):
  a count or dot on top of another element, such as an avatar.
- [Comment thread](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/comment_thread.rs):
  a comment and its replies, each with its author.
- [Tag input](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/tag_input.rs):
  several values in one field as removable chips.
