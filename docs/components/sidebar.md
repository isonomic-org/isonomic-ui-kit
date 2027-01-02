# Sidebar

The navigation column of an application. A sidebar holds a header, groups
of menu rows with optional nested rows, and a footer, and it can collapse to
a strip of icons or slide out of the layout. It suits app navigation,
admin panels and any deep, branching set of pages.

## Import

```rust
use isonomic_ui::component::sidebar::{
    Sidebar, SidebarCollapsible, SidebarFooter, SidebarGroup, SidebarHeader, SidebarMenu,
    SidebarMenuItem, SidebarToggleButton,
};
```

## Usage

### Basic sidebar

Give the sidebar an id, then add groups that each hold a menu of rows. The
header and footer take any element.

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::component::sidebar::{
    Sidebar, SidebarFooter, SidebarGroup, SidebarHeader, SidebarMenu, SidebarMenuItem,
};
use isonomic_ui::*;

fn basic() -> impl IntoElement {
    Sidebar::new("app-nav")
        .header(SidebarHeader::new().child("Harbour CRM"))
        .child(
            SidebarGroup::new("Workspace").child(
                SidebarMenu::new()
                    .child(
                        SidebarMenuItem::new("Inbox")
                            .icon(IconName::Inbox)
                            .on_click(|_, _window, _cx| println!("open inbox")),
                    )
                    .child(
                        SidebarMenuItem::new("Calendar")
                            .icon(IconName::Calendar)
                            .on_click(|_, _window, _cx| println!("open calendar")),
                    ),
            ),
        )
        .footer(SidebarFooter::new().child("Signed in as Ines"))
}
```

### Collapsible sidebar

Keep the collapsed state in your view and pass it to `collapsed`; a
`SidebarToggleButton` flips it. By default the sidebar shrinks to its icons
(`SidebarCollapsible::Icon`); `Offcanvas` slides it out of the layout
instead, and `None` (or `collapsible(false)`) keeps it open. The header is
your own element, so leave its text out while collapsed.

```rust
use isonomic_ui::component::sidebar::{
    Sidebar, SidebarCollapsible, SidebarGroup, SidebarHeader, SidebarMenu, SidebarMenuItem,
    SidebarToggleButton,
};
use isonomic_ui::component::{Icon, IconName, h_flex};
use isonomic_ui::prelude::FluentBuilder as _;
use isonomic_ui::*;

struct Shell {
    collapsed: bool,
}

impl Render for Shell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let collapsed = self.collapsed;
        let sidebar = Sidebar::new("shell-nav")
            .collapsible(SidebarCollapsible::Icon)
            .collapsed(collapsed)
            .header(
                SidebarHeader::new()
                    .child(Icon::new(IconName::LayoutDashboard))
                    .when(!collapsed, |this| this.child("Dashboard")),
            )
            .child(SidebarGroup::new("Files").child(
                SidebarMenu::new().child(SidebarMenuItem::new("Documents").icon(IconName::Folder)),
            ));
        let toggle = SidebarToggleButton::new()
            .collapsed(collapsed)
            .accessibility_label("Toggle sidebar")
            .on_click(cx.listener(|this, _, _window, cx| {
                this.collapsed = !this.collapsed;
                cx.notify();
            }));
        h_flex().h_full().child(sidebar).child(toggle)
    }
}
```

### Nested menu items

`children` gives a row a submenu that opens from its caret. `default_open`
opens it on the first render, and `click_to_open` lets a press on the row
itself open it too.

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::component::sidebar::SidebarMenuItem;

fn projects() -> SidebarMenuItem {
    SidebarMenuItem::new("Projects")
        .icon(IconName::FolderOpen)
        .default_open(true)
        .click_to_open(true)
        .children([
            SidebarMenuItem::new("Website").on_click(|_, _window, _cx| println!("website")),
            SidebarMenuItem::new("Billing service")
                .active(true)
                .on_click(|_, _window, _cx| println!("billing")),
            SidebarMenuItem::new("Mobile app").on_click(|_, _window, _cx| println!("mobile")),
        ])
}
```

