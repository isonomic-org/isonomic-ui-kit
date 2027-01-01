# Button

A pressable control in several styles and sizes. A button can carry a
label, an icon or both, show a spinner or a progress ring while work is
under way, and join other buttons in a group that behaves like a set of
toggles.

## Import

```rust
use isonomic_ui::component::Sizable as _;
use isonomic_ui::component::button::{Button, ButtonGroup, ButtonVariants as _};
```

## Usage

The smallest useful button is an id, a label and a style:

```rust
use isonomic_ui::component::Sizable as _;
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::*;

fn publish() -> impl IntoElement {
    Button::new("publish")
        .primary()
        .small()
        .label("Publish post")
}
```

### Basic button

`on_click` receives the click event, the window and the app.

```rust
use isonomic_ui::component::button::Button;
use isonomic_ui::*;

fn refresh() -> impl IntoElement {
    Button::new("refresh")
        .label("Refresh feed")
        .on_click(|_event, _window, _cx| println!("refreshing"))
}
```

### Variants

`ButtonVariants` gives every button the same set of styles. Without one, a
button uses the secondary style.

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::h_flex;
use isonomic_ui::*;

fn every_style() -> impl IntoElement {
    h_flex()
        .gap_2()
        .child(Button::new("v-primary").primary().label("Primary"))
        .child(Button::new("v-secondary").label("Secondary"))
        .child(Button::new("v-danger").danger().label("Remove"))
        .child(Button::new("v-warning").warning().label("Caution"))
        .child(Button::new("v-success").success().label("Done"))
        .child(Button::new("v-info").info().label("Details"))
        .child(Button::new("v-ghost").ghost().label("Ghost"))
        .child(Button::new("v-link").link().label("Read more"))
        .child(Button::new("v-text").text().label("Plain"))
}
```

### Outline buttons

`outline` is not a style of its own: it draws any style as a border with
no fill.

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::h_flex;
use isonomic_ui::*;

fn outlined() -> impl IntoElement {
    h_flex()
        .gap_2()
        .child(Button::new("o-primary").primary().outline().label("Invite"))
        .child(Button::new("o-danger").danger().outline().label("Revoke"))
}
```

### Compact button

`compact` trims the padding, for buttons packed into toolbars or table
rows.

```rust
use isonomic_ui::component::button::Button;
use isonomic_ui::*;

fn tight() -> impl IntoElement {
    Button::new("tight").label("Apply").compact()
}
```

### Sizes

Buttons take the kit's shared sizes through the `Sizable` trait; medium
is the default.

```rust
use isonomic_ui::component::Sizable as _;
use isonomic_ui::component::button::Button;
use isonomic_ui::component::h_flex;
use isonomic_ui::*;

fn sizes() -> impl IntoElement {
    h_flex()
        .gap_2()
        .child(Button::new("s-xs").xsmall().label("Tiny"))
        .child(Button::new("s-sm").small().label("Small"))
        .child(Button::new("s-md").label("Medium"))
        .child(Button::new("s-lg").large().label("Large"))
}
```

### With icons

`icon` takes anything that becomes a button icon:

- an `IconName` or an `Icon`, for a fixed symbol;
- a `Spinner`, for work of unknown length;
- a `ProgressCircle`, for work whose share done is known.

Each one follows the button's size.

#### Icon types

```rust
use isonomic_ui::component::button::Button;
use isonomic_ui::component::{Icon, IconName, h_flex};
use isonomic_ui::*;

fn icons() -> impl IntoElement {
    h_flex()
        .gap_2()
        .child(
            Button::new("i-approve")
                .icon(IconName::Check)
                .label("Approve"),
        )
        .child(
            Button::new("i-star")
                .icon(Icon::new(IconName::Star))
                .label("Star"),
        )
        .child(
            Button::new("i-find")
                .icon(IconName::Search)
                .accessibility_label("Find"),
        )
}
```

#### Spinner icon

A spinner tells people the action is still running. It can take its own
colour or spin a custom icon.

