# Form card

A short form that an assistant hands to the person in the middle of a
conversation, when it needs structured answers to carry on. It brings its own
fields, checks them, waits while the answers are sent and then folds into a
summary with a way back to editing.

## Usage

Build the fields from what the assistant asked for, create the card as an
entity and subscribe to it. `FormCardEvent::Submit` arrives only when every
field passes its checks; the card then shows a spinner until you call
`set_status` with `Submitted`, or with `Editing` when sending failed.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::form_card::{FieldKind, FormCard, FormCardEvent, FormField, FormStatus};

struct ExpenseRequest {
    form: Entity<FormCard>,
    _submitted: Subscription,
}

impl ExpenseRequest {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let fields = vec![
            FormField::new("merchant", "Where was it spent", FieldKind::Text).required(),
            FormField::new(
                "amount",
                "Amount in dollars",
                FieldKind::Number {
                    min: Some(0.01),
                    max: Some(5000.),
                },
            )
            .required()
            .placeholder("42.50"),
            FormField::new("approver", "Approver email", FieldKind::Email)
                .description("Usually your team lead."),
        ];
        let form = cx.new(|cx| {
            FormCard::new("File an expense", fields, window, cx).submit_label("Send for approval")
        });
        let submitted = cx.subscribe(&form, |_this, form, event: &FormCardEvent, cx| {
            let FormCardEvent::Submit(answers) = event else {
                return;
            };
            let accepted = !answers.is_empty();
            form.update(cx, |form, cx| {
                let next = if accepted {
                    FormStatus::Submitted
                } else {
                    FormStatus::Editing
                };
                form.set_status(next, cx);
            });
        });
        Self {
            form,
            _submitted: submitted,
        }
    }
}

impl Render for ExpenseRequest {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().max_w(px(420.)).child(self.form.clone())
    }
}
```

In a real application, send the answers to the assistant from the
subscription and set the status once it confirms they arrived.

## Props

### FormCard

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `FormCard::new` | `(title, Vec<FormField>, &mut Window, &mut Context<Self>)` | none | The card with its heading and fields, in the order given. |
| `description` | `impl Into<SharedString>` | none | A line under the heading. |
| `submit_label` | `impl Into<SharedString>` | `"Submit"` | Text of the primary button. |
| `status` | `-> FormStatus` | `Editing` | Where the form stands. |
| `set_status` | `(FormStatus, &mut Context<Self>)` | none | `Submitted` folds the card into a summary with an edit button; `Editing` returns to the fields. |
| `values` | `&Context<Self> -> Vec<(SharedString, FormValue)>` | none | Every answer by field name, in field order. |
| `FormCardEvent::Submit` | `Vec<(SharedString, FormValue)>` | none | Emitted on a submit with no problems; the card switches to `Submitting`. |
| `skippable` | `bool` | `false` | Offers Skip beside the submit button; Skip, or Escape in the form, emits `FormCardEvent::Skipped` and the card says it was skipped. |
| `set_moved_on` | `(bool, &mut Context<Self>)` | `false` | Shows that the person sent a new message instead of answering: the card says it was not answered and takes no input. `false` brings a moved-on card back; a skipped card stays skipped. |
| `unanswered` | `-> Option<Unanswered>` | `None` | `Skipped` or `MovedOn` once the card takes no input; `Unanswered` is in `isonomic_ui_extra::common`. Escape skips at once, and a skip is final; a form moved on from keeps what was typed and gets it back when the host brings the form back. |
| `FormCardEvent::Skipped` | none | none | Emitted when the person declines to fill in the form. |
| `answered` | `Vec<(SharedString, FormValue)>` | none | Starts the form frozen with these answers by field name. |
| `set_answered` | `(Option<Vec<(SharedString, FormValue)>>, &mut Context<Self>)` | `None` | Freezes the form on these answers: the summary, read-only, marked answered, with no way back to editing. This is how an answered form is drawn again from history; `None` thaws it. |
| `set_unanswered` | `(Option<Unanswered>, &mut Context<Self>)` | `None` | Shows why the form takes no answer any more, including `Expired` and `Withdrawn`. |
| `frozen` | `-> bool` | `false` | Whether the form is answered from history or not answered for a reason; a frozen form takes no input and reports nothing. |
| `writing` / `set_writing` | `bool` | `false` | Draws the card while its input is still arriving: the title, description and labels not known yet (empty) are bars the height of their line. Fields take no input and Submit is off until it is written. |

Built-in checks cover required fields (a checkbox or switch counts as
answered when it is on), the shape of an email address and the bounds of a
number. A field shows its problem once it has been left, or after a submit
was tried, and the button row says how many fields still need attention.

### FormField

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `FormField::new` | `(name, label, FieldKind)` | none | A field; its answer is reported under `name`. |
| `required` | none | optional | The field must be answered, or switched on. |
| `description` | `impl Into<SharedString>` | none | A line of help under the field. |
| `placeholder` | `impl Into<SharedString>` | none | Greyed example text in an empty field. |

Every kind of field, and the shape of the answers:

```rust
use isonomic_ui::*;
use isonomic_ui_extra::form_card::{FieldKind, FormField, FormValue, shown};

fn every_kind() -> Vec<FormField> {
    let sizes: Vec<SharedString> = vec!["Small".into(), "Medium".into(), "Large".into()];
    let tiers: Vec<SharedString> = vec!["Free".into(), "Team".into()];
    vec![
        FormField::new("title", "Project title", FieldKind::Text),
        FormField::new("owner", "Owner email", FieldKind::Email),
        FormField::new(
            "seats",
            "Seats",
            FieldKind::Number {
                min: Some(1.),
                max: None,
            },
        ),
        FormField::new("brief", "Short brief", FieldKind::Note),
        FormField::new("size", "Team size", FieldKind::Select(sizes)),
        FormField::new("tier", "Plan", FieldKind::Choice(tiers)),
        FormField::new("terms", "I agree to the terms", FieldKind::Checkbox).required(),
        FormField::new("digest", "Weekly digest", FieldKind::Switch),
    ]
}

fn summary_line(name: &str, value: &FormValue) -> String {
    // Text answers come back as `FormValue::Text`, boxes and switches as `FormValue::Flag`.
    format!("{name}: {}", shown(value))
}
```

`problem(&field, &value)` returns the message the card would show for an
answer, and `attention(count)` the sentence used under the fields, so the
same wording can be reused elsewhere.
