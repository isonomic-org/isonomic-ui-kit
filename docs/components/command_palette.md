# Command palette

`CommandPalette` gathers every action of your app into one searchable
list. Commands are grouped, the recently used ones come first, each row can
carry an icon, a quiet note and its shortcut, and typing narrows the list to
the best matches across all groups.

## When to use

- A palette opened from a shortcut that runs actions from anywhere in your
  product
- Experienced users who would rather reach any screen or action from the
  keyboard than hunt for it with the pointer

## When not to use

- As the sole route to a screen or action: the regular navigation should
  stay visible as well
- For a handful of actions: a few buttons are easier to find

## Usage

The palette is an entity. Create it with its commands, subscribe to
`PaletteEvent`, run the command named by `Run`, and close your dialog or
popover on `Dismiss`.

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::prelude::FluentBuilder as _;
use isonomic_ui::*;
use isonomic_ui_extra::command_palette::{CommandPalette, PaletteCommand, PaletteEvent};

struct Workspace {
    palette: Entity<CommandPalette>,
    palette_open: bool,
    _palette_events: Subscription,
}

impl Workspace {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let commands = vec![
            PaletteCommand::new("find", "Go to", "Find a file")
                .icon(IconName::Search)
                .keys("cmd-p"),
            PaletteCommand::new("settings", "Go to", "Open settings").icon(IconName::Settings),
            PaletteCommand::new("theme", "General", "Switch to dark theme").icon(IconName::Moon),
            PaletteCommand::new("share", "Share", "Copy a link to this page")
                .icon(IconName::Copy)
                .unavailable("Save the page first"),
        ];
        let palette = cx.new(|cx| {
            let mut palette = CommandPalette::new(commands, window, cx);
            palette.set_recent(vec!["find".into()], cx);
            palette
        });
        let events = cx.subscribe(&palette, |this: &mut Self, _, event, cx| {
            match event {
                PaletteEvent::Run(id) => println!("run {id}"),
                PaletteEvent::Dismiss => {}
            }
            this.palette_open = false;
            cx.notify();
        });
        Self {
            palette,
            palette_open: true,
            _palette_events: events,
        }
    }
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .when(self.palette_open, |this| this.child(self.palette.clone()))
    }
}
```

## API Reference

### CommandPalette

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `CommandPalette::new` | `(Vec<PaletteCommand>, &mut Window, &mut Context<Self>)` | none | The commands, each naming its group; groups show in the order they first appear. |
| `set_recent` | `(Vec<SharedString>, cx)` | empty | Ids of recently run commands, newest first; they lead the list while the field is empty. |
| `set_placeholder` | `(impl Into<SharedString>, window, cx)` | `"Type a command"` | Text in the empty field. |
| `set_empty_text` | `(impl Into<SharedString>, cx)` | `"No commands match."` | Text when nothing matches. |
| `set_width` | `(Pixels, cx)` | `520 px` | The widest the palette grows. |
| `set_input_size` | `(Size, cx)` | `Size::Medium` | The size of the search field. |
| `set_row_height` | `(Pixels, cx)` | `40 px` | The height of each row. |
| `set_keep_groups` | `(bool, cx)` | `false` | Keep matches under their group headings while typing. |
| `set_select_first` | `(bool, cx)` | `true` | Select the first row as soon as the palette shows. |
| `set_escape_hint` | `(bool, cx)` | `false` | Show an Esc key at the end of the field. |
| `set_footer_hints` | `(impl IntoIterator<Item = impl Into<SharedString>>, cx)` | move, run, close | The hints in the footer, such as "Enter to run": the keys before "to" show as key caps when every word before it names a key ("Type to search" stays words). An empty list hides the hints; the footer still shows when `set_open_keys` is set. |
| `set_open_keys` | `(&'static str, cx)` | none | The keys that open the palette, such as `"ctrl-k"`, as key caps at the footer's end. It must parse as a keystroke; debug builds stop on one that does not. |
| `set_hold_focus` | `(bool, cx)` | `false` | Keep Tab on the field when the palette floats over other content. |
| `reset_selection` | `cx` | none | Forget keyboard movement, so the next showing starts fresh. |
| `PaletteEvent::Run` | `SharedString` | none | Emitted with the id of the command to run. |
| `PaletteEvent::Dismiss` | none | none | Emitted on Escape: close the palette. |
| `PaletteCommand::new` | `(id, group, name)` | none | One command. |
| `PaletteCommand::icon` | `impl IconNamed` | none | An icon before the name, from the component set or the full catalog. |
| `PaletteCommand::keys` | `&'static str` | none | The shortcut shown on the row, such as `"cmd-shift-p"`. |
| `PaletteCommand::meta` | `impl Into<SharedString>` | none | A quiet note at the end of the row, such as a date. |
| `PaletteCommand::detail` | `impl Into<SharedString>` | none | A few quiet words after the name, such as what it acts on. |
| `PaletteCommand::unavailable` | `impl Into<SharedString>` | none | Greys the row out and says why it cannot run now. |

[`CommandPalette`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/command_palette.rs

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Up` / `Down` | Moves the highlight row by row across every group |
| `Enter` | Runs the highlighted command |
| `Escape` | Asks you to close the palette |
| `Tab` | With `set_hold_focus(true)`, stays on the field instead of leaving the palette |

## Accessibility

- Each row reports whether it is selected, and an unavailable row is
  announced together with the reason it cannot run
- Group headings label the commands beneath them
- The shortcut on a row is shown as keys, and the Esc hint is labelled
  "Escape"

## Motion

- The highlight moves to the active row at once, with no slide
- The list scrolls just far enough to keep the highlighted row in view
- A command that cannot run keeps its place in the list, greyed, so the
  layout does not shift when it becomes available

## More motion

- Recent commands stay at the top while nothing is typed, so the most
  likely next action is always in the same place
- Typing reorders the list by match quality on every keystroke, without
  animation

## Responsive behavior

- The palette fills its container up to the width set with `set_width`
- Colors come from the active theme, so light and dark themes work without
  extra setup
