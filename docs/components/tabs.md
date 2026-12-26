# Tabs

A row of tabs that splits related content into sections, one visible at a
time. The bar comes in several looks and sizes, can carry controls on
either side, scrolls or folds into a menu when the tabs outgrow it, and
pairs with `TabPanels` for the content underneath.

## Import

```rust
use isonomic_ui::component::tab::{Tab, TabBar, TabPanels, TabVariant};
```

## Usage

### Basic tabs

Give the bar an id, mark the selected tab and listen for presses. The
callback receives the index of the tab that was pressed.

```rust
use isonomic_ui::component::tab::{Tab, TabBar};
use isonomic_ui::*;

fn basic() -> impl IntoElement {
    TabBar::new("project")
        .selected_index(1)
        .on_click(|ix: &usize, _window, _cx| {
            println!("switched to tab {ix}");
        })
        .child(Tab::new().label("Overview"))
        .child(Tab::new().label("Issues"))
        .child(Tab::new().label("Releases"))
}
```

### Tab variants

Each variant is a bar method; its tabs follow it.

#### Default tabs

Without a variant the tabs are bordered boxes that sit on the bar.

```rust
use isonomic_ui::component::tab::{Tab, TabBar};
use isonomic_ui::*;

fn boxed() -> impl IntoElement {
    TabBar::new("boxed")
        .selected_index(0)
        .children(["Inbox", "Sent", "Spam"])
}
```

#### Underline tabs

A line under the selected tab slides to the new one on every switch.

```rust
use isonomic_ui::component::tab::{Tab, TabBar};
use isonomic_ui::*;

fn underlined() -> impl IntoElement {
    TabBar::new("underlined")
        .underline()
        .selected_index(0)
        .child(Tab::new().label("Today"))
        .child(Tab::new().label("This week"))
        .child(Tab::new().label("This month"))
}
```

#### Pill tabs

The selected tab is filled as a rounded pill.

```rust
use isonomic_ui::component::tab::{Tab, TabBar};
use isonomic_ui::*;

fn pills() -> impl IntoElement {
    TabBar::new("pills")
        .pill()
        .selected_index(2)
        .child(Tab::new().label("Draft"))
        .child(Tab::new().label("Scheduled"))
        .child(Tab::new().label("Published"))
}
```

#### Outline tabs

The selected tab gets a rounded outline.

```rust
use isonomic_ui::component::tab::{Tab, TabBar};
use isonomic_ui::*;

fn outlined() -> impl IntoElement {
    TabBar::new("outlined")
        .outline()
        .selected_index(0)
        .child(Tab::new().label("Monthly"))
        .child(Tab::new().label("Yearly"))
}
```

#### Segmented tabs

A segmented bar reads as one control, the height of a button. Icons turn
into tabs on their own; give icon-only tabs an `aria_label`.
`segmented_outlined` draws the same control as an outlined bar on the page
colour.

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::component::tab::{Tab, TabBar};
use isonomic_ui::*;

fn segmented() -> impl IntoElement {
    TabBar::new("view-mode")
        .segmented()
        .selected_index(0)
        .child(Tab::from(IconName::LayoutDashboard).aria_label("Board"))
        .child(Tab::from(IconName::Calendar).aria_label("Calendar"))
        .children(["List", "Timeline"])
}

fn segmented_outlined() -> impl IntoElement {
    TabBar::new("range")
        .segmented_outlined()
        .selected_index(1)
        .children(["Day", "Week", "Month"])
}
```

#### Folder tabs

Folder tabs look like the index tabs on a file folder: the selected tab
rises out of the bar with rounded top corners and flows into the content
below, and thin separators split the others. Paint the area under the bar
with the theme's `tab_active` colour so the selected tab joins it.

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::tab::{Tab, TabBar};
use isonomic_ui::component::{ActiveTheme as _, IconName, Sizable as _, v_flex};
use isonomic_ui::*;

struct Files;

impl Render for Files {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .child(
                TabBar::new("open-files")
                    .folder()
                    .selected_index(0)
                    .child(
                        Tab::new().label("main.rs").suffix(
                            Button::new("close-main")
                                .ghost()
                                .xsmall()
                                .icon(IconName::Close),
                        ),
                    )
                    .child(Tab::new().label("lib.rs"))
                    .child(Tab::new().label("Cargo.toml")),
            )
            .child(div().h_24().bg(cx.theme().tab_active))
    }
}
```

