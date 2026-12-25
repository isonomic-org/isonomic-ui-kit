# App rail

The app switcher down the left edge of a desktop window: one tab per app at
the top, and the person's picture or a settings tab at the foot.

## Usage

```rust
use isonomic_ui::component::{
    IconName, Sizable as _,
    app_rail::{AppRail, AppRailTab},
    avatar::Avatar,
};
use isonomic_ui::*;

fn rail(chat_open: bool) -> impl IntoElement {
    AppRail::new("apps")
        .tab(AppRailTab::new("chat", IconName::Inbox, "Chat").selected(chat_open))
        .tab(AppRailTab::new("agent", IconName::Bot, "Agent").count(2))
        .footer(Avatar::new().name("Ada Moreno").small())
}
```

## Looks

- **Labelled** (the default): a 64 px rail. Each tab is 48 by 46 with an
  18 px icon over a 10 px name. The chosen tab sits on a raised card with a
  hairline edge; the others take a wash under the pointer and a deeper one
  while held.
- **Compact** (`.compact()`): a 48 px rail with the sidebar fill. Each tab is
  a 30 px square with a 16 px icon, and the name shows as a tooltip.

## Notes

- Tab reaches every enabled tab; Enter or Space opens it. A disabled tab is
  faded and skipped.
- Screen readers hear the rail as a tab list named "Apps", each tab by its
  name, and which one is chosen.
- `.dot()` and `.count(n)` mark an app that has something new.
- `.header()` puts something above the tabs, such as a search button.