### Keyboard navigation

Each enabled row is a Tab stop by default. Enter and Space press the row.
Up and Down move through the rows and foldable headings in display order.
Tab and Shift-Tab continue through the window's focus order. Use
`focusable(false)` for a pointer-only row that duplicates a keyboard action.
Disabled rows are skipped automatically.

When updating an existing sidebar, check the order between its heading,
navigation rows, foldable groups and the next control in the window.
Explicit `focusable(true)` calls can be removed.

Give a row a stable `id` when rows are inserted or reordered, so a UI test
can find it wherever it lands:

```rust
use isonomic_ui::component::sidebar::SidebarMenuItem;
use isonomic_ui::*;

struct Account {
    id: SharedString,
    name: SharedString,
}

fn account_row(account: &Account) -> SidebarMenuItem {
    SidebarMenuItem::new(account.name.clone())
        .id(account.id.clone())
}
```

### Multiple groups

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::component::sidebar::{Sidebar, SidebarGroup, SidebarMenu, SidebarMenuItem};
use isonomic_ui::*;

fn groups() -> impl IntoElement {
    Sidebar::new("store-nav")
        .child(
            SidebarGroup::new("Sales").child(
                SidebarMenu::new()
                    .child(SidebarMenuItem::new("Overview").icon(IconName::LayoutDashboard))
                    .child(SidebarMenuItem::new("Reports").icon(IconName::ChartPie)),
            ),
        )
        .child(
            SidebarGroup::new("Catalogue").child(
                SidebarMenu::new()
                    .child(SidebarMenuItem::new("Products").icon(IconName::Frame))
                    .child(SidebarMenuItem::new("Pages").icon(IconName::FileText))
                    .child(SidebarMenuItem::new("Markets").icon(IconName::Globe)),
            ),
        )
        .child(
            SidebarGroup::new("Admin").child(
                SidebarMenu::new()
                    .child(SidebarMenuItem::new("Preferences").icon(IconName::Settings))
                    .child(SidebarMenuItem::new("Staff").icon(IconName::CircleUser)),
            ),
        )
}
```

### Foldable groups

`foldable(true)` turns a group's label into a toggle that folds its rows
away; `default_open(false)` starts it folded.

```rust
use isonomic_ui::component::sidebar::{SidebarGroup, SidebarMenu, SidebarMenuItem};

fn archived() -> SidebarGroup<SidebarMenu> {
    SidebarGroup::new("Archived")
        .foldable(true)
        .default_open(false)
        .child(
            SidebarMenu::new()
                .child(SidebarMenuItem::new("Spring campaign"))
                .child(SidebarMenuItem::new("Old pricing")),
        )
}
```

To keep whether a group is open yourself, for instance to open the group
of a row picked from a search, pass `open` and handle `on_toggle`. Pressing
the label then calls `on_toggle` with the state it asks for, and the group
changes when you render it again.

```rust
use isonomic_ui::component::sidebar::{SidebarGroup, SidebarMenu, SidebarMenuItem};
use isonomic_ui::*;

struct Nav {
    archived_open: bool,
}