#### Window tabs

Window tabs are the tabs of a desktop app's top bar: 28 px rounded tabs set
straight on the bar with no track, 2 px apart. The selected tab is white
with a soft ring and shadow, an idle tab fills grey under the pointer, and
hairlines split idle neighbours. `on_close` gives every enabled tab a close
button: it shows on the selected tab and on the tab under the pointer, and
keeps its room on the others, so no tab changes width on hover. Clicking it
runs `on_close` with the tab's index and doesn't select the tab.

```rust
use isonomic_ui::component::tab::{Tab, TabBar};
use isonomic_ui::component::{ActiveTheme as _, v_flex};
use isonomic_ui::*;

struct Shell {
    tabs: Vec<&'static str>,
    selected: usize,
}

impl Render for Shell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .child(
                TabBar::new("window-tabs")
                    .window()
                    .selected_index(self.selected)
                    .on_click(cx.listener(|this, ix: &usize, _, cx| {
                        this.selected = *ix;
                        cx.notify();
                    }))
                    .on_close(cx.listener(|this, ix: &usize, _, cx| {
                        this.tabs.remove(*ix);
                        // Keep the same tab selected, or its neighbour if it closed.
                        if this.selected > *ix || this.selected >= this.tabs.len() {
                            this.selected = this.selected.saturating_sub(1);
                        }
                        cx.notify();
                    }))
                    .children(self.tabs.iter().map(|label| Tab::new().label(*label))),
            )
            .child(div().h_24().bg(cx.theme().background))
    }
}
```

### Tab sizes

The bar takes the kit's shared sizes through `Sizable` and hands them to
its tabs.

```rust
use isonomic_ui::component::Sizable as _;
use isonomic_ui::component::tab::{Tab, TabBar};
use isonomic_ui::*;

fn compact() -> impl IntoElement {
    TabBar::new("compact").xsmall().children(["One", "Two"])
}

fn roomy() -> impl IntoElement {
    TabBar::new("roomy").large().children(["One", "Two"])
}
```

### Tabs with icons

`icon` gives a tab an icon; with no label the tab shows the icon alone.

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::component::tab::{Tab, TabBar};
use isonomic_ui::*;

fn icon_tabs() -> impl IntoElement {
    TabBar::new("panels")
        .child(Tab::new().icon(IconName::Folder).aria_label("Files"))
        .child(Tab::new().icon(IconName::Search).aria_label("Search"))
        .child(Tab::new().icon(IconName::Settings).aria_label("Settings"))
}
```

### Tabs with prefix and suffix

`prefix` and `suffix` on the bar place controls before and after the tabs,
such as history arrows or a new-tab button.

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::tab::{Tab, TabBar};
use isonomic_ui::component::{IconName, Sizable as _, h_flex};
use isonomic_ui::*;

fn with_controls() -> impl IntoElement {
    let history = h_flex()
        .gap_1()
        .child(
            Button::new("go-back")
                .ghost()
                .xsmall()
                .icon(IconName::ChevronLeft),
        )
        .child(
            Button::new("go-forward")
                .ghost()
                .xsmall()
                .icon(IconName::ChevronRight),
        );
    TabBar::new("browser")
        .prefix(history)
        .suffix(Button::new("new-tab").ghost().xsmall().icon(IconName::Plus))
        .children(["Home", "Docs", "Changelog"])
}
```

### Disabled tabs

A disabled tab is faded, ignores presses and is skipped by the arrow keys.

```rust
use isonomic_ui::component::tab::{Tab, TabBar};
use isonomic_ui::*;

fn one_disabled() -> impl IntoElement {
    TabBar::new("billing")
        .child(Tab::new().label("Plan"))
        .child(Tab::new().label("Invoices").disabled(true))
        .child(Tab::new().label("Payment"))
}
```