```rust
use isonomic_ui::component::button::Button;
use isonomic_ui::component::spinner::Spinner;
use isonomic_ui::component::{ActiveTheme as _, IconName, h_flex};
use isonomic_ui::*;

fn spinners(cx: &App) -> impl IntoElement {
    h_flex()
        .gap_2()
        .child(
            Button::new("sp-plain")
                .icon(Spinner::new())
                .label("Fetching"),
        )
        .child(
            Button::new("sp-tinted")
                .icon(Spinner::new().color(cx.theme().info))
                .label("Indexing"),
        )
        .child(
            Button::new("sp-renew")
                .icon(Spinner::new().icon(IconName::RefreshCw))
                .label("Reconnecting"),
        )
}
```

#### Progress circle icon

A progress ring shows how far along the work is, from 0 to 100.

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::progress::ProgressCircle;
use isonomic_ui::component::{ActiveTheme as _, Sizable as _, v_flex};
use isonomic_ui::*;

fn progress(cx: &App) -> impl IntoElement {
    v_flex()
        .gap_2()
        .child(
            Button::new("p-upload")
                .icon(ProgressCircle::new("upload-ring").value(30.))
                .label("Uploading"),
        )
        .child(
            Button::new("p-export")
                .primary()
                .icon(
                    ProgressCircle::new("export-ring")
                        .value(90.)
                        .color(cx.theme().primary_foreground),
                )
                .label("Exporting"),
        )
        .child(
            Button::new("p-small")
                .small()
                .icon(ProgressCircle::new("small-ring").value(50.))
                .label("Syncing"),
        )
}
```

#### Changing the icon with state

Pick the icon from your view's state on each render, for instance a
download arrow that turns into a ring once the transfer starts.

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::component::button::Button;
use isonomic_ui::component::progress::ProgressCircle;
use isonomic_ui::*;

struct DownloadButton {
    done: f32,
    running: bool,
}

impl Render for DownloadButton {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let button = Button::new("fetch-report");
        if self.running {
            button
                .icon(ProgressCircle::new("fetch-ring").value(self.done))
                .label("Downloading")
        } else {
            button.icon(IconName::ArrowDown).label("Download report")
        }
    }
}
```

#### Loading state with icons

`loading(true)` stops the button reacting to presses and shows a spinner.
A spinner or progress ring that is already the icon stays; an ordinary
icon is swapped for the spinner; a button with no icon gains one before
its label. `loading_icon` picks the icon the spinner turns.

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::component::button::Button;
use isonomic_ui::component::h_flex;
use isonomic_ui::*;

fn busy(saving: bool) -> impl IntoElement {
    h_flex()
        .gap_2()
        .child(
            Button::new("l-save")
                .icon(IconName::Check)
                .label("Save draft")
                .loading(saving),
        )
        .child(Button::new("l-plain").label("Submit").loading(saving))
        .child(
            Button::new("l-custom")
                .label("Retry")
                .loading_icon(IconName::RefreshCw)
                .loading(saving),
        )
}
```

### With a dropdown caret

`dropdown_caret(true)` adds a downward caret after the label, for buttons
that open a menu.

```rust
use isonomic_ui::component::button::Button;
use isonomic_ui::*;

fn more() -> impl IntoElement {
    Button::new("more")
        .label("More actions")
        .dropdown_caret(true)
}
```

### Button states

Buttons can be disabled, loading or selected. A loading button is as inert
as a disabled one but keeps its normal look.

```rust
use isonomic_ui::component::button::Button;
use isonomic_ui::component::{Disableable as _, Selectable as _, h_flex};
use isonomic_ui::*;

fn states() -> impl IntoElement {
    h_flex()
        .gap_2()
        .child(Button::new("st-off").label("Unavailable").disabled(true))
        .child(Button::new("st-wait").label("Working").loading(true))
        .child(Button::new("st-on").label("Chosen").selected(true))
}
```

## Button group

A group joins buttons edge to edge.

```rust
use isonomic_ui::component::button::{Button, ButtonGroup};
use isonomic_ui::*;

fn alignment() -> impl IntoElement {
    ButtonGroup::new("align")
        .child(Button::new("align-left").label("Left"))
        .child(Button::new("align-center").label("Center"))
        .child(Button::new("align-right").label("Right"))
}
```

### Toggle button group

Mark the chosen buttons as selected and listen with `on_click`, which
receives the indices that were pressed. `multiple(true)` lets several be
chosen at once.

```rust
use isonomic_ui::component::Selectable as _;
use isonomic_ui::component::button::{Button, ButtonGroup};
use isonomic_ui::*;