impl Nav {
    fn archived(&self, cx: &mut Context<Self>) -> SidebarGroup<SidebarMenu> {
        SidebarGroup::new("Archived")
            .open(self.archived_open)
            .on_toggle(cx.listener(|nav, open: &bool, _, cx| {
                nav.archived_open = *open;
                cx.notify();
            }))
            .child(SidebarMenu::new().child(SidebarMenuItem::new("Spring campaign")))
    }
}
```

### Section headings with icons

`icon` turns a group's label into a section heading: a row as tall as the
items, the icon leading, the label in full ink and medium weight, and
`count` after it in faint figures. On a foldable group the chevron moves to
the far end of the row. It points down while the group is open and toward
the end edge while it is folded. The whole row shows the pointing hand,
takes the wash under the pointer and a deeper wash while held. A group with
an empty label that does not fold has no heading at all, which suits a
block of top-level rows above the sections.

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::component::sidebar::{SidebarGroup, SidebarMenu, SidebarMenuItem};

fn sections() -> [SidebarGroup<SidebarMenu>; 2] {
    [
        SidebarGroup::new("").child(
            SidebarMenu::new().child(SidebarMenuItem::new("Overview").icon(IconName::BookOpen)),
        ),
        SidebarGroup::new("Inbox")
            .icon(IconName::Inbox)
            .count("2")
            .foldable(true)
            .child(
                SidebarMenu::new()
                    .child(SidebarMenuItem::new("Unread"))
                    .child(SidebarMenuItem::new("Flagged")),
            ),
    ]
}
```

### With badges and suffixes

`suffix` takes a closure that builds the element at the end of the row: a
count, a switch or an icon. It is hidden while the sidebar is collapsed.

```rust
use isonomic_ui::component::badge::Badge;
use isonomic_ui::component::sidebar::SidebarMenuItem;
use isonomic_ui::component::switch::Switch;
use isonomic_ui::component::{Icon, IconName, Sizable as _};
use isonomic_ui::*;

fn rows() -> [SidebarMenuItem; 3] {
    [
        SidebarMenuItem::new("Alerts")
            .icon(IconName::Bell)
            .suffix(|_, _| Badge::new().count(3).child(Icon::new(IconName::Bell))),
        SidebarMenuItem::new("Night mode")
            .icon(IconName::Moon)
            .suffix(|_, _| {
                Switch::new("night-mode")
                    .checked(false)
                    .xsmall()
                    .accessibility_label("Night mode")
            }),
        SidebarMenuItem::new("Integrations")
            .icon(IconName::Network)
            .suffix(|_, _| Icon::new(IconName::ChevronRight)),
    ]
}
```

### Right-side placement

`side(Side::Right)` puts the sidebar on the end edge. In a right-to-left
layout the sides swap.

```rust
use isonomic_ui::component::sidebar::{
    Sidebar, SidebarGroup, SidebarHeader, SidebarMenu, SidebarMenuItem,
};
use isonomic_ui::component::{IconName, Side};
use isonomic_ui::*;

fn inspector() -> impl IntoElement {
    Sidebar::new("inspector")
        .side(Side::Right)
        .w(px(300.))
        .header(SidebarHeader::new().child("Inspector"))
        .child(
            SidebarGroup::new("Panels").child(
                SidebarMenu::new()
                    .child(SidebarMenuItem::new("Find").icon(IconName::Search))
                    .child(SidebarMenuItem::new("Terminal").icon(IconName::SquareTerminal)),
            ),
        )
}
```

### Context menus

`context_menu` builds a menu that opens on a right-click on the row:

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::component::sidebar::SidebarMenuItem;
use isonomic_ui::*;

actions!(project_row, [Rename, Duplicate, Archive]);

fn project_row() -> SidebarMenuItem {
    SidebarMenuItem::new("Launch plan")
        .icon(IconName::Folder)
        .context_menu(|menu, _window, _cx| {
            menu.link("Open the wiki page", "https://wiki.example/launch")
                .separator()
                .menu("Rename", Box::new(Rename))
                .menu("Duplicate", Box::new(Duplicate))
                .separator()
                .menu_destructive("Archive", Box::new(Archive))
        })
}
```

### Custom width and styling

`Sidebar` implements `Styled`: its width sets the open width, and the
padding of each region and the gap between groups have methods of their
own.

```rust
use isonomic_ui::component::sidebar::{Sidebar, SidebarGroup, SidebarHeader, SidebarMenu};
use isonomic_ui::*;