### Dynamic tabs

The bar holds no selection of its own: keep the index in your view, set it
from `on_click` and pass it back on the next render.

```rust
use isonomic_ui::component::tab::{Tab, TabBar};
use isonomic_ui::*;

struct Workspaces {
    names: Vec<SharedString>,
    current: usize,
}

impl Render for Workspaces {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        TabBar::new("workspaces")
            .selected_index(self.current)
            .on_click(cx.listener(|this, ix: &usize, _window, cx| {
                this.current = *ix;
                cx.notify();
            }))
            .children(self.names.iter().map(|name| Tab::new().label(name.clone())))
    }
}
```

### Tabs with a menu

`menu(true)` adds a button at the end of the bar that lists every tab in a
dropdown, which helps once there are more tabs than fit. It is off by
default.

```rust
use isonomic_ui::component::tab::{Tab, TabBar};
use isonomic_ui::*;

fn with_menu() -> impl IntoElement {
    TabBar::new("regions")
        .menu(true)
        .selected_index(0)
        .children([
            "Europe",
            "Africa",
            "Asia",
            "Oceania",
            "Americas",
            "Antarctica",
        ])
}
```

### Maximum tab width

`max_width` caps each tab. Labels set with `label` shrink with an ellipsis,
while icon-only tabs keep their size and a tab's prefix and suffix never
shrink. The overflow menu still shows the whole label. For a tab built from
your own children, call `truncate` on the part that may shrink.

```rust
use isonomic_ui::component::tab::{Tab, TabBar};
use isonomic_ui::component::{Icon, IconName, h_flex};
use isonomic_ui::*;

fn capped() -> impl IntoElement {
    let custom = Tab::new().child(
        h_flex()
            .gap_1()
            .child(Icon::new(IconName::FileText))
            .child(div().truncate().child("Quarterly planning notes")),
    );
    TabBar::new("capped")
        .max_width(px(120.))
        .menu(true)
        .child(Tab::new().label("Customer interviews, round two"))
        .child(Tab::new().label("Pricing experiments"))
        .child(custom)
}
```

### Scrollable tabs

Tabs that overflow the bar scroll sideways. Track the scroll with a
`ScrollHandle` to reveal a tab from your own code; pressing a tab already
scrolls it into view with a little of the next one showing.

```rust
use isonomic_ui::component::tab::{Tab, TabBar};
use isonomic_ui::*;

struct Channels {
    scroll: ScrollHandle,
}

impl Render for Channels {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        TabBar::new("channels")
            .track_scroll(&self.scroll)
            .children((1..=12).map(|n| Tab::new().label(format!("Channel number {n}"))))
    }
}
```

### Individual tab configuration

A single tab can carry its own prefix, suffix and press handler. The
handler runs only when the bar has no `on_click` of its own.

```rust
use isonomic_ui::component::tab::{Tab, TabBar};
use isonomic_ui::component::{Icon, IconName};
use isonomic_ui::*;

fn starred() -> impl IntoElement {
    TabBar::new("favourites").child(
        Tab::new()
            .label("Pinned")
            .prefix(Icon::new(IconName::Star))
            .suffix(Icon::new(IconName::ChevronDown))
            .on_click(|_event, _window, _cx| println!("pinned tab pressed")),
    )
}
```

## API Reference

### TabBar

| Method | Description |
| --- | --- |
| `new(id)` | Creates a bar with the given id |
| `child(tab)` / `children(tabs)` | Adds tabs; anything `Into<Tab>` works, such as a label or an `IconName` |
| `selected_index(ix)` | Marks the selected tab |
| `on_click(fn)` | Called with the index of the pressed tab |
| `prefix(element)` / `suffix(element)` | Elements before and after the tabs |
| `last_empty_space(element)` | The element filling the space after the last tab |
| `track_scroll(handle)` | Shares the bar's scroll position with a `ScrollHandle` |
| `menu(bool)` | Adds the dropdown of every tab |
| `max_width(width)` | Caps the width of each tab, truncating labels |
| `activate_on_focus(bool)` | Selects a tab as soon as the arrow keys reach it |

