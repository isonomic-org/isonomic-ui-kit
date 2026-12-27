# Model picker

The model switch of a chat composer. A small trigger opens a menu where
each model has a short tagline and a row of five-step meters, such as speed,
depth and price; the footer shows a note for the model under the pointer or
the arrow keys, like how soon it starts and what it costs. Under the models
sit switches for settings that travel with the model, and a switch can
unfold a choice of levels while it is on.

## When to use

- The model switch in a composer toolbar, where people trade speed, cost and
  quality from one message to the next
- Products with a handful of models, each faster, smarter or cheaper than
  the next, plus settings that go with the model: deeper reasoning, a level of
  effort, live lookups
- When people should see what a choice will cost before they send: the
  footer carries the note of the model in focus

## When not to use

- Dozens of models from many providers with no need to compare them: a
  searchable combobox or command palette scales further. For a long list
  that still needs the meters, turn on `searchable`
- A settings page with every parameter: this menu holds only the few
  choices people revisit message by message
- A plain choice between two options: a segmented control says it with less

## Usage

Name the meter columns once with `columns`, then add each model with its
ratings from 0 to 5 in the same order. A model with no ratings, such as one
that routes to others, shows "Not fixed" in place of the meters. Left to
itself the picker keeps the chosen model and the settings in its own state,
starting from the `default_*` values.

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::*;
use isonomic_ui_extra::model_picker::{ModelOption, ModelPicker, PickerSetting};

fn composer_model() -> impl IntoElement {
    ModelPicker::new("composer-model")
        .columns(["Speed", "Quality", "Cost"])
        .model(
            ModelOption::new("swift", "Swift")
                .tagline("Short answers")
                .ratings([5, 2, 1])
                .note("Replies at once, 0.40 per million tokens"),
        )
        .model(
            ModelOption::new("sage", "Sage")
                .tagline("Careful drafting")
                .ratings([2, 5, 4])
                .note("Replies in about 4 s, 12.00 per million tokens"),
        )
        .model(
            ModelOption::new("relay", "Relay")
                .tagline("Picks per message")
                .icon(IconName::Network)
                .note("Billed as the model that answers"),
        )
        .default_value("sage")
        .setting(
            PickerSetting::new("think", "Think longer")
                .icon(IconName::Cpu)
                .levels(["Light", "Balanced", "Deep"])
                .levels_label("Effort")
                .default_level(1),
        )
        .setting(PickerSetting::new("web", "Search the web").icon(IconName::Globe))
}
```

A setting's icon also shows on the trigger while the setting is on, so the
toolbar says at a glance that deeper thinking is switched on.

## Examples

### Wired to your chat settings

To keep the choice in your own state, pass `value` and the settings' `on`
and `level`, and update them from `on_change` and `on_setting_change`.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::model_picker::{ModelOption, ModelPicker, PickerSetting, SettingChange};

struct ChatSettings {
    model: SharedString,
    thinking: bool,
    effort: usize,
}

impl Render for ChatSettings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let on_model = cx.entity();
        let on_setting = cx.entity();
        ModelPicker::new("chat-model")
            .columns(["Speed", "Quality"])
            .model(ModelOption::new("lite", "Lite").ratings([5, 2]))
            .model(ModelOption::new("pro", "Pro").ratings([3, 5]))
            .value(self.model.clone())
            .setting(
                PickerSetting::new("thinking", "Extended thinking")
                    .on(self.thinking)
                    .levels(["Low", "Medium", "High"])
                    .level(self.effort),
            )
            .on_change(move |id, _, cx| {
                let id = id.clone();
                on_model.update(cx, |this, cx| {
                    this.model = id;
                    cx.notify();
                });
            })
            .on_setting_change(move |_, change, _, cx| {
                on_setting.update(cx, |this, cx| {
                    match change {
                        SettingChange::Switched(on) => this.thinking = on,
                        SettingChange::Level(level) => this.effort = level,
                    }
                    cx.notify();
                });
            })
    }
}
```

### A bottom composer and an automatic choice

For a composer placed along the window's lower edge, open the menu upwards
with `above(true)`; when the trigger is at the far end of the toolbar, line
the menu up with that end with `align_end(true)`.

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::*;
use isonomic_ui_extra::model_picker::{ModelOption, ModelPicker};

