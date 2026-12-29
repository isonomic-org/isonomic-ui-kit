# Integration picker

A command menu page for connecting other services: a search field over a
list of services split into connected and available, and on the right the
picked service beside your product, with what the connection does and a
switch to turn it on.

## When to use

- A page inside a command palette, or a settings dialog, where services get connected
- Letting people find a service fast and switch it on without leaving the
  task in front of them

## When not to use

- A full catalogue of apps with categories and long detail pages: build a
  page of its own
- Only two or three services: a short list of
  [`SettingToggleRow`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/setting_toggle_row.rs)
  switches does the job

## Usage

The picker is a view. Create it with `cx.new` and your product's name, add
one `Integration` per service, and subscribe to its events: switching a
service on or off, asking to learn more, going back and closing. The
picker flips the switch itself; connecting for real is up to you.

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::*;
use isonomic_ui_extra::integration_picker::{
    Integration, IntegrationPicker, IntegrationPickerEvent,
};

struct ConnectMenu {
    picker: Entity<IntegrationPicker>,
    _events: Subscription,
}

impl ConnectMenu {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let picker = cx.new(|cx| {
            IntegrationPicker::new("Fieldnotes", window, cx)
                .with_back(true)
                .service(
                    Integration::new("calendar", "Daybook", "Calendar")
                        .domain("daybook.example")
                        .icon(IconName::Calendar)
                        .description("Puts site visits on the shared calendar.")
                        .feature("Visits as events")
                        .feature("Reminders the day before")
                        .connected(true),
                )
                .service(
                    Integration::new("storage", "Boxroom", "Files")
                        .domain("boxroom.example")
                        .description("Saves each report's photos to a project folder.")
                        .feature("One folder per project"),
                )
                .picked("storage")
        });
        let events = cx.subscribe(&picker, |_, _, event, _| match event {
            IntegrationPickerEvent::Toggled(id, on) => println!("{id} is now {on}"),
            IntegrationPickerEvent::Explore(id) => println!("open the page about {id}"),
            IntegrationPickerEvent::Back | IntegrationPickerEvent::Close => {
                println!("leave the integrations page")
            }
        });
        Self {
            picker,
            _events: events,
        }
    }
}

impl Render for ConnectMenu {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.picker.clone()
    }
}
```

Call `focus_search` on the picker when the menu page opens, so typing goes
straight to the search field.

## API reference

### IntegrationPicker

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `IntegrationPicker::new` | `(impl Into<SharedString>, &mut Window, &mut Context<Self>)` | none | A picker for your product; its name shows in the title, as "Fieldnotes + Daybook". |
| `service` | `Integration` | none | Adds a service. |
| `picked` | `impl Into<SharedString>` | the first service | The id of the service picked at the start. |
| `with_back` | `bool` | `false` | Shows a back button before the search. |
| `focus_search` | `(&mut Window, &mut Context<Self>)` | none | Puts the keyboard in the search field. |
| `services` | returns `&[Integration]` | none | The services with their current connected state. |
| `IntegrationPickerEvent::Toggled` | `(SharedString, bool)` | none | A service was switched on or off. |
| `IntegrationPickerEvent::Explore` | `SharedString` | none | "Learn more" was pressed for a service. |
| `IntegrationPickerEvent::Back` / `Close` | none | none | Back, or Left in an empty search; Escape in an empty search. |
| `Integration::new` | `(id, name, category)` | not connected | One service in a category. |
| `Integration::domain` / `description` | `impl Into<SharedString>` | none | Where it lives, and what the connection does in a sentence. |
| `Integration::feature` | `impl Into<SharedString>` | none | One thing the connection can do; call once per item. |
| `Integration::icon` / `color` | `IconName` / `impl Into<Hsla>` | first letter, theme hue | The mark and the colour of its tile. |
| `Integration::connected` | `bool` | `false` | Starts it connected. |

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Up` or `Down` | Moves through the list, across both groups |
| `Enter` | Switches the picked service on or off |
| `Escape` | Clears the search, then closes |
| `Left` | Goes back when the search is empty and there is a back button |
| `Ctrl` or `Cmd` with `/` | Jumps into the search from anywhere in the picker |

## Accessibility

- The connection switch is the kit's `Switch`, named "Connect" and the
  service's name
- The back button is named "Back"
- The list of services is a list box; each row is an option read as its
  name, category and whether it is connected, and marked selected when it is
  the one shown. Up and Down move between them, so they are not Tab stops
- The last row lists the keys and says how many services are connected

## Motion

- The highlight and the details change at once as the pick moves; nothing
  slides or fades

## Responsive behavior

- The picker fills its container up to 680 pixels wide and is 440 pixels
  tall, with the list on the left and the details on the right
- Colours come from the active theme, so light and dark follow the app

The source is in
[`integration_picker.rs`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/integration_picker.rs).
