# Question card

An assistant's question in a card of its own, sitting above the chat
composer. It offers numbered options or Approve and Decline, can mark the
answer it would pick, and by default ends with a row where people can
answer in their own words. One click or one number key answers and brings up the next
question.

## When to use

- An assistant in a chat needs a single answer before it carries on:
  which option, yes or no, which version
- Several tasks are waiting on the person at once: one card holds them all,
  with a pager, right where they type
- Answering from the keyboard should be quick: number keys, arrows and
  Enter all work while the chat stays in view

## When not to use

- Working through many open decisions from several agents as a list: use
  [`QuickDecisionList`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/quick_decision_list.rs)
- Approving tool calls, file edits or outgoing messages with their diff or
  arguments: use
  [`ApprovalStack`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/approval_stack.rs)
- Steering a run while it is working: use
  [`RunSteeringPanel`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/run_steering_panel.rs)

## Usage

The card is an entity that keeps the questions still waiting. Make it with
its first questions, render it above your composer, and listen for
`QuestionCardEvent::Answered`: an answered question leaves the card by
itself, and the next one shows.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::question_card::{Question, QuestionCard, QuestionCardEvent, QuestionOption};

struct Chat {
    questions: Entity<QuestionCard>,
    _answers: Subscription,
}

impl Chat {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let question = Question::new("db", "Which database should the prototype use?")
            .task("Set up the backend")
            .option(
                QuestionOption::new("sqlite", "SQLite")
                    .summary("One file, nothing to run")
                    .recommended(true),
            )
            .option(QuestionOption::new("postgres", "Postgres").summary("Closer to production"))
            .option(QuestionOption::new("memory", "In memory").summary("Lost on restart"));
        let questions = cx.new(|cx| QuestionCard::new(window, cx).questions([question]));
        let answers = cx.subscribe(
            &questions,
            |_this, _card, event: &QuestionCardEvent, _cx| {
                if let QuestionCardEvent::Answered { question, answer } = event {
                    println!("{question}: {answer:?}");
                }
            },
        );
        Self {
            questions,
            _answers: answers,
        }
    }
}

impl Render for Chat {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(self.questions.clone())
            .child("Your composer goes here")
    }
}
```

## Examples

### An approval

`Question::approval` asks for Approve or Decline instead of options. Add
two or three facts for the person to weigh.

```rust
use isonomic_ui_extra::question_card::Question;

fn send_invoice() -> Question {
    Question::approval("send-invoice", "Send invoice 2291 to the client?")
        .task("Month-end billing")
        .fact("To", "accounts@harbourcafe.example")
        .fact("Amount", "EUR 1,480.00")
}
```

### A pick laid out as cards

`QuestionLayout::Cards` shows the options as cards in two columns, for
choices that need a few words each. `reason` says why one is suggested and
marks it as recommended.

```rust
use isonomic_ui_extra::question_card::{Question, QuestionLayout, QuestionOption};

fn pick_layout() -> Question {
    Question::new("layout", "How should the pricing page be laid out?")
        .layout(QuestionLayout::Cards)
        .option(
            QuestionOption::new("table", "Comparison table")
                .summary("Every plan side by side")
                .reason("Most visitors compare two plans"),
        )
        .option(QuestionOption::new("cards", "Plan cards").summary("One card per plan"))
        .option(QuestionOption::new("slider", "Usage slider").summary("Price follows usage"))
}
```

### Bring it up from elsewhere

`push` adds a question behind those waiting, and `reveal` unfolds the card
and puts the keyboard on its selected row, for example when a notification
about a waiting question is clicked.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::question_card::{Question, QuestionCard, QuestionOption};

fn ask_now(card: &Entity<QuestionCard>, window: &mut Window, cx: &mut App) {
    let question = Question::new("tone", "Which tone for the reply?")
        .option(QuestionOption::new("warm", "Warm"))
        .option(QuestionOption::new("brief", "Brief"))
        .option(QuestionOption::new("formal", "Formal"));
    card.update(cx, |card, cx| {
        card.push(question, cx);
        card.reveal(window, cx);
    });
}
```

