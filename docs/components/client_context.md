# Client context

One client's workspace: its live headline numbers and the shared context
a team keeps for it. The head names the client and says when the numbers
last synced, four figure cards each carry a small trend line, and a tabbed
card below holds the context timeline, the client's reports, the month's
financials and the settings.

## Overview

`ClientContext` is an entity that shows what it is handed and reports
everything a person does through `ClientContextEvent`: switching client,
asking for a sync, adding or removing a note, flipping a setting. The
Context tab has a search, a filter by kind, and a composer for goals,
requests and decisions, where `@[Report name]` marks a mention of a report.

## When to use

- Accounting, agency and account-management apps, where everyone on the
  account needs the same goals, documents and decisions for a client.
- Showing the background an assistant draws on, so every answer it gives
  fits the client in front of it.

## When not to use

- A long activity log with hundreds of events: page it, or show it in a
  virtual list.
- Live co-editing: new notes land only in this view, and sending them to
  other people is up to your application.

## Usage

Build the workspace with `cx.new`, fill it with the builder methods, and
subscribe to its events. Here a switch of client loads that client's
figures and timeline.

```rust
use isonomic_ui::component::ActiveTheme as _;
use isonomic_ui::*;
use isonomic_ui_extra::client_context::{
    ClientContext, ClientContextEvent, ClientFigure, ClientInfo, ClientReport, ClientSetting,
    ContextEntry,
};

struct Accounts {
    workspace: Entity<ClientContext>,
    _events: Subscription,
}

fn roster(cx: &App) -> Vec<ClientInfo> {
    vec![
        ClientInfo::new(
            "orchard",
            "Orchard Dental",
            "Three clinics",
            cx.theme().chart_1,
        ),
        ClientInfo::new(
            "keel",
            "Keel Marine",
            "Boat repair yard",
            cx.theme().chart_5,
        ),
    ]
}

fn figures_for(client: &str) -> Vec<ClientFigure> {
    let base = if client == "keel" { 80. } else { 120. };
    vec![
        ClientFigure::new("sales", "Sales", format!("${base}k"), "$100k")
            .change(4.2)
            .points(&[90., 95., 99., 104.]),
        ClientFigure::new("payroll", "Payroll", "$61k", "$59k")
            .change(3.4)
            .up_is_good(false)
            .points(&[55., 57., 59., 61.]),
    ]
}

fn timeline_for(client: &str) -> Vec<ContextEntry> {
    vec![
        ContextEntry::note(
            "e1",
            "Ravi",
            "Today",
            format!("Quarter close for {client} starts Monday."),
        ),
        ContextEntry::report("e2", "Ravi", "Last week", "Payroll trend"),
        ContextEntry::files("e3", "Ines", "Oct 2", &["Leases.pdf", "Payroll.csv"]),
        ContextEntry::source("e4", "Sep 30", "Bank feed"),
    ]
}

impl Accounts {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let clients = roster(cx);
        let workspace = cx.new(|cx| {
            ClientContext::new(clients[0].clone(), "Ravi", window, cx)
                .clients(clients.clone())
                .synced("Synced 2 min ago")
                .figures(figures_for("orchard"))
                .entries(timeline_for("orchard"))
                .reports(vec![ClientReport::new(
                    "payroll",
                    "Payroll trend",
                    "Made last week",
                    "Payroll grows a little faster than sales.",
                )])
                .source("Bank feed", "Read only")
                .settings(vec![ClientSetting::new(
                    "nightly",
                    "Sync nightly",
                    "Fetch new transactions at night.",
                    true,
                )])
        });
        let _events = cx.subscribe(&workspace, |_, view, event: &ClientContextEvent, cx| {
            if let ClientContextEvent::Switch(id) = event {
                let pick = if id.as_ref() == "keel" { 1 } else { 0 };
                let Some(client) = roster(cx).into_iter().nth(pick) else {
                    return;
                };
                view.update(cx, |workspace, cx| {
                    workspace.set_client(client, figures_for(id), timeline_for(id), cx)
                });
            }
        });
        Self { workspace, _events }
    }
}

impl Render for Accounts {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        self.workspace.clone()
    }
}
```

## API reference