fn bottom_composer_model() -> impl IntoElement {
    ModelPicker::new("footer-model")
        .above(true)
        .align_end(true)
        .columns(["Speed", "Quality", "Cost"])
        .model(
            ModelOption::new("auto", "Auto")
                .icon(IconName::Network)
                .tagline("Routes each message")
                .note("Chooses the cheapest model that fits"),
        )
        .model(ModelOption::new("quick", "Quick").ratings([5, 3, 1]))
        .model(ModelOption::new("deep", "Deep").ratings([2, 5, 5]))
}
```

### A plainer menu

The look can be pared down: a header of your own, no tiles, no caret, the
check at the end of the row, a filled chosen row, custom row padding and no
footer.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::model_picker::{ModelOption, ModelPicker};

fn on_device_model() -> impl IntoElement {
    ModelPicker::new("device-model")
        .header("On this device")
        .tile(false)
        .caret(false)
        .trailing_check(true)
        .chosen_fill(true)
        .row_padding(Edges {
            top: px(6.),
            right: px(12.),
            bottom: px(6.),
            left: px(12.),
        })
        .row_gap(px(2.))
        .footer(false)
        .model(ModelOption::new("small", "Small, 3B"))
        .model(ModelOption::new("medium", "Medium, 8B"))
}
```

## API reference

### ModelPicker

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `impl Into<ElementId>` | none | Creates a picker with no models; the id keeps its state. |
| `model` | `ModelOption` | none | Adds a model after the ones already added. |
| `columns` | `impl IntoIterator<Item = impl Into<SharedString>>` | none | Names what the meters measure, in rating order. |
| `setting` | `PickerSetting` | none | Adds a setting under the models. |
| `value` | `impl Into<SharedString>` | none | Controls the chosen model by id; pair it with `on_change`. |
| `default_value` | `impl Into<SharedString>` | the first model | The starting model when the picker keeps the choice. |
| `on_change` | `Fn(&SharedString, &mut Window, &mut App)` | none | Called with the id of a newly chosen model. |
| `on_setting_change` | `Fn(&SharedString, SettingChange, &mut Window, &mut App)` | none | Called with a setting's id and what changed. |
| `above` | `bool` | `false` | Opens the menu above the trigger. |
| `align_end` | `bool` | `false` | Lines the menu up with the end of the trigger. |
| `searchable` | `impl Into<SharedString>` | off | Adds a search field with this placeholder over the models. |
| `meter_style` | `MeterStyle` | `MeterStyle::Steps` | Five steps, or one thin bar with `MeterStyle::Bar`. |
| `context_column` | `impl Into<SharedString>` | none | Adds a column with each model's context window as a bar. |
| `header` | `impl Into<SharedString>` | `"Model"` with columns | A header row above the models. |
| `tile` / `caret` / `footer` | `bool` | `true` | Show the maker mark, the trigger's chevron and the footer. |
| `trailing_check` / `chosen_fill` | `bool` | `false` | Check at the row's end; fill the chosen row. |
| `row_padding` / `row_gap` | `Edges<Pixels>` / `Pixels` | 8 px sides / none | Spacing of the model rows. Rows are 48 high with a tagline, 32 without. |
| `more_models` | `(label, Fn(&mut Window, &mut App))` | none | A closing row, such as "Get more models", in the footer's place. |
| `Styled` methods | GPUI styles | none | Style the menu surface. |

### ModelOption and PickerSetting

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `ModelOption::new` | `(id, name)` | none | A model on offer. |
| `ModelOption::tagline` / `note` | `impl Into<SharedString>` | none | A short line on the row; the footer line while it is in focus. |
| `ModelOption::ratings` | `impl IntoIterator<Item = u8>` | none | Ratings from 0 to 5 under each column. |
| `ModelOption::mark` | `MakerMark` | the monogram | The maker's mark, such as its logo in its own colours; wins over `logo` and `icon`. Without any of the three the model shows the `MakerMark` monogram. |
| `ModelOption::icon` | `IconName` | none | An icon drawn bare in place of a maker's mark, for a model that is no one maker's, such as a router: 24 px on the row, 16 px on the trigger. |
| `ModelOption::logo` | SVG path | none | The maker's logo from the app's assets, drawn in one colour inside its `MakerMark`; wins over `icon`. |
| `ModelOption::provider` | `impl Into<SharedString>` | none | Groups the model under its provider and makes it findable by it. |
| `ModelOption::context_window` | `u64` | none | Tokens the model holds at once, for the context column. |
| `PickerSetting::new` | `(id, label)` | off | A switch under the models. |
| `PickerSetting::icon` | `IconName` | none | Shown before the label, and on the trigger while on. |
| `PickerSetting::on` / `default_on` | `bool` | `false` | Controlled or starting state of the switch. |
| `PickerSetting::levels` / `levels_label` | list / `impl Into<SharedString>` | none / `"Level"` | Levels offered while the switch is on, and their label. |
| `PickerSetting::level` / `default_level` | `usize` | `0` | Controlled or starting level, by position. |
| `PickerSetting::switchable` | `bool` | `true` | `false` drops the switch: always on, its levels on its own row, as for Effort. |

