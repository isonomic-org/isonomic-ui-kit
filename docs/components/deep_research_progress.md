# Deep research progress

Follows an agent while it researches a question. The sources it turns up
fill a list on one side, the report grows section by section on the other,
and a line joins the source being read to the section it is feeding.

## When to use

- A research or analysis agent is working through a long task, and people
  want to see what it has read, what it is drafting and how far it has got
- A run takes minutes, and showing each source and citation as it lands
  makes the wait easier, with a way to send the agent back into one section
- Products that gather material from many places and write it up, such as
  due diligence, market studies or account briefings

## When not to use

- The answer is finished and only needs its sources beside it: use the
  sourced answer
- You want one agent's steps and tool calls in general: use the run monitor
  card or the agent workbench
- The agent proposes steps for someone to approve first: use the plan editor

## Usage

The view is an entity. Create it with the question, the agent's id and
name, then give it the sources and sections found so far. Subscribe to
`ResearchEvent` to hear about Stop, Dig deeper and Open report.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::deep_research_progress::{
    DeepResearchProgress, ResearchEvent, ResearchSection, ResearchSource, SectionStatus,
    SourceStatus,
};

struct SupplierBrief {
    research: Entity<DeepResearchProgress>,
    _events: Subscription,
}

impl SupplierBrief {
    fn new(cx: &mut Context<Self>) -> Self {
        let research = cx.new(|cx| {
            DeepResearchProgress::new(
                "Which ceramic suppliers can ship to Lisbon within a week?",
                "atlas-2",
                "Sourcing agent",
                cx,
            )
            .model("Thorough")
            .sources(vec![
                ResearchSource::new("directory", "Regional trade directory", "trade.test")
                    .status(SourceStatus::Read)
                    .feeds(&["shortlist"]),
                ResearchSource::new("freight", "Freight times by route", "freight.test")
                    .status(SourceStatus::Queued)
                    .feeds(&["shipping"]),
            ])
            .sections(vec![
                ResearchSection::new("shortlist", "Suppliers worth a call")
                    .status(SectionStatus::Writing)
                    .words(140)
                    .cites(&["directory"]),
                ResearchSection::new("shipping", "How long delivery takes"),
            ])
            .elapsed(42)
            .stoppable(true)
            .digging(true)
        });
        let events = cx.subscribe(&research, |_, _, event: &ResearchEvent, _| match event {
            ResearchEvent::Stop => println!("stop the run"),
            ResearchEvent::Deeper(section) => println!("look further into {section}"),
            ResearchEvent::Open => println!("open the report"),
        });
        Self {
            research,
            _events: events,
        }
    }
}

impl Render for SupplierBrief {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().max_w(px(760.)).child(self.research.clone())
    }
}
```

## Examples

### Reading a source

Mark one source `Reading` and point it at the sections it feeds: its title
shimmers, and the line runs from it to the first of those sections that is
not written yet. A source can carry a tile icon, a colour and a quoted
passage with the key words marked; its card shows them.

```rust
use isonomic_ui::assets::IconName;
use isonomic_ui::component::ActiveTheme as _;
use isonomic_ui::*;
use isonomic_ui_extra::deep_research_progress::{
    DeepResearchProgress, ResearchSection, ResearchSource, SectionStatus, SourceStatus,
};

fn advance(research: &Entity<DeepResearchProgress>, cx: &mut App) {
    let tint = cx.theme().info;
    research.update(cx, |research, cx| {
        research.set_sources(
            vec![
                ResearchSource::new("census", "Household survey tables", "stats.test")
                    .icon(IconName::Analytics)
                    .color(tint)
                    .quote(
                        "Two in five homes in the district now rent rather than own.",
                        Some("Two in five homes"),
                    )
                    .status(SourceStatus::Reading)
                    .feeds(&["tenure"]),
            ],
            cx,
        );
        research.set_sections(
            vec![
                ResearchSection::new("tenure", "Who rents and who owns")
                    .status(SectionStatus::Writing),
            ],
            cx,
        );
        research.set_elapsed(75, cx);
    });
}
```

### Finished

Once the run is done, set `ResearchStatus::Done`: the clock gives way to
Ready and, with `openable(true)`, an Open report button takes the place of
the footer's ring. `ResearchStatus::Stopped` shows Stopped instead.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::deep_research_progress::{
    DeepResearchProgress, ResearchSection, ResearchStatus, SectionStatus,
};

fn finished(cx: &mut Context<DeepResearchProgress>) -> DeepResearchProgress {
    DeepResearchProgress::new(
        "Is the river safe to swim in?",
        "delta-1",
        "Field notes",
        cx,
    )
    .sections(vec![
        ResearchSection::new("tests", "Recent water tests")
            .status(SectionStatus::Done)
            .summary("Clean on four of five sampling days")
            .words(520),
    ])
    .status(ResearchStatus::Done)
    .openable(true)
}
```

## API reference