fn roomy() -> Sidebar<SidebarGroup<SidebarMenu>> {
    Sidebar::new("roomy-nav")
        .w(px(280.))
        .content_gap(px(12.))
        .header_padding(Edges {
            top: px(16.),
            right: px(16.),
            bottom: px(8.),
            left: px(16.),
        })
        .header(SidebarHeader::new().p_2().child("Roomy sidebar"))
}
```

### Interactive header with a popup menu

`SidebarHeader` and `SidebarFooter` implement `DropdownMenu`, so a press on
them can open a menu, such as a workspace switcher:

```rust
use isonomic_ui::component::menu::{DropdownMenu as _, PopupMenuItem};
use isonomic_ui::component::sidebar::SidebarHeader;
use isonomic_ui::component::{Icon, IconName, h_flex};
use isonomic_ui::*;

fn workspace_switcher() -> impl IntoElement {
    SidebarHeader::new()
        .child(
            h_flex()
                .gap_2()
                .child(Icon::new(IconName::Building2))
                .child("North Studio")
                .child(Icon::new(IconName::ChevronsUpDown)),
        )
        .dropdown_menu(|menu, _window, _cx| {
            menu.item(
                PopupMenuItem::new("North Studio")
                    .checked(true)
                    .on_click(|_, _window, _cx| {}),
            )
            .item(
                PopupMenuItem::new("South Studio")
                    .on_click(|_, _window, _cx| println!("switch workspace")),
            )
        })
}
```

### Footer with user information

```rust
use isonomic_ui::component::sidebar::SidebarFooter;
use isonomic_ui::component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};
use isonomic_ui::prelude::FluentBuilder as _;
use isonomic_ui::*;

fn signed_in(collapsed: bool, cx: &App) -> impl IntoElement {
    let muted = cx.theme().muted_foreground;
    SidebarFooter::new()
        .justify_between()
        .child(
            h_flex()
                .gap_2()
                .child(Icon::new(IconName::CircleUser))
                .when(!collapsed, |this| {
                    this.child(
                        v_flex().child("Ines Duarte").child(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .child("ines@north.example"),
                        ),
                    )
                }),
        )
        .when(!collapsed, |this| this.child(Icon::new(IconName::Ellipsis)))
}
```

### Responsive sidebar

Read the window's width while rendering and collapse the sidebar on narrow
windows:

```rust
use isonomic_ui::component::sidebar::{Sidebar, SidebarHeader, SidebarMenu, SidebarMenuItem};
use isonomic_ui::component::{Icon, IconName};
use isonomic_ui::*;

struct Layout {
    collapsed_by_hand: bool,
}

impl Render for Layout {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let narrow = window.viewport_size().width < px(768.);
        let header = if narrow {
            SidebarHeader::new().child(Icon::new(IconName::Menu))
        } else {
            SidebarHeader::new().child("Harbour CRM")
        };
        Sidebar::new("responsive-nav")
            .collapsed(narrow || self.collapsed_by_hand)
            .header(header)
            .child(SidebarMenu::new().child(SidebarMenuItem::new("Home").icon(IconName::Inbox)))
    }
}
```

## Theming

The sidebar draws with its own theme colours:

```rust
use isonomic_ui::component::ActiveTheme as _;
use isonomic_ui::*;

fn sidebar_colours(cx: &App) -> [Hsla; 7] {
    let theme = cx.theme();
    [
        theme.sidebar,                    // background
        theme.sidebar_foreground,         // text
        theme.sidebar_border,             // edge
        theme.sidebar_accent,             // hovered and active rows
        theme.sidebar_accent_foreground,  // text on those rows
        theme.sidebar_primary,            // primary marks
        theme.sidebar_primary_foreground, // text on primary marks
    ]
}
```

## Examples

### File explorer sidebar

```rust
use isonomic_ui::component::sidebar::{
    Sidebar, SidebarGroup, SidebarHeader, SidebarMenu, SidebarMenuItem,
};
use isonomic_ui::component::{Icon, IconName, h_flex};
use isonomic_ui::*;

