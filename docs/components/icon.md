# Icon

An icon drawn from an SVG, either from a path in the app's assets or from
bytes held in memory, with a size, a colour and an optional rotation or
transformation. The kit ships the IBM Carbon icon set: the icons the
components use are bundled by default, and the whole set is one opt-in
away. Custom SVG bytes can be handed straight to `Icon::data`.

There are two icon name types. `isonomic_ui::assets::IconName` names every
icon in the bundled set. `isonomic_ui::component::IconName` names the
default component icons and stays as it is, so existing imports, exhaustive
`match`es and `.view(cx)` calls keep working. `Icon::new` takes either, and
a component name turns into the shared name with `.into()`. For a view of a
shared name, call `Icon::new(name).view(cx)`, or import
`isonomic_ui::component::IconNameExt` and call `name.view(cx)`.

Depending on the kit does not embed every icon in your binary. The default
`Assets` source holds only the icons the components draw. Registering
`AllAssets` embeds the whole set on native platforms; using the shared
`IconName` on its own does not. On the web, both sources load icons on
demand the first time they are drawn.

## Compatibility names

The kit keeps these names and their existing drawings so upgrading does
not change an app's icons. For new uses, pick the name in the second
column from `isonomic_ui::assets::IconName`. The gallery's Icon story
shows each pair in the current theme.

| Existing name | Carbon drawing in the catalog |
| --- | --- |
| `Inbox` | `Email` |
| `HeartOff` | `FavoriteHalf` |
| `StarOff` | `StarHalf` |
| `Frame` | `FitToScreen` |
| `MemoryStick` | `DataVolume` |
| `Replace` | `Replicate` |
| `HardDrive` | `VmdkDisk` |
| `Loader` | `Fade` |
| `Sparkles` | `MagicWand` |

`Inbox` shows an envelope. Use `Heart` and `Star` for empty outlines.
The two `Off` names show half ratings. `Sparkles` belongs to the full
catalog. The other eight names also work in the default component set.
Register the catalog names your app uses as described below.

## Map and drawing tools

The existing names keep their asset paths. The Icon story shows all four
in the current theme. Select them with `isonomic_ui::assets::IconName`.

| Tool name | Carbon drawing | What to look for |
| --- | --- | --- |
| `CompassNeedle` | Compass | A dot on the dial shows north. |
| `ResizeCorner` | Draggable | Six dots mark the drag handle. |
| `LaserPointer` | Interactive segmentation cursor | The pointer aims at a marked corner. |
| `TrapezoidOutline` | Area custom | Four vertices mark an editable boundary. |

The last two drawings indicate the kind of tool. Keep their specific
action names visible as the Toolbar story does, including in overflow.
The boundary icon describes an area and makes no promise about its shape.
`ResizeCorner` remains in the default asset source.

## Additional application icons

Keep the default `Assets` source registered. For extra icons from the set,
`icon_assets!` builds an asset source holding exactly the icons you name;
register it together with the default one. For SVG files of your own,
serve them from an asset source of your own the same way.

```rust
use std::borrow::Cow;

use isonomic_ui::assets::{Assets, icon_assets};
use isonomic_ui::*;

icon_assets!(pub ExtraIcons, [Rocket, Launch, Email]);

/// Looks in the extra icons first, then in the kit's default bundle.
struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match ExtraIcons.load(path)? {
            Some(bytes) => Ok(Some(bytes)),
            None => Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = ExtraIcons.list(path)?;
        paths.extend(Assets.list(path)?);
        paths.sort();
        paths.dedup();
        Ok(paths)
    }
}
```

Pass `AppAssets` to `isonomic_ui::application().with_assets(...)` when the
app starts.

## Import

```rust
use isonomic_ui::component::{Icon, IconName};
```

## Usage

### Basic icon

An `IconName` is an element by itself; wrap it in `Icon` to size, colour
or turn it.

```rust
use isonomic_ui::component::{Icon, IconName, h_flex};
use isonomic_ui::*;

fn bare_and_wrapped() -> impl IntoElement {
    h_flex()
        .gap_2()
        .child(IconName::Bell)
        .child(Icon::new(IconName::Inbox))
}
```

### Icon with custom size

The `Sizable` trait gives `xsmall`, `small` and `large`; `with_size` takes
`Size::Medium` or any pixel size.

