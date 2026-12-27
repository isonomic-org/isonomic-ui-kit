# App directory

A full page for finding the apps a workspace can link up: pick a category,
search or filter the list, and connect or disconnect each app from its card.

## When to use

- The integrations or marketplace page of a product
- A settings screen where people link and unlink outside tools

## When not to use

- Only a handful of integrations: a short list on the settings page will do
- Choosing one service in the middle of a flow: use the
  [`IntegrationPicker`] instead
- Catalogs with hundreds of entries: search and page them on the server
  and feed the directory one page at a time

[`IntegrationPicker`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/integration_picker.rs

## Usage

`AppDirectory` is a view with its own search field, so it is built inside
`cx.new`. Give it categories and apps, then listen for its events: a
`Connect` request leaves the app showing "Connecting" until you call
`set_state` with the outcome.

```rust
use isonomic_ui::assets::IconName;
use isonomic_ui::component::avatar::MakerMark;
use isonomic_ui::*;
use isonomic_ui_extra::app_directory::{
    AppCategory, AppDirectory, AppDirectoryEvent, ConnectState, DirectoryApp,
};

struct Integrations {
    directory: Entity<AppDirectory>,
    _events: Subscription,
}

impl Integrations {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let directory = cx.new(|cx| {
            AppDirectory::new("workspace-apps", window, cx)
                .title("Connected tools")
                .subtitle("Bring the services you already use into one place.")
                .categories(vec![
                    AppCategory::new("notes", "Notes", IconName::Document),
                    AppCategory::new("money", "Payments", IconName::Money),
                ])
                .apps(vec![
                    DirectoryApp::new(
                        "jotter",
                        "Jotter",
                        "Jotter Inc",
                        "Share meeting notes with the people who were there.",
                        "notes",
                    )
                    .essential(true)
                    .verified(true)
                    .mark(MakerMark::new("jotter").name("Jotter").logo("logos/jotter.svg")),
                    DirectoryApp::new(
                        "paydesk",
                        "Paydesk",
                        "Paydesk",
                        "Take card payments and match them to invoices.",
                        "money",
                    )
                    .essential(true)
                    .state(ConnectState::On),
                ])
        });
        let events = cx.subscribe(&directory, |_, directory, event: &AppDirectoryEvent, cx| {
            if let AppDirectoryEvent::Connect(id) = event {
                // Run your sign-in here, then report the result.
                directory.update(cx, |d, cx| d.set_state(id, ConnectState::On, cx));
            }
        });
        Self {
            directory,
            _events: events,
        }
    }
}

impl Render for Integrations {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.directory.clone())
    }
}
```

## API reference

### AppDirectory

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `AppDirectory::new` | `(id, &mut Window, &mut Context<Self>)` | none | An empty directory; the id keeps its parts apart from another directory's. |
| `title` | `impl Into<SharedString>` | `"Integrations"` | The page heading. |
| `subtitle` | `impl Into<SharedString>` | none | The line under the heading. |
| `learn_more` | `impl Into<SharedString>` | none | A link after the subtitle; pressing it emits `LearnMore`. |
| `categories` | `Vec<AppCategory>` | empty | The category list, in order. "Essentials" and "All apps" are always added in front. |
| `apps` | `Vec<DirectoryApp>` | empty | Every app the directory knows. |
| `view` | `impl Into<SharedString>` | `ESSENTIALS` | The view it opens on: a category id, `ESSENTIALS` or `ALL`. |
| `set_state` | `(&str, ConnectState, &mut Context<Self>)` | none | Sets where one app's connection stands. |
| `set_view` / `current_view` | view id | none | Opens a view, or reads which one is open. |
| `all_apps` | `&[DirectoryApp]` | none | The apps with their current connection state. |
| event `Connect` | `AppDirectoryEvent::Connect(id)` | none | Connect was pressed; the app shows as connecting until you set its state. |
| event `Disconnect` | `AppDirectoryEvent::Disconnect(id)` | none | Disconnect was pressed; the app shows as not connected straight away. |

### DirectoryApp and AppCategory

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `DirectoryApp::new` | `(id, name, vendor, description, category id)` | none | An app, its maker, a sentence on what it does and where it belongs. |
| `essential` | `bool` | `false` | Puts the app on the short "Essentials" list. |
| `verified` | `bool` | `false` | Shows a check beside the name for a verified maker. |
| `mark` | `MakerMark` | monogram of the name | The maker's mark: its logo, or a monogram on a tint from the app id. The same mark the catalog card uses. |
| `state` | `ConnectState` | `Off` | `Off`, `Busy` (connecting) or `On`. |
| `AppCategory::new` | `(id, name, IconName)` | none | A sidebar entry with its icon. |

The free functions `matches`, `in_view` and `connected_line` expose the
search, the view filter and the header count, so you can reuse them or test
against them.

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves through the search field, the filter, the categories and each connect button |
| `Enter` or `Space` | Presses the focused category or button |
| `Escape` | Closes the filter menu |

## Accessibility

- The search field has a placeholder that names it, the filter is a menu of
  checked items, each with its own icon, and the open category is marked
- Each category entry reads its name and how many apps it holds
- Connect buttons name their app: "Connect Jotter", "Connecting Jotter",
  or "Jotter connected, disconnect"

## Motion

- While an app connects its button shows a spinner and the label
  "Connecting"; pointing at or focusing a connected button turns it into
  Disconnect

## Responsive behavior

- A plain header with the connected count, then the search field and the
  filter above the cards
- From 880 px wide the categories sit in a side list with counts; narrower,
  they become a row of chips
- Cards run in two columns, and in one column below 520 px
- The essentials view ends with a card that leads to every app
- Light and dark follow the active theme
