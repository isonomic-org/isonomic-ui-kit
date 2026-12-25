# Agent org chart

One chart for a team where humans and AI agents work together. Humans own
agents, a line joins each card to the one it answers to, and when an agent needs a
decision its request climbs the lines to the person who owns it.

## When to use

- To show who owns which agents when people and agents share the work.
- To make escalations easy to spot: which agent is waiting, and for whom.
- As the overview page of an agent workspace, showing span of control,
  sub-agents and what each one is doing now.

## When not to use

- To show how agents call one another during a single run: use the agent
  network graph.
- To list agents with live controls for each one: use the agent fleet.
- To decide on a request: use an approval card. This chart only shows that
  a request is open.

## Usage

The chart is an entity: create it once with its cards and keep it in your
view. A card without a `parent` sits at the top; every other card names
whom it reports to.

```rust
use isonomic_ui::assets::IconName as AssetIcon;
use isonomic_ui::*;
use isonomic_ui_extra::agent_org_chart::{AgentOrgChart, OrgNode, OrgStatus};

struct Studio {
    chart: Entity<AgentOrgChart>,
}

impl Studio {
    fn new(cx: &mut Context<Self>) -> Self {
        let cards = vec![
            OrgNode::person("ines", "Ines Moreau").role("Studio director"),
            OrgNode::agent("drafts", "Draft writer")
                .parent("ines")
                .model("Long-form model")
                .tool("Documents", AssetIcon::Document)
                .status(OrgStatus::Working)
                .task("Outlining the spring catalogue"),
            OrgNode::agent("proof", "Proofreader")
                .parent("ines")
                .model("Fast model")
                .status(OrgStatus::Idle),
        ];
        let chart = cx.new(|cx| AgentOrgChart::new(cards, cx).title("Studio"));
        Self { chart }
    }
}

impl Render for Studio {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.chart.clone()
    }
}
```

## Examples

### An escalation

An `OrgEscalation` names the agent that asks and what it asks about. It goes
to the nearest person above the agent: their line turns amber, the agent
shows as waiting, and the request appears in the person's card. Listen for
`OrgEvent::Approve` and `OrgEvent::Reply`, then drop the escalation once it
is settled.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::agent_org_chart::{AgentOrgChart, OrgEscalation, OrgEvent, OrgNode};

struct Escalations {
    chart: Entity<AgentOrgChart>,
    _events: Subscription,
}

impl Escalations {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let cards = vec![
            OrgNode::person("tom", "Tomasz Nowak").role("Finance lead"),
            OrgNode::agent("invoices", "Invoice clerk").parent("tom"),
        ];
        let open = vec![OrgEscalation::new(
            "inv-77",
            "invoices",
            "Pay a supplier invoice that has no purchase order?",
        )];
        let chart = cx.new(|cx| AgentOrgChart::new(cards, cx).escalations(open));
        let events = cx.subscribe_in(&chart, window, |this: &mut Self, chart, event, _, cx| {
            if let OrgEvent::Approve(id) | OrgEvent::Reply(id) = event {
                let settled = id.clone();
                chart.update(cx, |chart, cx| {
                    let rest = Vec::new();
                    chart.set_escalations(rest, cx);
                });
                println!("settled {settled}");
            }
            cx.notify();
        });
        Self {
            chart,
            _events: events,
        }
    }
}

impl Render for Escalations {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.chart.clone()
    }
}
```

### Sub-agents, and escalating past a lead

An agent can report to another agent: give the sub-agent the parent agent's
id. With `to`, an escalation skips the nearest person and goes to someone
further up.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::agent_org_chart::{AgentOrgChart, OrgEscalation, OrgNode};

fn deep_team(cx: &mut App) -> Entity<AgentOrgChart> {
    let cards = vec![
        OrgNode::person("ada", "Ada Mensah").role("Chief of staff"),
        OrgNode::person("li", "Li Wei").parent("ada").role("Platform lead"),
        OrgNode::agent("deploy", "Deployer").parent("li"),
        OrgNode::agent("canary", "Canary watcher").parent("deploy"),
    ];
    let over_the_lead = OrgEscalation::new(
        "rollback-3",
        "canary",
        "Roll back the release in every region?",
    )
    .to("ada");
    cx.new(|cx| AgentOrgChart::new(cards, cx).escalations(vec![over_the_lead]))
}
```

### As an indented list

`list(true)` lays out the same cards as an indented list, which fits a
narrow side panel.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::agent_org_chart::{AgentOrgChart, OrgNode};