fn text_style(bold: bool, italic: bool) -> impl IntoElement {
    ButtonGroup::new("text-style")
        .multiple(true)
        .child(Button::new("bold").label("Bold").selected(bold))
        .child(Button::new("italic").label("Italic").selected(italic))
        .child(Button::new("under").label("Underline"))
        .on_click(|pressed: &Vec<usize>, _window, _cx| println!("pressed {pressed:?}"))
}
```

### Plain buttons

A group is read out as on/off switches. Call `plain` for buttons that each do
something, such as zoom in and zoom out, and give each its own `on_click`.
`layout` stands them one above the other, and `floating` puts them on a raised
surface that reads over a map or a picture.

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::component::button::{Button, ButtonGroup, ButtonVariants as _};
use isonomic_ui::*;

fn zoom() -> impl IntoElement {
    ButtonGroup::new("zoom")
        .plain()
        .floating()
        .layout(Axis::Vertical)
        .accessibility_label("Zoom")
        .child(
            Button::new("zoom-in")
                .ghost()
                .icon(IconName::Plus)
                .tooltip("Zoom in")
                .on_click(|_, _, _| println!("closer")),
        )
        .child(
            Button::new("zoom-out")
                .ghost()
                .icon(IconName::Minus)
                .tooltip("Zoom out")
                .on_click(|_, _, _| println!("farther")),
        )
}
```

## Custom variant

A custom style fills the button with its `color`, like the tinted danger,
warning, success and info styles, and paints `hover` and `active` exactly
as given, so pass the same hue at a stronger opacity for those.

```rust
use isonomic_ui::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use isonomic_ui::component::{ActiveTheme as _, Colorize as _};
use isonomic_ui::*;

fn branded(cx: &App) -> impl IntoElement {
    let tint = cx.theme().chart_3;
    let style = ButtonCustomVariant::new(cx)
        .color(tint.opacity(0.2))
        .foreground(tint)
        .hover(tint.opacity(0.35))
        .active(tint.opacity(0.45));
    Button::new("branded").custom(style).label("Try the beta")
}
```

## API Reference

- [`Button`]: a single pressable control.
- [`ButtonGroup`]: buttons joined in a row or column, optionally acting as
  toggles.
- [`ButtonCustomVariant`]: the colours of a custom style.

