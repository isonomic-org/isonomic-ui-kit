# Decision table

An assistant that decides by a table of rules. The request sits on top and
the rules below it are checked one row at a time until a rule matches,
which then lights up together with the outputs it gives.

## When to use

- An assistant that applies business rules, such as refunds, approvals,
  routing or pricing, and has to show exactly why it decided as it did.
- Making a policy easy to audit: every condition is in view, and every
  outcome points at the rule that produced it.
- Beside a process diagram such as handoff swimlanes, to explain
  how one of its branch points gets decided.

## When not to use

- A path the assistant took step by step through branching choices: use a
  fault tree or an option tree.
- One decision a person has to make: use an approval card.
- Traffic split between models: use the model router.

## Usage

The table is an entity. Create it with an id and a name, describe its
input and output columns and its rules, then pass a request with
`set_request` to start the check.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::decision_table::{
    DecisionInput, DecisionOutput, DecisionRequest, DecisionRule, DecisionTable, OutputTone,
};

fn shipping_table(window: &mut Window, cx: &mut App) -> Entity<DecisionTable> {
    cx.new(|cx| {
        let mut table = DecisionTable::new("shipping", "Shipping method", window, cx)
            .inputs(vec![
                DecisionInput::new("weight", "Weight", "kg"),
                DecisionInput::new("zone", "Zone", "string"),
            ])
            .outputs(vec![DecisionOutput::new("method", "Method")])
            .rules(vec![
                DecisionRule::new("heavy")
                    .when("weight", "> 30")
                    .then_badge("method", "Freight", OutputTone::Warn),
                DecisionRule::new("local")
                    .when("zone", "\"Local\"")
                    .then_badge("method", "Courier", OutputTone::Ok),
                DecisionRule::new("rest").then("method", "Standard post"),
            ]);
        table.set_request(
            DecisionRequest::new("parcel-77", "Lena Brandt")
                .value("weight", 4.5, "4.5 kg")
                .value("zone", "Local", "Local"),
            cx,
        );
        table
    })
}
```

## Examples

### A request to check

A request names who asked and, with `from`, where it came from. Each
`value` gives an input's value and how its chip reads. A new request id
starts a fresh check; passing the id already shown does nothing.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::decision_table::{DecisionRequest, DecisionTable};

fn check_order(table: &Entity<DecisionTable>, cx: &mut App) {
    let request = DecisionRequest::new("order-5120", "Tomas Herrera")
        .from("Help centre", "Order #5120")
        .value("total", 312.0, "$312")
        .value("tier", "Silver", "Silver")
        .value("days", 12.0, "12 days");
    table.update(cx, |table, cx| table.set_request(request, cx));
}
```

### Conditions

Conditions are written the way decision tables usually write them. A rule
with no condition on an input accepts anything there, shown as "-".

```rust
use isonomic_ui_extra::decision_table::{DecisionRule, OutputTone};

fn return_rules() -> Vec<DecisionRule> {
    vec![
        DecisionRule::new("late")
            .when("days", "> 60")
            .then_badge("result", "Decline", OutputTone::Bad)
            .note("Past the return window."),
        DecisionRule::new("small")
            .when("total", "[0..50]")
            .then_badge("result", "Refund", OutputTone::Ok),
        DecisionRule::new("vip")
            .when("tier", "\"Gold\", \"Platinum\"")
            .then_badge("result", "Refund", OutputTone::Ok),
        DecisionRule::new("not-basic")
            .when("tier", "not(\"Basic\")")
            .when("total", "<= 500")
            .then_badge("result", "Store credit", OutputTone::Info),
        DecisionRule::new("fallback").then_badge("result", "Review", OutputTone::Warn),
    ]
}
```

### Outputs as badges

`then` writes an output as plain text, and `then_badge` as a badge in a
tone: `Ok`, `Warn`, `Bad` or `Info`.

```rust
use isonomic_ui_extra::decision_table::{DecisionOutput, DecisionRule, OutputTone};

fn outputs() -> Vec<DecisionOutput> {
    vec![
        DecisionOutput::new("result", "Result"),
        DecisionOutput::new("owner", "Handled by"),
    ]
}

fn escalate() -> DecisionRule {
    DecisionRule::new("escalate")
        .when("total", ">= 1000")
        .then_badge("result", "Escalate", OutputTone::Warn)
        .then("owner", "Finance team")
}
```

## API Reference

