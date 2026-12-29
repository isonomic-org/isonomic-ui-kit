# Integration settings card

The settings of one connected service in a single card: a switch that turns
it on or off, an API key that can be made and copied, a site address checked
as it is typed, a time zone picker, and a bar with Discard and Save that
appears as soon as something has changed.

## When to use

- Configuring one connected service, such as an online shop, an ad account
  or a data source
- Settings that should only take effect once someone confirms them, with an
  obvious way to throw the changes away

## When not to use

- Long settings screens with many groups of options: split them over
  several cards or pages instead

## Usage

The card is a view: create it with `cx.new`, starting from the values you
have stored, and subscribe to its events. The switch counts at once and
emits `Toggled`; the other fields only count once Save is pressed, which
emits `Saved` with every value.

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::*;
use isonomic_ui_extra::integration_settings_card::{
    IntegrationSettingsCard, IntegrationSettingsEvent, IntegrationValues,
};

struct CalendarSync {
    card: Entity<IntegrationSettingsCard>,
    _events: Subscription,
}

impl CalendarSync {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let stored = IntegrationValues {
            enabled: true,
            site: "bookings.northwind.example".into(),
            time_zone: Some("(UTC +02:00) Athens".into()),
            api_key: None,
        };
        let card = cx.new(|cx| {
            IntegrationSettingsCard::new("Calendar sync", stored, window, cx)
                .icon(IconName::Calendar)
                .count(37)
                .meta("Connected by the front desk last spring")
                .site_hint("Where your booking page lives.")
                .time_zones([
                    "(UTC +00:00) Dublin",
                    "(UTC +02:00) Athens",
                    "(UTC +09:00) Seoul",
                ])
        });
        let events = cx.subscribe(&card, |_this, _card, event, _cx| match event {
            IntegrationSettingsEvent::Toggled(on) => println!("sync switched on: {on}"),
            IntegrationSettingsEvent::Saved(values) => println!("store {values:?}"),
            IntegrationSettingsEvent::KeyMade => println!("a new key waits for Save"),
        });
        Self {
            card,
            _events: events,
        }
    }
}

impl Render for CalendarSync {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(440.)).child(self.card.clone())
    }
}
```

Keys are random strings starting with `sk_` unless you supply your own maker:

```rust
use isonomic_ui::*;
use isonomic_ui_extra::integration_settings_card::{IntegrationSettingsCard, IntegrationValues};

fn with_server_keys(window: &mut Window, cx: &mut App) -> Entity<IntegrationSettingsCard> {
    cx.new(|cx| {
        IntegrationSettingsCard::new("Warehouse feed", IntegrationValues::default(), window, cx)
            .key_maker(|| format!("wh_{}", std::process::id()))
    })
}
```

## API reference

### IntegrationSettingsCard

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `IntegrationSettingsCard::new` | `(name, IntegrationValues, &mut Window, &mut Context<Self>)` | none | The card for the service called `name`, starting from the given values. |
| `icon` | `IconName` | `IconName::Globe` | Icon in the tile of the header. |
| `count` | `usize` | none | Small number next to the name, such as how many items sync. |
| `meta` | `impl Into<SharedString>` | none | Line under the name; while switched off, a paused note shows instead. |
| `site_hint` | `impl Into<SharedString>` | none | Help under the address field. |
| `time_zones` | `impl IntoIterator<Item = impl Into<SharedString>>` | none | The choices of the time zone menu. |
| `key_maker` | `Fn() -> String` | random `sk_` key | Makes a new API key. |
| `values` | `-> &IntegrationValues` | none | The values as they stand, saved or not. |

## More props

### IntegrationValues and events

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `IntegrationValues::enabled` | `bool` | `false` | Whether the service is on. |
| `IntegrationValues::site` | `String` | `""` | The site address, without `https://`; a pasted scheme is dropped. |
| `IntegrationValues::time_zone` | `Option<SharedString>` | `None` | The chosen time zone. |
| `IntegrationValues::api_key` | `Option<String>` | `None` | The API key, once one exists. |
| `IntegrationSettingsEvent::Toggled` | `bool` | none | The switch changed; this takes effect without Save. |
| `IntegrationSettingsEvent::Saved` | `IntegrationValues` | none | Save was pressed, with every value. |
| `IntegrationSettingsEvent::KeyMade` | none | none | A new key was made; it is stored with the next Save. |

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves through the switch, the key buttons, the address field, the time zone button and the save bar |
| `Space` | Toggles the focused switch or presses the focused button |
| `Escape` | Closes the time zone menu; in the address field, leaves the field |

## Accessibility

- The on and off control is a switch named after the service
- An address that is not a valid domain gets a message under the field
- The time zone button is named after the zone it currently shows
- A fresh key comes with the reminder to copy it now, because afterwards
  only its last characters are shown

## Motion

- Switching the service off hides the settings and replaces the line under
  the name with a paused note; switching it back on shows them again
- Changes appear instantly, without transitions

## Save bar behavior

- The bar with "Unsaved changes", Discard and Save appears only while the
  address, the time zone or the key differ from the last saved values
- Discard puts the fields back to those values; Save makes them the new
  starting point
- Save does nothing while the address is not a valid domain
- The switch never shows the bar, because it takes effect at once

## Responsive behavior

- The card fills the width you give it; long names and time zones are cut
  short with an ellipsis
- Colours come from the active theme, so light and dark themes both work

## Related

- [`AppDirectory`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/app_directory.rs):
  browse, search and connect services by category
- [`DataTable`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/table/data_table.rs):
  a table for larger sets of records

## Guides

- Keeping people in control of automated work also involves
  [`ApprovalCard`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/approval_card.rs),
  [`PermissionPrompt`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/permission_prompt.rs)
  and
  [`AutonomyLevelControl`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/autonomy_level_control.rs):
  for approvals, permission requests and the level of independence an agent
  is given