```rust
use isonomic_ui::component::{Icon, IconName, Sizable as _, Size, h_flex};
use isonomic_ui::*;

fn sizes() -> impl IntoElement {
    h_flex()
        .gap_2()
        .child(Icon::new(IconName::Globe).xsmall())
        .child(Icon::new(IconName::Globe).small())
        .child(Icon::new(IconName::Globe).with_size(Size::Medium))
        .child(Icon::new(IconName::Globe).large())
        .child(Icon::new(IconName::Globe).with_size(px(20.)))
}
```

### Icon with custom color

`text_color` sets the colour; theme colours follow light and dark modes.

```rust
use isonomic_ui::component::{ActiveTheme as _, Icon, IconName};
use isonomic_ui::*;

fn favourite(cx: &App) -> impl IntoElement {
    Icon::new(IconName::StarFill).text_color(cx.theme().warning)
}

fn fixed_tint() -> impl IntoElement {
    Icon::new(IconName::Heart).text_color(hsla(0.95, 0.7, 0.55, 1.))
}
```

### Rotated icons

`rotate` turns the icon by an angle, and `transform` applies any
`Transformation`. Each replaces the one set before it.

```rust
use isonomic_ui::component::{Icon, IconName};
use isonomic_ui::*;

fn pointing_down_right() -> impl IntoElement {
    Icon::new(IconName::ArrowRight).rotate(radians(std::f32::consts::FRAC_PI_4))
}

fn turned_around() -> impl IntoElement {
    Icon::new(IconName::ChevronLeft).transform(Transformation::rotate(radians(
        std::f32::consts::PI,
    )))
}
```

### Custom SVG path

`path` draws any SVG your asset source serves.

```rust
use isonomic_ui::component::Icon;
use isonomic_ui::*;

fn team_badge() -> impl IntoElement {
    Icon::empty().path("icons/team-badge.svg")
}
```

### SVG bytes

`data` takes SVG bytes directly, so no asset path needs registering. Such
an icon works wherever an icon goes, in buttons and menu items too.

```rust
use isonomic_ui::component::Icon;
use isonomic_ui::component::button::Button;
use isonomic_ui::component::menu::PopupMenuItem;
use isonomic_ui::*;

const DIAMOND: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16">
<path d="M8 1 15 8 8 15 1 8Z" fill="currentColor"/></svg>"#;

fn diamond() -> Icon {
    Icon::default().data(DIAMOND)
}

fn upgrade_button() -> Button {
    Button::new("upgrade").icon(diamond()).label("Upgrade")
}

fn upgrade_item() -> PopupMenuItem {
    PopupMenuItem::new("Upgrade").icon(diamond())
}
```

The bytes are copied into shared storage, so they need not be `'static`,
and cloning an `Icon` shares them along with its size, colour and
transformation. The icon keeps its bytes whether it is drawn directly or
through `Icon::view(cx)`.

Whichever source is set last wins, even an empty one:

```rust
use isonomic_ui::component::Icon;

fn last_source_wins(bytes: &[u8]) -> (Icon, Icon) {
    let from_bytes = Icon::default().path("icons/old.svg").data(bytes);
    let from_path = Icon::default().data(bytes).path("icons/search.svg");
    (from_bytes, from_path)
}
```

Icons made from bytes are drawn by the renderer used for paths, so they
size, tint and spin in a loading button the same way. `loading_icon` picks the
symbol a loading button shows:

```rust
use isonomic_ui::component::Icon;
use isonomic_ui::component::button::Button;

fn syncing(search: &[u8], spinner: &[u8]) -> Button {
    Button::new("sync")
        .icon(Icon::default().data(search))
        .loading_icon(Icon::default().data(spinner))
        .loading(true)
        .label("Syncing")
}
```

Native menus take icons from bytes too and keep their platform's own
sizing and tinting. Every other icon drawn from a path still needs an
asset source that serves it.

### Custom icon types with SVG bytes

A crate of icons may offer a type per icon, each turning into an `Icon`:

```rust
use isonomic_ui::component::Icon;
use isonomic_ui::component::button::Button;

pub struct Sparkle;

impl From<Sparkle> for Icon {
    fn from(_: Sparkle) -> Self {
        Icon::default().data(br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"/>"#)
    }
}

fn magic_button() -> Button {
    Button::new("magic").icon(Sparkle).label("Suggest")
}
```