### DeepResearchProgress

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(question, agent_id, agent_name, &mut Context<Self>)` | required | The question is not drawn; it names the region for screen readers. `agent_id` picks the agent's pixel mark. |
| `model` | `impl Into<SharedString>` | none | The model the agent runs on, shown as a tag. |
| `sources` / `set_sources` | `Vec<ResearchSource>` | empty | What it found, in order; the one being read scrolls into view. |
| `sections` / `set_sections` | `Vec<ResearchSection>` | empty | The report, in order. |
| `elapsed` / `set_elapsed` | `u64` | `0` | Seconds since the start; a running clock shows them. |
| `status` / `set_status` | `ResearchStatus` | `Running` | `Done` shows Ready; `Stopped` shows Stopped and stills the line. |
| `stoppable` | `bool` | `false` | Shows Stop while it runs; pressing it emits `ResearchEvent::Stop`. |
| `digging` | `bool` | `false` | Shows Dig deeper on every section not yet written; emits `ResearchEvent::Deeper(id)`. |
| `openable` | `bool` | `false` | Shows Open report once it is done; emits `ResearchEvent::Open`. |
| `rows` | `usize` | `4` | The fewest source rows the list shows; past that it matches the report's height and scrolls. |
| `cursor` / `card` | `Option<&SharedString>` | none | The source the keyboard is on, and the source whose card shows. |

### ResearchSource

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(id, title, domain)` | required | A source with its id, title and site. |
| `icon` | `IconName` | the site's first letter | The tile's icon. |
| `color` | `Hsla` | none | The icon's colour, or the colour behind the letter. |
| `status` | `SourceStatus` | `Queued` | `Queued`, `Reading`, `Read` or `Skipped`. |
| `quote` | `(impl Into<SharedString>, Option<&str>)` | none | A passage for the source's card, with the words to mark. |
| `feeds` | `&[&str]` | none | The ids of the sections it feeds. |

### ResearchSection

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(id, title)` | required | A section with its id and title. |
| `status` | `SectionStatus` | `Queued` | `Queued`, `Writing` or `Done`. |
| `summary` | `impl Into<SharedString>` | none | The section's gist so far. |
| `words` | `u64` | `0` | Words written, added up in the footer. |
| `cites` | `&[&str]` | none | The ids of the sources it cites; their marks stack beside the summary. |
| `deeper` | `bool` | `false` | Tags the section as one to look into further. |

The source is in [`deep_research_progress.rs`].

[`deep_research_progress.rs`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/deep_research_progress.rs

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves to Stop, then to the source list as one stop, then to each section and its Dig deeper |
| `Up` / `Down` | Moves to the source before or after and shows its card |
| `Home` / `End` | Goes to the first source, or to the last |
| `Enter` / `Space` | Pins the current source's card open |
| `Escape` | Closes the card; on a section, lets go of the sources it lit |
| `Enter` / `Space` on a section | Lights the sources that section draws on, or lets them go |

## Accessibility

- The source list is a list box, and each option reads its title, its site
  and how far it has got
- The view reports what the agent is reading or writing now, and says when
  the report is ready or the run was stopped
- The footer ring reads how many sections are written out of the total, and
  citations read as a count
- The keyboard's place in the list is marked on its row, and each Dig
  deeper button shows a focus ring while it holds focus
- Each section is a toggle button read with its number, title and summary;
  pressed, it lights the sources it draws on and fades the rest
- Each cited source's tile is a link named "Show" and the source's title,
  that opens the source's card in the list
- Source rows, sections, cited tiles and Dig deeper take a tint under the
  pointer and a firmer one while pressed

## Motion

- The source being read shimmers and stays scrolled into view; a line with
  rounded corners runs across to the section it feeds, with a light moving
  along it
- Counts of sources, citations and words roll to their new values
- The section being written shimmers beside a spinner, and gets a check once
  written
- With reduced motion turned on in the system, everything holds still: the
  numbers and states change in place

## Responsive behavior

- The report column is a little wider than the source list, and long titles
  end in an ellipsis
- The source list stops where the report stops and scrolls inside, fading
  at the foot while more is below
- The footer keeps sources, citations and words on one row, each with an
  icon
- Under 560 px wide the report moves below the sources, the list sets its
  own height, the line is hidden and Dig deeper stays in reach
- Colours come from the active theme, so light and dark themes both work

## Notes

- Keep ids stable from one update to the next: the line and the citations
  find their source and section by id
- Mark a single source `Reading` at once; the line then ends at the first
  section it feeds that is not `Done`
- Give a source an icon and a colour where it helps recognition; otherwise
  its tile shows the site's first letter

## Related

- [`sourced_answer.rs`]: a finished answer wired to the sources behind it
- [`run_monitor_card.rs`]: one run's current step, time, spend and finished
  steps, foldable to a bar
- [`agent_workbench.rs`]: one agent at work on one request
- [`plan_editor.rs`]: the steps an agent means to take, reviewed before it
  runs

[`sourced_answer.rs`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/sourced_answer.rs
[`run_monitor_card.rs`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/run_monitor_card.rs
[`agent_workbench.rs`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_workbench.rs
[`plan_editor.rs`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/plan_editor.rs