## API reference

### QuestionCard

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `QuestionCard::new` | `(&mut Window, &mut Context<QuestionCard>)` | none | An empty card; it takes no room until it has a question. |
| `questions` | `impl IntoIterator<Item = Question>` | none | The questions to start with, oldest first. |
| `folded` | `bool` | `false` | Starts folded to one line, such as "2 questions waiting", with Show. |
| `push` | `(Question, &mut Context<QuestionCard>)` | none | Adds a question behind the ones waiting. |
| `dismiss` | `(&str, &mut Context<QuestionCard>)` | none | Takes a question off the card without an answer. |
| `reveal` | `(&mut Window, &mut Context<QuestionCard>)` | none | Unfolds the card and focuses its selected row. |
| `open` | `&[Question]` | none | The questions still waiting. |
| `QuestionCardEvent::Answered` | `{ question: SharedString, answer: QuestionAnswer }` | none | A question was answered and left the card. |
| `update` | `(Question, &mut Context<QuestionCard>)` | none | Replaces the question with the same id, or adds it; for a question whose text is still arriving. |
| `QuestionCardEvent::Later` | `SharedString` | none | "Not now" or Escape folded the card on this question. |
| `AnsweredQuestion::new` | `(impl Into<ElementId>, Question, QuestionOutcome)` | none | Draws a question that left the card, frozen: read-only, in the same words and order, with the chosen option or options ticked, an answer in the person's own words quoted, or the reason it was not answered. |
| `QuestionOutcome` | `Answered(QuestionAnswer)`, `Unanswered(Unanswered)` | none | What became of a question, for `AnsweredQuestion`. |

### Question and QuestionOption

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `Question::new` | `(id, text)` | none | A question answered by one of its options. |
| `Question::approval` | `(id, text)` | none | A question answered with Approve or Decline. |
| `task` | `impl Into<SharedString>` | none | The task the question belongs to. |
| `option` | `QuestionOption` | none | Adds an option; three to five read best. |
| `fact` | `(label, value)` | none | A labelled fact to weigh, for an approval. |
| `layout` | `QuestionLayout` | `Rows` | `Cards` lays the options out in two columns. |
| `multiple` | `bool` | `false` | Lets several options be ticked and sent together. |
| `own_words` | `bool` | `true` | Offers the field for an answer in the person's own words; `false` when one of the options must be picked. |
| `QuestionOption::new` | `(id, title)` | none | One answer. |
| `summary` | `impl Into<SharedString>` | none | One line on what the choice means. |
| `recommended` | `bool` | `false` | Marks the suggested answer; mark at most one. |
| `reason` | `impl Into<SharedString>` | none | Why it is suggested; also marks it as recommended. |

## Keyboard interactions

| Key | Action |
| --- | --- |
| `1` to `9` | Answers with that row at once; the number after the last row goes to the field, when the question has one |
| `Home` or `End` | Selects the first or the last row |
| `Up` or `Down` | Moves between rows; Down from the last row enters the field (or stays on the row without one), Up from an empty field comes back. On cards the arrows also move across |
| `Enter` or `Space` | Answers with the selected row; in the field, Enter sends the typed answer |
| `1` to `9`, on a question with several picks | Ticks or unticks that row instead of answering |
| `Space`, on a question with several picks | Ticks or unticks the selected row |
| `Enter`, on a question with several picks | Sends the ticked rows; with none ticked, goes to the field, or does nothing without one |
| `Escape` | Folds the card to one line, as "Not now" does |

## Accessibility

- The card is a group named after the question, with a description of the
  keys that answer it
- Each row is a button whose name gives its number and title, whether it
  is recommended and why, and its summary
- The card is a tab stop of its own, so every key above works without a
  mouse, and after an answer focus stays on the card for the next question
- The pager's arrows are named "Previous question" and "Next question"

## Motion

- The card lifts above the page with a raised edge and a long, soft shadow
- Rows fade their background in as the pointer passes over them

## Responsive behavior