A type like this does not need `IconNamed`, which stays the way to name
icons by asset path.

### Switching icon styles at runtime

`set_icon_resolver` installs a hook that every icon drawn from a path asks
for the path to draw, including the icons inside the kit's own controls.
Return a new path to swap the icon, or `None` to keep it. Call
`cx.refresh_windows()` after changing what it returns.

```rust
use isonomic_ui::component::set_icon_resolver;
use isonomic_ui::*;

fn use_filled_icons(cx: &mut App) {
    set_icon_resolver(cx, |path, _| {
        path.strip_suffix(".svg")
            .map(|stem| SharedString::from(format!("{stem}-filled.svg")))
    });
    cx.refresh_windows();
}
```

## Available icons

The component `IconName` covers the icons the kit's own controls use. The
whole set, more than two thousand icons, is in
`isonomic_ui::assets::IconName`, listed in order in `IconName::ALL`.

### Navigation

- `ArrowLeft`, `ArrowRight`, `ArrowUp`, `ArrowDown`
- `ChevronLeft`, `ChevronRight`, `ChevronUp`, `ChevronDown`
- `ChevronsUpDown`, `ExternalLink`

### Actions

- `Check`, `Close`, `Plus`, `Minus`, `Dash`
- `Copy`, `Delete`, `Search`, `Replace`
- `Undo`, `Undo2`, `Redo`, `Redo2`, `RefreshCw`, `RotateCw`
- `Play`, `Pause`, `SortAscending`, `SortDescending`

### Files and folders

- `File`, `FileText`, `Folder`, `FolderOpen`, `FolderClosed`
- `BookOpen`, `Inbox`

### Interface

- `Settings`, `Settings2`, `Menu`, `EllipsisVertical`, `Ellipsis`
- `Info`, `Bell`, `Eye`, `EyeOff`, `Mic`, `Square`
- `Maximize`, `Minimize`, `ResizeCorner`
- `WindowClose`, `WindowMaximize`, `WindowMinimize`, `WindowRestore`

### Status and alerts

- `CircleCheck`, `CircleX`, `CircleAlert`, `TriangleAlert`, `Ban`
- `Loader`, `LoaderCircle`
- `Battery`, `BatteryCharging`, `BatteryFull`, `BatteryLow`,
  `BatteryMedium`, `BatteryWarning`

### Panels and layout

- `PanelLeft`, `PanelRight`, `PanelBottom`
- `PanelLeftOpen`, `PanelLeftClose`, `PanelRightOpen`, `PanelRightClose`,
  `PanelBottomOpen`
- `LayoutDashboard`, `Frame`, `GalleryVerticalEnd`

### People and agents

- `User`, `CircleUser`, `Bot`

### Rating and feedback

- `Heart`, `HeartOff`, `Star`, `StarFill`, `StarOff`
- `ThumbsUp`, `ThumbsDown`

### Other

- `Calendar`, `Time`, `Map`, `Globe`, `Github`, `Palette`, `Inspector`
- `Sun`, `Moon`, `Building2`, `ChartPie`, `Network`
- `Cpu`, `HardDrive`, `MemoryStick`, `SquareTerminal`
- `ALargeSmall`, `CaseSensitive`, `Asterisk`, `Isonomic`

## Icon sizes

| Size | Method | Style | Pixels |
| --- | --- | --- | --- |
| Extra small | `.xsmall()` | `size_3()` | 12 |
| Small | `.small()` | `size_3p5()` | 14 |
| Medium | `.with_size(Size::Medium)` | `size_4()` | 16 |
| Large | `.large()` | `size_6()` | 24 |
| Custom | `.with_size(px(n))` | none | n |

Without any of these, an icon takes the size of the current text.

## Build your own `IconName`

For an app's own set of icons, implement `IconNamed` on an enum of your
own. It then works anywhere that takes an icon.