### DecisionTable

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(id, name, &mut Window, &mut Context<Self>)` | none | An empty table; the name shows in its head. |
| `inputs` | `Vec<DecisionInput>` | empty | The input columns, each with an id, a label and the kind of value it takes. |
| `outputs` | `Vec<DecisionOutput>` | empty | The output columns, past a quiet divider. |
| `rules` | `Vec<DecisionRule>` | empty | One row per rule, checked in order. |
| `policy` | `HitPolicy` | `First` | `Unique`, `First`, `Priority`, `Any` or `Collect`, shown as a letter in the corner. `First` stops at the first match; the others check every rule. |
| `version` | `impl Into<SharedString>` | none | A small tag beside the name, such as "v3". |
| `agent` | `impl Into<SharedString>` | none | The assistant that decides. |
| `history` | `Vec<DecisionRequest>` | empty | Earlier requests as faces in the foot. |
| `pace` | `Duration` | 420 ms | Time per rule while checking; zero shows the result at once. |
| `set_request` | `(DecisionRequest, &mut Context<Self>)` | | Starts a check, unless the id is the one already shown. |
| `matched` / `finished` / `open_card` | | | The rules matched so far, whether the check is over, and the rule whose card is open. |

### Events

| Event | Payload | Description |
| --- | --- | --- |
| `DecisionTableEvent::Decided` | `Vec<SharedString>` | A check finished, with the ids of the rules that matched. |
| `DecisionTableEvent::Pick` | `SharedString` | A face in the foot was clicked. Look the request up and pass it to `set_request` to check it again. |

### Rules and requests

| Method | Type | Description |
| --- | --- | --- |
| `DecisionRule::new` | `impl Into<SharedString>` | A rule that matches anything until it gets conditions. |
| `DecisionRule::when` | `(input, condition)` | A condition on one input. |
| `DecisionRule::then` / `then_badge` | `(output, text)` / `(output, text, OutputTone)` | An output, as text or as a badge. |
| `DecisionRule::note` | `impl Into<SharedString>` | Why the rule exists, shown in the notes column and on the rule's card. |
| `DecisionRequest::new` | `(id, name)` | A request from someone. |
| `DecisionRequest::from` | `(source, detail)` | Where it came from, such as "Web form" and "Claim #311". |
| `DecisionRequest::source_icon` | `impl IconNamed` | A small icon before where it came from, such as the channel's mark. |
| `DecisionRequest::value` | `(input, impl Into<DecisionValue>, shown)` | An input's value (a number or text) and its chip text. |

The checking logic is public too, for tests or a summary elsewhere:
`condition_holds`, `rule_cells`, `decide` and `shown_condition`.

Source: [`decision_table.rs`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/decision_table.rs)

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves to the rules, which are a single stop. |
| `Up` / `Down` | The rule before or after. |
| `Home` / `End` | Jumps to the top rule or the bottom one. |
| `Enter` / `Space` | Opens the rule's card, with every condition beside the request's value. |
| `Escape` | Closes the card. |

## Accessibility

- The rules form a table, and every rule is a row that reads its number
  and whether it matched.
- The rule's card lists each condition next to the request's value.
- A status line under the table says which rule is being checked and,
  once done, which one matched.
- The request is a group named after the person who asked, and each face
  in the foot is a button that says "Check Ines again".

## Motion

- The rules are checked one after another: each cell ticks or crosses in
  turn.
- A rule gives up at its first failing cell and dims again; the rule that
  matches is tinted and its outputs stand out.
- When the system asks for less motion, or the pace is zero, the result
  is shown straight away.

## Responsive behavior

- When the table is narrower than 800 px, the notes column is left out;
  each rule's card still carries its note.
- In a narrow column the table keeps its minimum width and scrolls
  sideways inside its frame.
- Colours come from the theme, so light and dark follow the app.

## Notes

- Write conditions in the usual table form: `-`, `< 50`, `[50..500]`,
  `"Gold", "Platinum"`, `not("Basic")`. No parsing on your side is needed.
- End with a catch-all rule (no conditions) under the `First` policy, so
  every request lands somewhere.
- Give each request its own id; the same id is not checked twice.

## Related

- [Fault tree](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/fault_tree.rs): the possible causes of a failure, joined by and/or gates, each with a verdict and its evidence.
- [Handoff swimlanes](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/handoff_swimlanes.rs): who does what in a run and where work changes hands, one lane per person, assistant and tool.
- [Approval card](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/approval_card.rs): an assistant asks before it does something hard to undo.
- [Model router](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/model_router.rs): how a gateway splits its traffic across models.
