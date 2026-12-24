# Toggle

A button that stays pressed in or pops back out, showing an on or off,
selected or not selected state. Where a switch slides a thumb along a
track, a toggle looks like a button, which makes it a good fit for
toolbar buttons, filters and any yes-or-no choice that should read as a
button.

## Import

```rust
use isonomic_ui::component::button::{Toggle, ToggleGroup};
```

## Usage

### Basic Toggle

```rust
use isonomic_ui::component::button::Toggle;
use isonomic_ui::*;

fn pin_toggle() -> impl IntoElement {
    Toggle::new("pin")
        .label("Pin to top")
        .checked(false)
        .on_click(|now_on, _window, _cx| println!("pinned: {now_on}"))
}
```

`on_click` is where you hear about a change. Its first argument is the
state the toggle should take **after** the press.

### Icon Toggle

An icon on its own needs an `accessibility_label` so screen readers can
name it, and a `tooltip` helps sighted people too.

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::component::button::Toggle;
use isonomic_ui::*;

fn favourite() -> impl IntoElement {
    Toggle::new("favourite")
        .icon(IconName::Star)
        .accessibility_label("Favourite")
        .tooltip("Add to favourites")
        .checked(true)
        .on_click(|on, _window, _cx| {
            println!("{}", if *on { "starred" } else { "unstarred" });
        })
}
```

### Controlled Toggle

A toggle keeps no state of its own: it shows what `checked` says. Store
the value in your view and write it back from `on_click`.

```rust
use isonomic_ui::component::button::Toggle;
use isonomic_ui::*;

struct Player {
    looping: bool,
}

impl Render for Player {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Toggle::new("loop")
            .label("Loop")
            .checked(self.looping)
            .on_click(cx.listener(|player, on: &bool, _, cx| {
                player.looping = *on;
                cx.notify();
            }))
    }
}
```

### Toggle Variants

Toggles are ghost buttons unless you ask for an outline. Both come from
the `ToggleVariants` trait.

```rust
use isonomic_ui::component::button::{Toggle, ToggleVariants as _};
use isonomic_ui::component::h_flex;
use isonomic_ui::*;

fn variants() -> impl IntoElement {
    h_flex()
        .gap_2()
        .child(Toggle::new("plain").ghost().label("Ghost"))
        .child(Toggle::new("framed").outline().label("Outline"))
}
```

### Different Sizes

Sizes come from the kit's `Sizable` trait; medium is the default.

```rust
use isonomic_ui::component::button::Toggle;
use isonomic_ui::component::{IconName, Sizable as _, h_flex};
use isonomic_ui::*;

fn sizes() -> impl IntoElement {
    h_flex()
        .gap_2()
        .items_center()
        .child(Toggle::new("size-xs").icon(IconName::Heart).xsmall())
        .child(Toggle::new("size-sm").label("Small").small())
        .child(Toggle::new("size-md").label("Medium"))
        .child(Toggle::new("size-lg").label("Large").large())
}
```

### Disabled State

A disabled toggle keeps showing its state, faded as a disabled button is, and
ignores presses. Disabling a `ToggleGroup` does the same to every toggle in it.

```rust
use isonomic_ui::component::Disableable as _;
use isonomic_ui::component::button::Toggle;
use isonomic_ui::component::h_flex;
use isonomic_ui::*;