## Keyboard interactions

| Key | What it does |
| --- | --- |
| `Enter` or `Space` | With focus on the trigger: opens the menu. |
| `Up` or `Down` | In the list: moves between models; the footer follows. |
| `Home` or `End` | In the list: jumps to the first or last model. |
| `Enter` or `Space` | Inside the list: chooses the model in focus and closes the menu. |
| `Esc` | Closes the menu and gives focus back to the trigger. |

With a search field, typing narrows the list, `Up` and `Down` still move
through what is left, and `Enter` picks.

## Accessibility

- The trigger's accessible name carries the chosen model, as in "Model:
  Sage"
- The models form a list box of options, and the chosen one is marked
- Settings are real switches, and each level is its own control
- Write each note in plain words, since it is read as text, not drawn

## Motion

- The menu opens and closes with the kit's popover animation
- The row under the pointer or the keyboard is filled, and the footer note
  changes to that model

## Responsive behavior

- The menu is 320 px wide, and wider by the context column when it has one
- Colours come from the active theme, so the picker follows light and dark
  themes with no extra work

## Implementation notes

- The menu floats above the page from the trigger, so a composer that clips
  its content does not cut it
- Use `above(true)` for a composer along the window's lower edge, and
  `align_end(true)` when the trigger is on the right of its toolbar
- Keep taglines to two or three words: beside the meters, a row fits only
  a brief line
- Put timing and price in each model's `note`, worded as people would say
  it

## Related

- [Combobox](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/combobox.rs):
  a searchable list for many plain options
- [Source](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/model_picker.rs)
  of the model picker

## Guides

- Show only what helps the choice: a name, a two or three word tagline and
  the few qualities that differ between your models
- Choose a sensible default with `default_value`, and remember the last pick
  per conversation in your own state
- Keep reasoning depth or effort as a setting with levels rather than as
  extra models, so the list stays short
- When a model fails, keep the person's choice visible and say in your own
  view what happened, instead of switching models silently

## Overview

The same picker grows into a full comparison when the list is long: a search
field, models grouped by provider, one-bar meters and a context column that
draws each model's context window against the largest on offer.

## Usage with your data

Map your catalogue onto `ModelOption`s. Give each its provider to group the
rows, its context window for the context column, and a note worded for this
conversation.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::model_picker::{MeterStyle, ModelOption, ModelPicker};

struct CatalogEntry {
    id: &'static str,
    title: &'static str,
    vendor: &'static str,
    tokens: u64,
    speed: u8,
    price: u8,
}

fn catalog_picker(entries: &[CatalogEntry], current: SharedString) -> impl IntoElement {
    entries.iter().fold(
        ModelPicker::new("catalog-model")
            .searchable("Search models")
            .meter_style(MeterStyle::Bar)
            .columns(["Speed", "Price"])
            .context_column("Context")
            .value(current),
        |picker, entry| {
            picker.model(
                ModelOption::new(entry.id, entry.title)
                    .provider(entry.vendor)
                    .context_window(entry.tokens)
                    .ratings([entry.speed, entry.price]),
            )
        },
    )
}
```

The search keeps the models whose name, tagline or provider hold every word
typed. `context_words` turns a token count into the short form the column
shows, such as `"128K"` or `"1.5M"`.

## Props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `ModelPicker::searchable` | `impl Into<SharedString>` | off | Search field over the models; it takes the keyboard when the menu opens. |
| `ModelPicker::meter_style` | `MeterStyle` | `Steps` | `Bar` draws each rating as one thin bar. |
| `ModelPicker::context_column` | `impl Into<SharedString>` | none | The heading of the context column. |
| `ModelOption::provider` | `impl Into<SharedString>` | none | Groups rows by provider, in the order providers first appear. |
| `ModelOption::context_window` | `u64` | none | The size of the model's context window, in tokens. |
| `context_words` | `fn(u64) -> String` | none | A token count in short words. |
| `list_id` / `row_id` | `fn(id) -> ElementId` / `fn(id, &str) -> ElementId` | none | The ids of the list and of one model's row, for tests. |
