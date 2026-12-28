# Agent network graph

A live map of a multi-agent system. Assistants, people and tools are the
nodes around the first one, the hub, which is drawn larger; each line
between them grows thicker with the number of messages that passed along
it. Lines carrying traffic right now are drawn in the accent
colour, and nodes in trouble or waiting on someone take a warning or danger
tone.

## When to use

- To watch a group of assistants at work: which ones are running, which
  tools and people they reach, and which links carry the most messages.
- To see in one look who is blocked, which node failed and where most of
  the traffic flows.
- As a status panel beside a log or a conversation, where picking a node
  tells you who it talks to.

## When not to use

- To show who started whom, with a status per sub-agent: use the agent org
  chart.
- To show when things happened, in time order: use a timeline of lanes.
- To show the arguments and result of one tool call: use the tool call
  card.
- For dozens of agents: the ring layout works best with a few agents and
  no more than twelve or so tools around them.

## Usage

Build the nodes and links, then hand them to the graph. The graph does not
keep the selection itself: store it in your view and pass it back with
`selected`, updating it from `on_select`.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::agent_network_graph::{
    AgentNetworkGraph, NetworkLink, NetworkNode, NetworkNodeKind,
};

struct SupportDesk {
    picked: Option<SharedString>,
}

impl Render for SupportDesk {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let nodes = vec![
            NetworkNode::new("triage", "Triage", NetworkNodeKind::Agent),
            NetworkNode::new("kb", "Help centre", NetworkNodeKind::Tool),
            NetworkNode::new("crm", "Customer records", NetworkNodeKind::Tool),
            NetworkNode::new("sam", "Sam (on call)", NetworkNodeKind::Person),
        ];
        let links = vec![
            NetworkLink::new("triage", "kb", 27).live(),
            NetworkLink::new("triage", "crm", 11),
            NetworkLink::new("triage", "sam", 2),
        ];
        let view = cx.entity();
        AgentNetworkGraph::new("support-graph", nodes, links)
            .selected(self.picked.clone())
            .on_select(move |id, _, cx| {
                view.update(cx, |desk, cx| {
                    desk.picked = id.cloned();
                    cx.notify();
                })
            })
    }
}
```

## Examples

### Feeding traffic from your runtime

Keep a running count per pair of nodes in your own state and rebuild the
links on each render. Mark a link `live` while a call along it is still
open, so it lights up in the accent colour.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::agent_network_graph::{
    AgentNetworkGraph, NetworkLink, NetworkNode, NetworkNodeKind,
};

struct Traffic {
    from: SharedString,
    to: SharedString,
    sent: u32,
    open_calls: u32,
}

struct LiveGraph {
    traffic: Vec<Traffic>,
}

impl LiveGraph {
    fn record(&mut self, from: &str, to: &str, cx: &mut Context<Self>) {
        match self.traffic.iter_mut().find(|t| t.from == from && t.to == to) {
            Some(entry) => {
                entry.sent += 1;
                entry.open_calls += 1;
            }
            None => self.traffic.push(Traffic {
                from: SharedString::from(from.to_owned()),
                to: SharedString::from(to.to_owned()),
                sent: 1,
                open_calls: 1,
            }),
        }
        cx.notify();
    }
}

impl Render for LiveGraph {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let nodes = vec![
            NetworkNode::new("planner", "Planner", NetworkNodeKind::Agent),
            NetworkNode::new("coder", "Coder", NetworkNodeKind::Agent),
            NetworkNode::new("shell", "Shell", NetworkNodeKind::Tool),
        ];
        let links = self
            .traffic
            .iter()
            .map(|t| {
                let link = NetworkLink::new(t.from.clone(), t.to.clone(), t.sent);
                if t.open_calls > 0 { link.live() } else { link }
            })
            .collect();
        AgentNetworkGraph::new("live-graph", nodes, links)
    }
}
```

### An agent that is waiting on you