### TabBar variants

| Method | Description |
| --- | --- |
| `with_variant(variant)` | Sets the variant for every tab |
| `underline()` | Sliding line under the selected tab |
| `pill()` | Filled pill behind the selected tab |
| `outline()` | Outline around the selected tab |
| `segmented()` | One control, the height of a button |
| `segmented_outlined()` | Segmented, outlined on the page colour |
| `folder()` | Folder index tabs |

### Tab

| Method | Description |
| --- | --- |
| `new()` | Creates an empty tab |
| `label(text)` | The tab's text |
| `aria_label(text)` | The name read by a screen reader |
| `count(n)` | A count after the label; above 99 it reads "99+" |
| `icon(icon)` | The tab's icon |
| `with_variant(variant)`, `pill()`, `outline()`, `segmented()`, `underline()`, `folder()` | The tab's variant, normally inherited from the bar |
| `prefix(element)` / `suffix(element)` | Elements before and after the content |
| `disabled(bool)` | Fades the tab and ignores presses |
| `selected(bool)` | The selected state, normally set by the bar |
| `on_click(fn)` | The tab's own press handler |

### TabVariant

```rust
use isonomic_ui::component::tab::TabVariant;

const VARIANTS: [TabVariant; 6] = [
    TabVariant::Tab,
    TabVariant::Outline,
    TabVariant::Pill,
    TabVariant::Segmented,
    TabVariant::Underline,
    TabVariant::Folder,
];
```

`Tab` is the default; the others match the bar methods.

### Styling

`TabBar` and `Tab` both implement `Sizable`:

- `xsmall()`: the smallest size
- `small()`: a compact size
- `medium()`: the default
- `large()`: a roomier size

Both are `Styled` too: `flex_1()` on each tab shares the width evenly.

## Advanced Examples

### Custom tab content

A tab is a parent element, so it can hold any row of children, such as a
label with a small badge.

```rust
use isonomic_ui::component::tab::Tab;
use isonomic_ui::component::{ActiveTheme as _, IconName, h_flex};
use isonomic_ui::*;

fn with_badge(cx: &App) -> Tab {
    let badge = div()
        .px_1()
        .text_xs()
        .rounded(cx.theme().radius)
        .bg(cx.theme().primary)
        .text_color(cx.theme().primary_foreground)
        .child("4");
    Tab::new().child(
        h_flex()
            .gap_1()
            .items_center()
            .child(IconName::Inbox)
            .child("Mentions")
            .child(badge),
    )
}
```

### Tabs with state management

Keep the selection in the view and show the matching content under the
bar. `TabPanels` does the switching for you and builds only the shown
panel.

```rust
use isonomic_ui::component::tab::{Tab, TabBar, TabPanels};
use isonomic_ui::component::v_flex;
use isonomic_ui::*;

struct Profile {
    section: usize,
}

impl Render for Profile {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let section = self.section;
        v_flex()
            .gap_2()
            .child(
                TabBar::new("profile-sections")
                    .underline()
                    .selected_index(self.section)
                    .on_click(cx.listener(|this, ix: &usize, _window, cx| {
                        this.section = *ix;
                        cx.notify();
                    }))
                    .children(["About", "Activity", "Security"]),
            )
            .child(
                TabPanels::new("profile-panels")
                    .selected_index(section)
                    .p_3()
                    .panel("About", |_, _| "Name, photo and contact details.")
                    .panel("Activity", |_, _| "Your recent changes.")
                    .panel("Security", |_, _| "Passwords and sessions."),
            )
    }
}
```

### Tabs with close buttons

Put a close button in each tab's suffix. Stop the click from travelling on,
or the tab under it gets selected as well.

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::tab::{Tab, TabBar};
use isonomic_ui::component::{IconName, Sizable as _};
use isonomic_ui::*;

struct Documents {
    open: Vec<SharedString>,
    current: usize,
}

impl Documents {
    fn close(&mut self, ix: usize, cx: &mut Context<Self>) {
        if self.open.len() <= 1 {
            return;
        }
        self.open.remove(ix);
        if self.current >= ix && self.current > 0 {
            self.current -= 1;
        }
        cx.notify();
    }
}