fn narrow_chart(cx: &mut App) -> Entity<AgentOrgChart> {
    let cards = vec![
        OrgNode::person("eva", "Eva Lind").role("Help desk lead"),
        OrgNode::agent("faq", "Answers bot").parent("eva"),
        OrgNode::agent("tags", "Ticket tagger").parent("eva"),
    ];
    cx.new(|cx| AgentOrgChart::new(cards, cx).list(true))
}
```

## API reference

### AgentOrgChart

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `AgentOrgChart::new` | `(Vec<OrgNode>, &mut Context<AgentOrgChart>)` | none | Creates the chart with its cards. Build it inside `cx.new`. |
| `title` | `impl Into<SharedString>` | `"Org chart"` | The name in the chart's bar. |
| `list` | `bool` | `false` | Lays the cards out as an indented list instead of a tree. |
| `escalations` | `Vec<OrgEscalation>` | empty | The requests open when the chart is created. |
| `set_escalations` | `(Vec<OrgEscalation>, &mut Context<AgentOrgChart>)` | none | Replaces the open requests; a new one travels up the lines. |
| `set_nodes` | `(Vec<OrgNode>, &mut Context<AgentOrgChart>)` | none | Replaces the cards. |
| `opened` / `cursor` | `Option<&SharedString>` | `None` | The card whose details are open, and the card the keyboard is on. |
| `OrgNode::person` / `agent` | `(id, name)` | none | A card for a person or for an agent. |
| `OrgNode::parent` | `impl Into<SharedString>` | top of the chart | The card it answers to: a manager, the agent's owner, or the agent it runs beneath. |
| `OrgNode::role` | `impl Into<SharedString>` | none | A person's role. |
| `OrgNode::model` | `impl Into<SharedString>` | none | The model an agent runs on. |
| `OrgNode::tool` | `(name, IconName)` | none | A tool the agent uses. The first three show as tiles, then a count. |
| `OrgNode::status` | `OrgStatus` | `Idle` | `Working`, `Waiting` or `Idle`. An open escalation shows the agent as waiting. |
| `OrgNode::task` | `impl Into<SharedString>` | none | What the agent is doing. |
| `OrgNode::color` | `Hsla` | theme colour | The agent's colour, for its tile and mark. |
| `OrgEscalation::new` | `(id, from, label)` | none | A request from an agent to the nearest person above it. |
| `OrgEscalation::to` | `impl Into<SharedString>` | nearest person | Sends the request to someone further up instead. |

The chart emits `OrgEvent`: `Open(Option<SharedString>)` when a card's
details open or close, and `Approve(id)` or `Reply(id)` when a button in a
request is pressed. The module also exports layout helpers such as
`layout`, `chain` and `escalation_target`.

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves focus to the chart, which is a single stop. |
| `Up` or `Down` | Tree: up to the card's parent, or down to its first child. List: the previous or next card. |
| `Left` or `Right` | Tree: the neighbouring card on that level. List: up to the parent, or down to the first child. |
| `Home` or `End` | Moves straight to the top card, or to the bottom one. |
| `Enter` or `Space` | Shows or hides the details of the focused card. |
| `Tab` | Inside the details: moves between Reply and Approve. |
| `Escape` | Closes the details. |

## Accessibility

- The chart is a tree, and every card is a tree item that reports whether
  its details are open.
- Each card reads out its name, its role or model, its status or the agents
  a person owns, its tools and any request waiting on it.
- The details are a labelled dialog, and the buttons in them are labelled.
- A status line announces the counts in the bar, such as how many agents
  are working.
- Hovering or focusing a card brings the chain above it forward and fades
  the rest.

## Motion

- Lines draw in from each card down to the ones under it.
- An escalation travels up its line in amber from the agent to its person,
  and the request then appears in the person's card.
- Hovering a card brings its chain to the top forward while the rest fades.
- Opening details fades and slides them into place.
- With reduced motion turned on in the system, nothing travels or fades:
  the amber line and the request simply appear.

## Responsive behavior

- The tree lays out from the top down; for narrow places, `list(true)`
  indents the cards under one another, keeping their lines.
- Cards keep one size in every state, and long names end with an ellipsis.
- Colours come from the active theme, so light and dark modes follow the
  rest of the app.

## Implementation notes

A short list of what matters when wiring the chart up.

- Keep card ids stable: lines and escalations follow them.
- An escalation travels only when its id is new, so give each new request
  a new id.
- Update the chart through `set_nodes` and `set_escalations` rather than
  building a new entity.
- People show the initials of their name; agents show their colour.

## Related

- [Agent network graph](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_network_graph.rs):
  who talks to whom during a run.
- [Agent fleet](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_fleet.rs):
  several agents side by side with their live state.
- [Approval card](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/approval_card.rs):
  decide on what an agent asks for.
- [Agent hierarchy cards](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_hierarchy_cards.rs):
  an orchestrator and its sub-agents as cards.
- [Source of the chart](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_org_chart.rs).