A node's tone tells its state. `Tone::Warning` marks an agent that needs a
person, `Tone::Danger` one that failed, and `Tone::Info` one that is busy.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::agent_network_graph::{
    AgentNetworkGraph, NetworkLink, NetworkNode, NetworkNodeKind,
};
use isonomic_ui_extra::common::Tone;

fn waiting_on_review() -> impl IntoElement {
    let nodes = vec![
        NetworkNode::new("writer", "Release notes", NetworkNodeKind::Agent).tone(Tone::Info),
        NetworkNode::new("checker", "Link checker", NetworkNodeKind::Agent).tone(Tone::Danger),
        NetworkNode::new("editor", "Editor", NetworkNodeKind::Agent).tone(Tone::Warning),
        NetworkNode::new("priya", "Priya", NetworkNodeKind::Person),
    ];
    let links = vec![
        NetworkLink::new("writer", "checker", 7),
        NetworkLink::new("writer", "editor", 4),
        NetworkLink::new("editor", "priya", 1).live(),
    ];
    AgentNetworkGraph::new("review-graph", nodes, links)
}
```

### Showing your own panel for the picked node

`on_select` hands you the id of the node that was picked, or `None` when
the selection is cleared. Use it to render a panel of your own next to the
graph.

```rust
use isonomic_ui::component::{h_flex, v_flex};
use isonomic_ui::*;
use isonomic_ui_extra::agent_network_graph::{
    AgentNetworkGraph, NetworkLink, NetworkNode, NetworkNodeKind,
};

struct WithInspector {
    picked: Option<SharedString>,
}

impl Render for WithInspector {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let nodes = vec![
            NetworkNode::new("router", "Router", NetworkNodeKind::Agent),
            NetworkNode::new("search", "Web search", NetworkNodeKind::Tool),
        ];
        let links = vec![NetworkLink::new("router", "search", 5)];
        let view = cx.entity();
        let inspector = match &self.picked {
            Some(id) => format!("Inspecting {id}"),
            None => "Pick a node".to_owned(),
        };
        h_flex()
            .gap_4()
            .child(
                AgentNetworkGraph::new("inspected-graph", nodes, links)
                    .selected(self.picked.clone())
                    .on_select(move |id, _, cx| {
                        view.update(cx, |this, cx| {
                            this.picked = id.cloned();
                            cx.notify();
                        })
                    }),
            )
            .child(v_flex().w(px(220.)).child(inspector))
    }
}
```

### Placing nodes yourself

Nodes without a place sit in a ring around the first node. Give a node `at`
with a position from 0 to 1 across and down to pin it, and `height` to set
the drawing's height in pixels.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::agent_network_graph::{
    AgentNetworkGraph, NetworkLink, NetworkNode, NetworkNodeKind,
};

fn pinned_layout() -> impl IntoElement {
    let nodes = vec![
        NetworkNode::new("intake", "Intake", NetworkNodeKind::Agent).at(0.15, 0.5),
        NetworkNode::new("scorer", "Scorer", NetworkNodeKind::Agent).at(0.5, 0.5),
        NetworkNode::new("store", "Warehouse", NetworkNodeKind::Tool).at(0.85, 0.5),
    ];
    let links = vec![
        NetworkLink::new("intake", "scorer", 30),
        NetworkLink::new("scorer", "store", 12),
    ];
    AgentNetworkGraph::new("pinned-graph", nodes, links).height(220.)
}
```

## API reference