### ClientContext

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `ClientContext::new` | `(ClientInfo, impl Into<SharedString>, &mut Window, &mut Context<Self>)` | none | The workspace for one client; the second argument is who writes new notes. |
| `clients` | `Vec<ClientInfo>` | empty | The clients the switch menu offers. |
| `synced` | `impl Into<SharedString>` | "Synced just now" | When the numbers last synced; pressing it asks for a sync. |
| `figures` | `Vec<ClientFigure>` | empty | The headline figure cards. |
| `entries` | `Vec<ContextEntry>` | empty | The timeline, newest first. |
| `reports` | `Vec<ClientReport>` | empty | The reports tab; each opens in place to its summary. |
| `source` | `(name, hint)` | none | The connected data source shown on the settings tab. |
| `settings` | `Vec<ClientSetting>` | empty | Switches on the settings tab. |
| `tab` / `set_tab` | `ClientTab` | `Context` | The open tab: `Context`, `Reports`, `Financials` or `Settings`. |
| `set_client` | `(ClientInfo, Vec<ClientFigure>, Vec<ContextEntry>, &mut Context<Self>)` | none | Shows another client with its own figures and timeline. |
| `set_synced` | `(impl Into<SharedString>, &mut Context<Self>)` | none | Updates the sync line, for example while a sync runs. |
| `timeline` / `current_tab` / `picked` | getters | none | The timeline as it stands, the open tab and the picked figure. |

### Parts

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `ClientInfo::new` | `(id, name, detail, Hsla)` | none | A client, the line under its name and the colour of its mark. |
| `ClientFigure::new` | `(id, label, value, previous)` | none | A formatted figure and last month's. |
| `ClientFigure::change` | `f32` | `0.0` | The change against last month, in percent. |
| `ClientFigure::up_is_good` | `bool` | `true` | `false` for costs, so a rise is toned as bad news in the financials list under Reports. The header's trend lines are drawn in one colour either way. |
| `ClientFigure::points` | `&[f32]` | empty | Recent values, oldest first, for the trend line. |
| `ContextEntry::note` / `report` / `files` / `source` | constructors | none | A written note, a generated report, added files or a connected source. |
| `ClientReport::new` | `(id, name, meta, summary)` | none | A report row and the summary it opens to. |
| `ClientSetting::new` | `(id, label, hint, bool)` | none | A switch and whether it starts on. |

### Events

| Event | Description |
| --- | --- |
| `ClientContextEvent::Switch(id)` | A client was chosen from the switch menu. |
| `ClientContextEvent::Sync` | The sync line was pressed. |
| `ClientContextEvent::Added(text)` | A note was added to the top of the timeline. |
| `ClientContextEvent::Removed(id)` | An entry was removed. |
| `ClientContextEvent::Setting(id, on)` | A setting was switched. |
| `ClientContextEvent::Disconnect` | The connected source should be disconnected. |

The module also exports `pieces`, which splits note text into plain runs
and report mentions, `signed`, which writes a percentage with a real minus
sign, and `keeps`, the search and kind filter the timeline uses.

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves through the sync line, the switch, the figure strip (one stop), the tabs, search, filter, composer and reports. |
| `Left`, `Right`, `Up`, `Down` | On the sync line or the switch, move to the other; on the figure strip, move to the previous or next figure. |
| `Home` or `End` | Go to the first or last header button, or the first or last figure. |
| `Enter` or `Space` | Presses the focused tab, report or button; on the figure strip, picks the figure. |
| `Escape` | Closes an open menu, lets go of a picked figure, clears the search, then steps out of the header or the figure strip. |

## Accessibility

- The workspace is a group named after the client.
- Figure cards are buttons that announce their value and change, and say
  whether they are selected.
- The timeline is a labelled list; each entry announces who did what and
  when.
- Reports are buttons that announce whether their summary is expanded.
- The search field, the composer and the attach button carry their own
  names, and settings are switches.

## Motion

- Picking a figure dims the other cards instead of drawing a ring around
  the chosen one.
- Menus open from the button that owns them; tabs and reports change in
  place.

## Responsive behavior

- The workspace follows its own width: below 760 px the figure cards sit
  two by two instead of four across.
- Colours come from the active theme, so light and dark modes follow the
  rest of the application.