- The card takes the width of the column it is in, so give it the width of
  your composer
- Long titles, the task and fact values end in an ellipsis instead of
  leaving the card
- Colours come from the active theme and follow it between light and dark

## Notes

- Put the card directly over the message box, sharing its column; new
  prompts still go in the message box, and the card has a field of its own
- Offer between three and five options, each with a short summary, and
  recommend one at most
- After the last answer the card takes no room; move focus back to your
  composer in the handler for `Answered`

## Related

- [`QuickDecisionList`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/quick_decision_list.rs):
  open decisions with two quick answers each
- [`ApprovalStack`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/approval_stack.rs):
  the approval requests of a run as a stack of cards
- [`PromptComposer`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/prompt_composer.rs):
  the box where prompts are written and sent
- [`RunSteeringPanel`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/run_steering_panel.rs):
  notes and interruptions for a run that is working

## Overview

The same card also asks with option cards, marks the suggested option with
a reason, and takes one pick, several picks or a typed answer.

## Usage with your data

Turn the questions your assistant sends into `Question`s, with
`multiple(true)` when it accepts several answers, and hand each answer
back:

```rust
use isonomic_ui::*;
use isonomic_ui_extra::question_card::{
    Question, QuestionAnswer, QuestionCard, QuestionCardEvent, QuestionOption,
};

struct Pending {
    id: String,
    text: String,
    choices: Vec<(String, String)>,
    several: bool,
    suggested: Option<(String, String)>,
}

fn to_question(pending: &Pending) -> Question {
    pending.choices.iter().fold(
        Question::new(pending.id.clone(), pending.text.clone()).multiple(pending.several),
        |question, (id, label)| {
            let mut option = QuestionOption::new(id.clone(), label.clone());
            if let Some((_, why)) = pending.suggested.as_ref().filter(|(pick, _)| pick == id) {
                option = option.reason(why.clone());
            }
            question.option(option)
        },
    )
}

fn reply(event: &QuestionCardEvent) -> Option<(SharedString, Vec<String>)> {
    let QuestionCardEvent::Answered { question, answer } = event else {
        return None;
    };
    let picked = match answer {
        QuestionAnswer::Option(id) => vec![id.to_string()],
        QuestionAnswer::Options(ids) => ids.iter().map(|id| id.to_string()).collect(),
        QuestionAnswer::Text(text) => vec![text.to_string()],
        QuestionAnswer::Approve => vec!["approve".into()],
        QuestionAnswer::Decline => vec!["decline".into()],
    };
    Some((question.clone(), picked))
}
```

## Props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `Question::option` / `QuestionOption::summary` | `QuestionOption` / text | none | The options as rows or cards, each with a line of detail. |
| `QuestionOption::reason` | `impl Into<SharedString>` | none | The suggested option and why. |
| `Question::multiple` | `bool` | `false` | Ticking several options, then sending them with Send or Enter. |
| `Question::own_words` | `bool` | `true` | The field for own words; off, the card answers only with its options. |
| `Question::layout` | `QuestionLayout` | `Rows` | Rows, or cards in two columns. |
| `Question::writing` | `bool` | `false` | Draws the question while it is still arriving: text and option titles not known yet (empty) are bars the height of their line, and it takes no answer until it is written. |
| `QuestionCard::folded` | `bool` | `false` | Starts folded to one line. |
| `QuestionCardEvent::Answered` | event | none | Fired with the answer as soon as an option is picked, or from Send when several are ticked. |

The answer types:

```rust
use isonomic_ui::*;
use isonomic_ui_extra::question_card::QuestionAnswer;

fn describe(answer: &QuestionAnswer) -> String {
    match answer {
        QuestionAnswer::Option(id) => format!("picked {id}"),
        QuestionAnswer::Options(ids) => format!("picked {} options", ids.len()),
        QuestionAnswer::Text(text) => format!("wrote: {text}"),
        QuestionAnswer::Approve => "approved".into(),
        QuestionAnswer::Decline => "declined".into(),
    }
}
```

Arrow keys move between options, and Enter or Space picks the selected
one.