fn locked() -> impl IntoElement {
    h_flex()
        .gap_2()
        .child(Toggle::new("off-locked").label("Archived").disabled(true))
        .child(
            Toggle::new("on-locked")
                .label("Synced (managed)")
                .checked(true)
                .disabled(true),
        )
}
```

## Toggle vs Switch

| Feature | Toggle | Switch |
| --- | --- | --- |
| **Appearance** | A button that is pressed in or out | A track with a thumb that slides |
| **Use cases** | Toolbars, filters, choices between options | Settings and preferences |
| **Shape** | The button's own rectangle | A rounded track |
| **How state shows** | The fill changes and the button looks pressed | Where the thumb sits |
| **Several at once** | Grouped, with one or many selected | One switch per setting |

**Reach for a toggle when you want:**

- An on or off state that looks like a button
- Several related options side by side
- A toolbar or a filter bar
- Options that feel like picking something rather than changing a setting

**Reach for a switch when you want:**

- The familiar on and off control
- A page of settings or preferences
- The state shown clearly by a sliding thumb
- A single yes-or-no value on its own

## Integration with ToggleGroup

`ToggleGroup` puts related toggles together and reports them as one.

### Basic Toggle Group

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::component::button::{Toggle, ToggleGroup};
use isonomic_ui::*;

fn sources() -> impl IntoElement {
    ToggleGroup::new("sources")
        .child(
            Toggle::new(0)
                .icon(IconName::Inbox)
                .accessibility_label("Mail"),
        )
        .child(
            Toggle::new(1)
                .icon(IconName::Github)
                .accessibility_label("Code"),
        )
        .child(
            Toggle::new(2)
                .icon(IconName::Globe)
                .accessibility_label("Web"),
        )
        .child(Toggle::new(3).label("Files"))
        .on_click(|states, _window, _cx| println!("sources on: {states:?}"))
}
```

The group's `on_click` gets a `&Vec<bool>` holding the state **after** the
press of every toggle in it, in order.

### Toggle Group with Controlled State

```rust
use isonomic_ui::component::button::{Toggle, ToggleGroup};
use isonomic_ui::*;

struct Layers {
    on: [bool; 3],
}

impl Render for Layers {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let names = ["Roads", "Rivers", "Borders"];
        ToggleGroup::new("map-layers")
            .children(
                names
                    .iter()
                    .enumerate()
                    .map(|(ix, name)| Toggle::new(ix).label(*name).checked(self.on[ix])),
            )
            .on_click(cx.listener(|layers, states: &Vec<bool>, _, cx| {
                for (slot, state) in layers.on.iter_mut().zip(states) {
                    *slot = *state;
                }
                cx.notify();
            }))
    }
}
```

### Toggle Group Variants and Sizes

A group sets the variant and size for every toggle in it.

```rust
use isonomic_ui::component::button::{Toggle, ToggleGroup, ToggleVariants as _};
use isonomic_ui::component::{IconName, Sizable as _};
use isonomic_ui::*;

fn sort_tools() -> impl IntoElement {
    ToggleGroup::new("sort-tools")
        .outline()
        .small()
        .child(
            Toggle::new(0)
                .icon(IconName::SortAscending)
                .accessibility_label("Oldest first"),
        )
        .child(
            Toggle::new(1)
                .icon(IconName::SortDescending)
                .accessibility_label("Newest first"),
        )
        .child(
            Toggle::new(2)
                .icon(IconName::Search)
                .accessibility_label("Search"),
        )
}

fn view_tools() -> impl IntoElement {
    ToggleGroup::new("view-tools")
        .xsmall()
        .child(
            Toggle::new(0)
                .icon(IconName::Eye)
                .accessibility_label("Preview"),
        )
        .child(
            Toggle::new(1)
                .icon(IconName::Maximize)
                .accessibility_label("Full screen"),
        )
        .child(
            Toggle::new(2)
                .icon(IconName::PanelRight)
                .accessibility_label("Side panel"),
        )
}
```

### Segmented Toggle Group