### AgentNetworkGraph

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `AgentNetworkGraph::new` | `(impl Into<ElementId>, Vec<NetworkNode>, Vec<NetworkLink>)` | none | Creates the graph from its id, its nodes and its links. Pass the full lists on every render. |
| `selected` | `Option<SharedString>` | `None` | The id of the picked node. Its lines come forward, the rest fade, and the drawing's description lists who it talks to. |
| `title` | `impl Into<SharedString>` | `"Agent graph"` | The name in the header, beside the counts of agents and tools. |
| `height` | `f32` | `340.` | Height of the drawing in pixels, never less than 160. |
| `on_select` | `Fn(Option<&SharedString>, &mut Window, &mut App)` | none | Runs with the node that was clicked or stepped to, or `None` when the selection is cleared. |
| `NetworkNode::new` | `(id, label, NetworkNodeKind)` | none | One node: `Agent`, `Person` or `Tool`. Each kind has its own icon, and tools get square corners. |
| `NetworkNode::tone` | `Tone` | `Tone::Neutral` | The node's state. Waiting and failed nodes get a dot at the corner; working shows in the lit lines. |
| `NetworkNode::detail` | `impl Into<SharedString>` | none | A quiet line under the name, such as the model the node runs on. |
| `NetworkNode::at` | `(f32, f32)` | ring layout | Pins the node at a spot from 0 to 1 across and down. |
| `NetworkLink::new` | `(from, to, u32)` | none | A line between two node ids with its message count, which sets the line's width. |
| `NetworkLink::live` | none | not live | Marks the line as in use now, drawn in the accent colour. |

The graph implements `Styled`, so width, margins and other layout styles
apply to its outer frame. The module also exports `place_nodes`,
`neighbours` and `link_words`, the helpers the graph uses to lay out nodes
and describe their links.

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves focus to the graph. |
| `Right` or `Down` | Selects the next node, starting from the first. |
| `Left` or `Up` | Selects the previous node, starting from the last. |
| `Escape` | Clears the selection. |

## Accessibility

- Every node is a button whose label gives its name and how many links it
  has, and whose description lists each neighbour with its message count
  and whether the line is in use now.
- The picked node is announced as selected.
- The drawing is a labelled group, and clicking empty space clears the
  selection without being announced as a control.
- State is not colour alone: the header is a status that counts nodes,
  links and messages and says how many lines are in use; the drawing's
  description spells out the picked node's neighbours.

## Motion

- Picking a node fades the unrelated nodes and lines so
  its neighbourhood stands out.
- Nodes darken briefly while pressed.
- A light moves along the lines in use, in the direction of the messages.
  With reduced motion on it stays still.

## Responsive behavior

- Node positions are fractions of the drawing, so the layout scales with
  the graph's width and the `height` you set.
- The graph fills its container's width up to 760 pixels.
- Node labels truncate rather than wrap, so long names never push the
  layout apart.
- Colours come from the active theme, so light and dark modes follow the
  rest of the app.

## Performance

- Lines are painted on a single canvas in one pass, and nodes are plain
  elements placed on top of it.
- The graph keeps no copy of your data: it renders what you pass, so
  rebuild the lists only when your data changes.
- Keep message counts to a recent window if you want the line widths to
  reflect current traffic rather than all-time totals.

## Implementation notes

A short list of what matters when wiring the graph up.

- Pass every node and link on each render; ids tie links to nodes, and a
  link whose ends are not both in the node list is skipped.
- The first node is the hub: unplaced nodes ring around it.
- Selection is yours to keep: store it, pass it to `selected`, update it in
  `on_select`.
- Use `Tone` from `isonomic_ui_extra::common` for node states.
- Keep the graph small, a few agents and up to twelve or so tools, or the
  ring gets crowded.

## Related

- [Agent org chart](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_org_chart.rs):
  the chain of command, with who escalates to whom.
- [Agent timeline lanes](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_timeline_lanes.rs):
  one lane per agent, showing when each piece of work ran.
- [Tool call card](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/tool_call_card.rs):
  one call's arguments, status and result.
- [Integration picker](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/integration_picker.rs):
  search and connect outside services.
- [Source of the graph](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_network_graph.rs).

## Guides

- Building an agent dashboard: pair this graph with a run list and a cost
  view, so people see what runs, what waits and what it costs.
- Showing tool calls: start from a card per call, and reach for the graph
  when the question becomes which tools get called the most.
- Making assistant activity visible: the step under way, the plan, the
  calls made and a map like this one each answer a different question.
- Several agents together: use the graph for who talks to whom, and the org
  chart for who reports to whom.