impl Render for Documents {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tabs = self.open.iter().enumerate().map(|(ix, title)| {
            let close = Button::new(("close-doc", ix))
                .ghost()
                .xsmall()
                .icon(IconName::Close)
                .on_click(cx.listener(move |this, _, _window, cx| {
                    cx.stop_propagation();
                    this.close(ix, cx);
                }));
            Tab::new().label(title.clone()).suffix(close)
        });
        TabBar::new("documents")
            .selected_index(self.current)
            .on_click(cx.listener(|this, ix: &usize, _window, cx| {
                this.current = *ix;
                cx.notify();
            }))
            .children(tabs)
    }
}
```

## Keyboard

The bar is one stop in the tab order. Pressing `Tab` lands on the selected
tab, or on the first enabled tab when nothing is selected, and the next
`Tab` moves past the bar.

| Key | Action |
| --- | --- |
| `Left` / `Right` | Focus the previous or next enabled tab, wrapping around. Right-to-left layouts flip the two keys. |
| `Home` / `End` | Focus the first or last enabled tab. |
| `Enter` / `Space` | Select the focused tab, as a press would. |

Focus moving does not change the selection unless the bar has
`activate_on_focus(true)`. Disabled tabs are passed over.

## Notes

- The bar decides which tab is selected; tabs pick that up from it
- A tab's own `on_click` is ignored once the bar has an `on_click`
- Tabs take the bar's variant and size
- `menu(true)` lists all the tabs in a dropdown for crowded bars
- Tabs that do not fit scroll sideways
- For panes whose tabs drag and close, use the dock

## Overview

Tabs with their panels: a sliding indicator, keyboard movement, counts and
panels that are built only when shown. The underline and pill variants of
`TabBar` match the two common looks, and `TabPanels` holds the content.

## Usage with your data

Build the tabs and panels from your own data, with a count on the tabs
that have items behind them. `keep_mounted` keeps a panel's state, such as
its scroll position, once it has been shown.

```rust
use isonomic_ui::component::tab::{Tab, TabBar, TabPanels};
use isonomic_ui::component::v_flex;
use isonomic_ui::*;

struct Reply {
    answer: SharedString,
    citations: Vec<SharedString>,
    tab: usize,
}

impl Render for Reply {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let answer = self.answer.clone();
        let citations = self.citations.clone();
        v_flex()
            .child(
                TabBar::new("reply-tabs")
                    .pill()
                    .selected_index(self.tab)
                    .on_click(cx.listener(|this, ix: &usize, _window, cx| {
                        this.tab = *ix;
                        cx.notify();
                    }))
                    .child(Tab::new().label("Answer"))
                    .child(Tab::new().label("Citations").count(self.citations.len())),
            )
            .child(
                TabPanels::new("reply-panels")
                    .selected_index(self.tab)
                    .keep_mounted(true)
                    .panel("Answer", move |_, _| div().child(answer))
                    .panel("Citations", move |_, _| {
                        v_flex().children(citations.into_iter().map(|line| div().child(line)))
                    }),
            )
    }
}
```

## Props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `TabBar::selected_index` | `usize` | none | The selected tab; keep it in your view. |
| `TabBar::on_click` | `Fn(&usize, &mut Window, &mut App)` | none | Called with the index of the pressed tab. |
| `TabBar::underline` / `pill` | variant | `TabVariant::Tab` | A sliding line under the selected tab, or a pill behind it. |
| `TabBar::activate_on_focus` | `bool` | `false` | `true` selects as the arrow keys move; `false` waits for `Enter` or `Space`. |
| `Tab::aria_label` | `impl Into<SharedString>` | the label | The name a screen reader announces. |
| `Tab::count` | `usize` | none | A small count after the label. |
| `TabPanels::panel` | `FnOnce(&mut Window, &mut App) -> impl IntoElement` | none | Adds a panel, built only while it shows. |
| `TabPanels::keep_mounted` | `bool` | `false` | Keeps panels alive after they were first shown. |