`segmented()` joins the toggles into one connected control. Only the look
changes: `on_click` still gets the new state of every toggle, and each one
still turns on and off by itself unless the group is also
[single](#single-selection).

```rust
use isonomic_ui::component::button::{Toggle, ToggleGroup, ToggleVariants as _};
use isonomic_ui::*;

struct Columns {
    shown: Vec<bool>,
}

impl Render for Columns {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = |ix: usize| self.shown.get(ix).copied().unwrap_or(false);
        ToggleGroup::new("columns")
            .segmented()
            .outline()
            .child(Toggle::new(0).label("Owner").checked(shown(0)))
            .child(Toggle::new(1).label("Due").checked(shown(1)))
            .child(Toggle::new(2).label("Status").checked(shown(2)))
            .on_click(cx.listener(|columns, states: &Vec<bool>, _, cx| {
                columns.shown = states.clone();
                cx.notify();
            }))
    }
}
```

A segmented group has no gap between its toggles, so they share one
outline. Give it a gap to keep the segmented sizes and variants with the
toggles apart:

```rust
use isonomic_ui::component::Sizable as _;
use isonomic_ui::component::button::{Toggle, ToggleGroup, ToggleVariants as _};
use isonomic_ui::*;

fn spaced() -> impl IntoElement {
    ToggleGroup::new("reactions")
        .segmented()
        .outline()
        .small()
        .gap(px(6.))
        .child(Toggle::new(0).label("Agree"))
        .child(Toggle::new(1).label("Disagree"))
        .child(Toggle::new(2).label("Unsure"))
}
```

### Single Selection

`single()` makes the group one choice among its toggles instead of a set
of separate switches. Pressing a toggle turns it on and the others off,
and pressing the one that is on turns it off, so the group can also be
empty. `on_click` still gets every toggle's new state, with at most one
`true`.

```rust
use isonomic_ui::component::button::{Toggle, ToggleGroup, ToggleVariants as _};
use isonomic_ui::*;

struct Chart {
    range: Option<usize>,
}

impl Render for Chart {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ranges = ["24 h", "7 d", "30 d", "1 y"];
        ToggleGroup::new("range")
            .single()
            .segmented()
            .outline()
            .children(ranges.iter().enumerate().map(|(ix, range)| {
                Toggle::new(ix)
                    .label(*range)
                    .checked(self.range == Some(ix))
            }))
            .on_click(cx.listener(|chart, states: &Vec<bool>, _, cx| {
                chart.range = states.iter().position(|on| *on);
                cx.notify();
            }))
    }
}
```

The group does not repair a state where several toggles are
`checked(true)`; keep no more than one on in your own data.

## Event Handling

### Individual Toggle Events

```rust
use isonomic_ui::component::WindowExt as _;
use isonomic_ui::component::button::Toggle;
use isonomic_ui::*;

fn watch_thread() -> impl IntoElement {
    Toggle::new("watch")
        .label("Watch thread")
        .on_click(|on, window, cx| {
            let note = if *on {
                "You will hear about new replies"
            } else {
                "You will not hear about this thread"
            };
            window.push_notification(note, cx);
        })
}
```

## Examples

### Toolbar with Toggle Buttons

```rust
use isonomic_ui::component::button::{Toggle, ToggleGroup};
use isonomic_ui::component::{ActiveTheme as _, IconName, Sizable as _, h_flex};
use isonomic_ui::*;

struct Viewer {
    grid: bool,
    rulers: bool,
    guides: bool,
    dark: bool,
}

impl Render for Viewer {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tools = ToggleGroup::new("viewer-tools")
            .small()
            .child(
                Toggle::new(0)
                    .icon(IconName::Frame)
                    .accessibility_label("Grid")
                    .checked(self.grid),
            )
            .child(
                Toggle::new(1)
                    .icon(IconName::Minus)
                    .accessibility_label("Rulers")
                    .checked(self.rulers),
            )
            .child(
                Toggle::new(2)
                    .icon(IconName::Asterisk)
                    .accessibility_label("Guides")
                    .checked(self.guides),
            )
            .child(
                Toggle::new(3)
                    .icon(IconName::Moon)
                    .accessibility_label("Dark canvas")
                    .checked(self.dark),
            )
            .on_click(cx.listener(|viewer, s: &Vec<bool>, _, cx| {
                (viewer.grid, viewer.rulers, viewer.guides, viewer.dark) = (s[0], s[1], s[2], s[3]);
                cx.notify();
            }));
        h_flex()
            .p_1()
            .gap_1()
            .bg(cx.theme().background)
            .border_1()
            .border_color(cx.theme().border)
            .child(tools)
    }
}
```

### Filter Interface

```rust
use isonomic_ui::component::button::{Toggle, ToggleGroup, ToggleVariants as _};
use isonomic_ui::component::label::Label;
use isonomic_ui::component::v_flex;
use isonomic_ui::*;

struct Tickets {
    open: bool,
    waiting: bool,
    closed: bool,
    mine_only: bool,
}

impl Render for Tickets {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let states = ToggleGroup::new("ticket-states")
            .outline()
            .child(Toggle::new(0).label("Open").checked(self.open))
            .child(Toggle::new(1).label("Waiting").checked(self.waiting))
            .child(Toggle::new(2).label("Closed").checked(self.closed))
            .on_click(cx.listener(|tickets, s: &Vec<bool>, _, cx| {
                (tickets.open, tickets.waiting, tickets.closed) = (s[0], s[1], s[2]);
                cx.notify();
            }));
        let mine = Toggle::new("mine-only")
            .label("Assigned to me")
            .checked(self.mine_only)
            .on_click(cx.listener(|tickets, on: &bool, _, cx| {
                tickets.mine_only = *on;
                cx.notify();
            }));
        v_flex()
            .gap_2()
            .child(Label::new("Show tickets that are"))
            .child(states)
            .child(mine)
    }
}
```

### Settings with Individual Toggles

```rust
use isonomic_ui::component::button::Toggle;
use isonomic_ui::component::label::Label;
use isonomic_ui::component::{ActiveTheme as _, IconName, h_flex, v_flex};
use isonomic_ui::*;

struct Alerts {
    sound: bool,
    badges: bool,
}

impl Alerts {
    fn row(
        title: &'static str,
        detail: &'static str,
        toggle: Toggle,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        h_flex()
            .justify_between()
            .items_center()
            .child(
                v_flex().child(Label::new(title)).child(
                    Label::new(detail)
                        .text_sm()
                        .text_color(cx.theme().muted_foreground),
                ),
            )
            .child(toggle)
    }
}

impl Render for Alerts {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let sound = Toggle::new("alert-sound")
            .icon(IconName::Bell)
            .accessibility_label("Sound")
            .checked(self.sound)
            .on_click(cx.listener(|alerts, on: &bool, _, cx| {
                alerts.sound = *on;
                cx.notify();
            }));
        let badges = Toggle::new("alert-badges")
            .icon(IconName::Info)
            .accessibility_label("Badges")
            .checked(self.badges)
            .on_click(cx.listener(|alerts, on: &bool, _, cx| {
                alerts.badges = *on;
                cx.notify();
            }));
        v_flex()
            .gap_3()
            .child(Self::row(
                "Sound",
                "Play a tone when a message arrives",
                sound,
                cx,
            ))
            .child(Self::row(
                "Badges",
                "Count unread messages on the icon",
                badges,
                cx,
            ))
    }
}
```

### Multi-select Options

```rust
use isonomic_ui::component::button::{Toggle, ToggleGroup};
use isonomic_ui::component::label::Label;
use isonomic_ui::component::v_flex;
use isonomic_ui::*;

const CUISINES: [&str; 5] = ["Thai", "Mexican", "Ethiopian", "Greek", "Korean"];

struct Preferences {
    liked: Vec<bool>,
}

impl Render for Preferences {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let toggles = CUISINES.iter().enumerate().map(|(ix, cuisine)| {
            let on = self.liked.get(ix).copied().unwrap_or(false);
            Toggle::new(ix).label(*cuisine).checked(on)
        });
        v_flex()
            .gap_2()
            .child(Label::new("What do you like to eat?"))
            .child(
                ToggleGroup::new("cuisines")
                    .children(toggles)
                    .on_click(cx.listener(|prefs, states: &Vec<bool>, _, cx| {
                        prefs.liked = states.clone();
                        cx.notify();
                    })),
            )
    }
}
```

## Best Practices

1. **Name things plainly**: a toggle's label should say exactly what it
   turns on
2. **Group what belongs together**: put related on and off choices in one
   `ToggleGroup`
3. **Make the state obvious**: on and off must be easy to tell apart
4. **Pick the right control**: toggles suit choosing things, switches suit
   settings
5. **Keep it in sync**: always pass `checked` from your real data
6. **Name icon toggles**: give each one an `accessibility_label`, and a
   tooltip where it helps