```rust
use isonomic_ui::component::button::Button;
use isonomic_ui::component::{Icon, IconNamed};
use isonomic_ui::*;

#[derive(Clone, Copy)]
pub enum ShopIcon {
    Basket,
    Receipt,
    Coupon,
}

impl IconNamed for ShopIcon {
    fn path(self) -> SharedString {
        match self {
            ShopIcon::Basket => "icons/shop/basket.svg",
            ShopIcon::Receipt => "icons/shop/receipt.svg",
            ShopIcon::Coupon => "icons/shop/coupon.svg",
        }
        .into()
    }
}

fn checkout_button() -> Button {
    Button::new("checkout").icon(ShopIcon::Basket).label("Checkout")
}

fn receipt_icon() -> Icon {
    Icon::new(ShopIcon::Receipt)
}
```

To place the enum straight into an element tree, derive `IntoElement` and
implement `RenderOnce` as well:

```rust
use isonomic_ui::component::{Icon, IconNamed};
use isonomic_ui::*;

#[derive(Clone, Copy, IntoElement)]
pub enum MapIcon {
    Pin,
    Route,
}

impl IconNamed for MapIcon {
    fn path(self) -> SharedString {
        match self {
            MapIcon::Pin => "icons/map/pin.svg",
            MapIcon::Route => "icons/map/route.svg",
        }
        .into()
    }
}

impl RenderOnce for MapIcon {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        Icon::empty().path(self.path())
    }
}

fn legend() -> impl IntoElement {
    div().child(MapIcon::Pin)
}
```

The `icon_named!` macro in `isonomic_ui::component` writes such an enum for
you from a folder of SVG files, one variant per file.

## Examples

### Icon in a button

```rust
use isonomic_ui::component::button::Button;
use isonomic_ui::component::{ActiveTheme as _, Icon, IconName, Sizable as _};
use isonomic_ui::*;

fn follow_button(cx: &App) -> Button {
    Button::new("follow")
        .icon(
            Icon::new(IconName::Heart)
                .text_color(cx.theme().danger)
                .small(),
        )
        .label("Follow")
}
```

### Loading icon

`LoaderCircle` is the kit's loading mark; a button set to `loading(true)`
spins it for you.

```rust
use isonomic_ui::component::button::Button;

fn saving() -> Button {
    Button::new("save").loading(true).label("Saving")
}
```

### Status icons

```rust
use isonomic_ui::component::{ActiveTheme as _, Icon, IconName, h_flex};
use isonomic_ui::*;

fn check_results(cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    h_flex()
        .gap_2()
        .child(Icon::new(IconName::CircleCheck).text_color(theme.success))
        .child(Icon::new(IconName::CircleX).text_color(theme.danger))
        .child(Icon::new(IconName::TriangleAlert).text_color(theme.warning))
}
```

### Navigation icons

```rust
use isonomic_ui::component::{ActiveTheme as _, Icon, IconName, Sizable as _, Size};
use isonomic_ui::*;

fn back_arrow(cx: &App) -> Icon {
    Icon::new(IconName::ArrowLeft)
        .with_size(Size::Medium)
        .text_color(cx.theme().foreground)
}

fn open_menu_mark(cx: &App) -> Icon {
    Icon::new(IconName::ChevronDown)
        .xsmall()
        .text_color(cx.theme().muted_foreground)
}
```

### Compass

`Icon::compass` turns against the clockwise bearing of the map in degrees.
At zero the dot on the dial is at the top. At 90 degrees it is on the left.
The compass embeds its drawing and needs no asset source.

```rust
use isonomic_ui::component::Icon;
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::*;

fn north(bearing: f32) -> impl IntoElement {
    Button::new("north")
        .ghost()
        .icon(Icon::compass(bearing))
        .tooltip("Turn north up")
}
```

### Icons from the whole set

Names from the shared catalog go through `Icon::new` like any other.

```rust
use isonomic_ui::assets::IconName as AnyIcon;
use isonomic_ui::component::{ActiveTheme as _, Icon, Sizable as _};
use isonomic_ui::*;

fn launch_mark(cx: &App) -> Icon {
    Icon::new(AnyIcon::Rocket)
        .large()
        .text_color(cx.theme().primary)
}
```

## Notes

- Icons are drawn as SVG and take `Styled` methods like any element.
- With no size set, an icon matches the size of the surrounding text, and
  with no colour set, its colour.
- Icons never shrink in a flex row, so a long label cannot squeeze them.
- Asset paths are relative to the root of the asset source, such as
  `icons/check.svg`.
- The set is drawn on a 16-pixel grid and stays crisp when scaled to the
  other sizes.