[`Button`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/button/button.rs
[`ButtonGroup`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/button/button_group.rs
[`ButtonCustomVariant`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/button/button.rs

## Examples

### With a tooltip

`tooltip_placement` names the side you would like the hint on, for both
`tooltip` and `tooltip_with_action`. When there is no room there, the hint
moves to the opposite side. Leave it out for automatic placement.

```rust
use isonomic_ui::component::Placement;
use isonomic_ui::component::button::Button;
use isonomic_ui::*;

fn hinted() -> impl IntoElement {
    Button::new("archive")
        .label("Archive")
        .tooltip("Moves the thread out of your inbox")
        .tooltip_placement(Placement::Top)
}
```

### Custom children

Anything can go inside a button as a child, such as a label with an icon
after it.

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::{IconName, h_flex};
use isonomic_ui::*;

fn send() -> impl IntoElement {
    Button::new("send").primary().child(
        h_flex()
            .items_center()
            .gap_1()
            .child("Send")
            .child(IconName::ArrowUp),
    )
}
```

## Overview

Buttons in primary, secondary, ghost, danger and the other tinted styles,
with icons, four sizes and a loading state that keeps the label readable.

## When to use

- Anything a person sets off: saving a form, sending a message, opening a
  dialog.
- Actions that take a moment, where the loading state shows that work is
  in progress without hiding what the button does.

## When not to use

- Moving to another place in the app: use the `link` style or a `Link`,
  so it reads as navigation.
- Switching between views: tabs or a segmented `ToggleGroup` show which
  view is current.

## Usage with your data

A dialog footer usually pairs a quiet way out with the main action:

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::h_flex;
use isonomic_ui::*;

fn footer() -> impl IntoElement {
    h_flex()
        .gap_2()
        .justify_end()
        .child(Button::new("dismiss").ghost().label("Not now"))
        .child(Button::new("confirm").primary().label("Upgrade plan"))
}
```

## More examples

### Destructive

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::*;

fn remove_member() -> impl IntoElement {
    Button::new("remove-member")
        .danger()
        .icon(IconName::Delete)
        .label("Remove member")
        .on_click(|_event, _window, _cx| println!("removing"))
}
```

### Loading

```rust
use isonomic_ui::component::button::Button;
use isonomic_ui::*;

fn request(pending: bool) -> impl IntoElement {
    Button::new("request")
        .label("Ask for access")
        .loading(pending)
}
```

### Icon buttons

A button with an icon and no label becomes square. Give it an
`accessibility_label` so it has a name.

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::{IconName, Sizable as _};
use isonomic_ui::*;

fn add_row() -> impl IntoElement {
    Button::new("add-row")
        .ghost()
        .small()
        .icon(IconName::Plus)
        .accessibility_label("Add row")
}
```

## Props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `primary` / `secondary` / `danger` / `warning` / `success` / `info` / `ghost` / `link` / `text` | `ButtonVariants` | `secondary` | The style of the button. |
| `custom` | `ButtonCustomVariant` | none | A style built from your own colours. |
| `outline` | none | off | Draws the style as a border without a fill. |
| `xsmall` / `small` / `large` / `with_size` | `Sizable` | medium | The button's height and padding. |
| `label` | `impl Into<SharedString>` | none | The text; without it the button is an icon button. |
| `icon` | `impl Into<ButtonIcon>` | none | An icon, spinner or progress ring before the label. |
| `loading` | `bool` | `false` | Shows a spinner, ignores presses and announces "busy". |
| `disabled` | `bool` | `false` | Turns the button off with the disabled look. |
| `selected` | `bool` | `false` | Paints the selected look. |
| `on_click` | `Fn(&ClickEvent, &mut Window, &mut App)` | none | Runs on a press. |

## More props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `compact` | none | off | Less padding. |
| `rounded` | `impl Into<ButtonRounded>` | theme radius | The corner radius. |
| `icon_size` | `impl Into<Size>` | the button's size | Sizes the icon apart from the button. |
| `loading_icon` | `impl Into<Icon>` | spinner | The icon the loading spinner turns. |
| `dropdown_caret` | `bool` | `false` | Adds a caret after the label. |
| `truncate_label` | `bool` | `false` | Ends a long label in an ellipsis instead of growing. |
| `tooltip` / `tooltip_with_action` | `impl Into<SharedString>` | none | A hint on hover, optionally with the shortcut of an action. |
| `tooltip_placement` | `Placement` | automatic | The preferred side for the tooltip. |
| `on_hover` | `Fn(&bool, &mut Window, &mut App)` | none | Runs when the pointer enters or leaves. |
| `accessibility_label` | `impl Into<SharedString>` | the label | The name screen readers announce. |
| `toggled` | `bool` | none | Announces the button as a toggle with this pressed state. |
| `focus_ring_color` | `Hsla` | theme ring | Sets the keyboard ring and matching border on a tinted surface. Ring visibility still follows the theme. |
| `track_focus` / `tab_index` / `tab_stop` | `&FocusHandle` / `isize` / `bool` | own handle / `0` / `true` | How the button joins keyboard focus; your own handle lets you focus it and restore focus to it. |

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Enter` or `Space` | Presses the focused button. |
| `Tab` | Moves focus to the next button, unless `tab_stop(false)` is set. |

## Accessibility

- Buttons are announced with the button role, or the link role in the
  `link` style, and their label as the name.
- A loading button stays in the focus order and adds "busy" to its
  description instead of becoming disabled.
- Icon-only buttons have no visible text, so give each one an
  `accessibility_label`.
- `toggled` announces a button that stays pressed, with its pressed state.

## Motion

- The pointer turns into a pointing hand over a button that can be
  pressed, and back to an arrow while it is disabled or loading.
- Loading swaps the icon for a turning spinner; a progress ring fills as
  its value rises.

## Responsive behavior

- A button is as wide as its content; with `truncate_label(true)` it can
  shrink and the label ends in an ellipsis while the icon and caret stay
  in view.
- Colours come from the active theme, so light and dark modes follow the
  rest of the application.

## Related

- `DropdownButton`: a button with an attached menu.
- `Toggle` and `ToggleGroup`: buttons that stay pressed.
- `Link`: text that navigates.