fn explorer() -> impl IntoElement {
    Sidebar::new("explorer")
        .header(
            SidebarHeader::new().child(
                h_flex()
                    .gap_2()
                    .child(Icon::new(IconName::FolderOpen))
                    .child("Explorer"),
            ),
        )
        .child(
            SidebarGroup::new("site").child(
                SidebarMenu::new()
                    .child(
                        SidebarMenuItem::new("pages")
                            .icon(IconName::FolderOpen)
                            .default_open(true)
                            .children([
                                SidebarMenuItem::new("index.md").icon(IconName::FileText),
                                SidebarMenuItem::new("about.md")
                                    .icon(IconName::FileText)
                                    .active(true),
                            ]),
                    )
                    .child(SidebarMenuItem::new("assets").icon(IconName::FolderClosed))
                    .child(SidebarMenuItem::new("site.toml").icon(IconName::File)),
            ),
        )
}
```

### Admin dashboard sidebar

```rust
use isonomic_ui::component::badge::Badge;
use isonomic_ui::component::sidebar::{
    Sidebar, SidebarFooter, SidebarGroup, SidebarHeader, SidebarMenu, SidebarMenuItem,
};
use isonomic_ui::component::{ActiveTheme as _, Icon, IconName, h_flex};
use isonomic_ui::*;

fn admin(cx: &App) -> impl IntoElement {
    let mark = div()
        .size_8()
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(cx.theme().primary)
        .text_color(cx.theme().primary_foreground)
        .child(Icon::new(IconName::Cpu));
    Sidebar::new("admin-nav")
        .header(SidebarHeader::new().child(h_flex().gap_2().child(mark).child("Control room")))
        .child(
            SidebarGroup::new("Monitor").child(
                SidebarMenu::new()
                    .child(
                        SidebarMenuItem::new("Status")
                            .icon(IconName::LayoutDashboard)
                            .active(true),
                    )
                    .child(
                        SidebarMenuItem::new("Incidents")
                            .icon(IconName::TriangleAlert)
                            .suffix(|_, _| Badge::new().dot().child(Icon::new(IconName::Bell))),
                    ),
            ),
        )
        .child(
            SidebarGroup::new("People").child(
                SidebarMenu::new()
                    .child(
                        SidebarMenuItem::new("Members")
                            .icon(IconName::CircleUser)
                            .suffix(|_, _| "2,410"),
                    )
                    .child(SidebarMenuItem::new("Roles").icon(IconName::Settings2)),
            ),
        )
        .footer(SidebarFooter::new().child("Operator"))
}
```

### Settings sidebar

```rust
use isonomic_ui::component::sidebar::{
    Sidebar, SidebarGroup, SidebarHeader, SidebarMenu, SidebarMenuItem,
};
use isonomic_ui::component::switch::Switch;
use isonomic_ui::component::{IconName, Sizable as _};
use isonomic_ui::*;

fn settings_nav() -> impl IntoElement {
    Sidebar::new("settings-nav")
        .w(px(300.))
        .header(SidebarHeader::new().child("Preferences"))
        .child(
            SidebarGroup::new("Personal").child(
                SidebarMenu::new()
                    .child(
                        SidebarMenuItem::new("Theme")
                            .icon(IconName::Palette)
                            .active(true),
                    )
                    .child(
                        SidebarMenuItem::new("Sounds")
                            .icon(IconName::Bell)
                            .suffix(|_, _| Switch::new("sounds").checked(true).xsmall()),
                    ),
            ),
        )
        .child(
            SidebarGroup::new("Developer").child(
                SidebarMenu::new().child(
                    SidebarMenuItem::new("Tools")
                        .icon(IconName::SquareTerminal)
                        .children([
                            SidebarMenuItem::new("Verbose logs")
                                .suffix(|_, _| Switch::new("verbose").checked(false).xsmall()),
                            SidebarMenuItem::new("Open console")
                                .on_click(|_, _window, _cx| println!("console")),
                        ]),
                ),
            ),
        )
}
```
