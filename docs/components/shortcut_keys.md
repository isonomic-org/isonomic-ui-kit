# Shortcut keys

Key caps for a keyboard shortcut, written once in a neutral form and drawn
the way each platform writes it: a single `mod` key becomes ⌘ on a Mac and
Ctrl elsewhere. Sequences ("⌘K, then P") and alternatives ("or") are
supported, and screen readers hear the shortcut in words.

## When to use

- Beside a menu item or a command, to show its shortcut.
- In a reference panel of every shortcut an app offers.
- Inside a sentence that names a key, such as "press Esc to close".
- Inside a tooltip, next to what the shortcut does.

## When not to use

- For a status or a count: use a badge.
- For code, a command line or a file path: use a code block or monospace
  text.
- For something people click or remove: use a button or a tag input.
- On touch-only screens with no keyboard: leave the hint out.

## Usage

Write the keys of one step joined by `-`, with `mod` for the platform's
command key. The caps follow the platform the build runs on.

```rust
use isonomic_ui::component::h_flex;
use isonomic_ui::*;
use isonomic_ui_extra::shortcut_keys::ShortcutKeys;

fn find_hint() -> impl IntoElement {
    h_flex()
        .gap_2()
        .child("Find in project")
        .child(ShortcutKeys::new("find-hint", "mod-shift-f"))
}
```

## Examples

### One key

```rust
use isonomic_ui::component::h_flex;
use isonomic_ui::*;
use isonomic_ui_extra::shortcut_keys::ShortcutKeys;

fn close_hint() -> impl IntoElement {
    h_flex()
        .gap_1()
        .child("Press")
        .child(ShortcutKeys::new("close-key", "esc"))
        .child("to dismiss the dialog")
}
```

### Sequences and alternatives

A space separates the steps of a sequence, and `or` adds another shortcut
for the same command.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::shortcut_keys::ShortcutKeys;

fn go_to_inbox() -> impl IntoElement {
    ShortcutKeys::new("inbox", "g i")
}

fn save_all() -> impl IntoElement {
    ShortcutKeys::new("save-all", "mod-k s").or("mod-alt-s")
}
```

### Always for a Mac

Pick the platform yourself, for a screenshot, a Mac-only guide, or a
settings page that shows every platform's keys side by side.

```rust
use isonomic_ui::component::v_flex;
use isonomic_ui::*;
use isonomic_ui_extra::shortcut_keys::{KeyPlatform, ShortcutKeys};

fn send_on_each_platform() -> impl IntoElement {
    v_flex()
        .gap_1()
        .child(ShortcutKeys::new("send-mac", "mod-enter").platform(KeyPlatform::Mac))
        .child(ShortcutKeys::new("send-win", "mod-enter").platform(KeyPlatform::Windows))
        .child(ShortcutKeys::new("send-linux", "mod-enter").platform(KeyPlatform::Linux))
}
```

### Joined, as in a menu

`joined(true)` puts each step in a single cap, the way menus write it:
"⌘⇧P" on a Mac and "Ctrl Shift P" elsewhere. This is the default.
Use `joined(false)` to draw a separate cap for each key.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::shortcut_keys::ShortcutKeys;

fn palette_hint() -> impl IntoElement {
    ShortcutKeys::new("palette", "mod-shift-p").joined(true)
}
```

### Free text

For a key the shortcut form does not cover, the kit's `KeyHint` draws one cap
with any label and the word a screen reader should say.

```rust
use isonomic_ui::component::key_hint::KeyHint;
use isonomic_ui::*;

fn function_key() -> impl IntoElement {
    KeyHint::text("Fn", "Function")
}
```

## API Reference

### ShortcutKeys

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(impl Into<ElementId>, impl Into<SharedString>)` | none | One shortcut, such as `"mod-shift-p"` or `"g i"`. |
| `or` | `impl Into<SharedString>` | none | Adds another shortcut for the same thing, shown after "or". |
| `joined` | `bool` | `true` | One cap per step instead of one cap per key. |
| `platform` | `KeyPlatform` | `KeyPlatform::current()` | `Mac`, `Windows`, `Linux` or `Other`. |
| `Styled` methods | `StyleRefinement` | none | Applied to the row of caps. |

Named keys: `mod` (and `cmd`, ⌘ on a Mac, Ctrl elsewhere), `ctrl`, `alt` or
`option`, `shift`, `super` (Win on Windows, Super on Linux), `enter`, `esc`,
`backspace`, `delete`, `tab`, `space`, `up`, `down`, `left` and `right`. Any other
key is shown as written, in capitals.

### Helper functions

The same rules are public, for menus, tooltips or text of your own:

```rust
use isonomic_ui_extra::shortcut_keys::{
    KeyPlatform, joined_step, key_cap, parse_shortcut, spoken_shortcut,
};

fn describe(shortcut: &str) -> (String, String) {
    let platform = KeyPlatform::Mac;
    let first_cap = key_cap("alt", platform).0;
    let steps = parse_shortcut(shortcut);
    let menu_text = steps
        .iter()
        .map(|step| joined_step(step, platform))
        .collect::<Vec<_>>()
        .join(" ");
    (
        format!("{first_cap} {menu_text}"),
        spoken_shortcut(shortcut, platform),
    )
}
```

- `key_cap(key, platform)` gives a cap's label and its spoken word.
- `parse_shortcut` splits a shortcut into steps of keys.
- `joined_step` writes one step as a single label.
- `spoken_shortcut` writes the whole shortcut in words, such as
  "Command K, then P".

Source: [`shortcut_keys.rs`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/shortcut_keys.rs)

## Accessibility

- The row of caps is one label node, read in place as part of the text
  around it.
- Screen readers hear the keys spelled out, such as "Command Shift A", with
  "then" between the steps of a sequence and "or" between alternatives.
- The caps cannot be focused or pressed; your app handles the shortcut
  itself.

### Contrast

- The caps take their colours from the theme, so check the theme's
  contrast rather than each cap.

## Motion

- None: key caps never move.

## Responsive behavior

- Caps use the standard key hint with medium 12 px type, a 22 px
  minimum width, 22 px height and 6 px of padding on either side.
- A shortcut never wraps; the caps of a step stay on one line.
- Colours come from the theme, so light and dark follow the app.

## Notes

- Spell the platform modifier as `mod` instead of naming `cmd` or `ctrl`:
  each reader then gets the key found on their own keyboard.
- Order the caps as they are pressed, with any modifier ahead of the final
  key.
- Put shortcuts in menus, tooltips and help sheets, where readers expect to
  find them, and leave ordinary buttons without them.

## Related

- [KeyHint](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/key_hint.rs): the kit's single key cap, also able to show the binding of an action.
- [Tooltip](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/tooltip.rs): a small label for one control, with room for its shortcut.
- [Command palette](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/command_palette.rs): every action in one searchable list, with each one's shortcut.
- [Status badge](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/status_badge.rs): a small label for a state.

## Overview

Shortcut hints that follow the platform, Command on a Mac and Ctrl
elsewhere. The kit has two forms: `ShortcutKeys` for a whole shortcut
written in the neutral form, and the kit's `KeyHint` for one cap.

## Usage with your data

Keep your shortcuts as neutral strings in one table and render them
wherever they are needed. When a shortcut is bound to an action, `KeyHint`
can look the binding up for you.

```rust
use isonomic_ui::component::key_hint::KeyHint;
use isonomic_ui::component::{h_flex, v_flex};
use isonomic_ui::*;
use isonomic_ui_extra::shortcut_keys::ShortcutKeys;

const SHORTCUTS: [(&str, &str); 3] = [
    ("Open a file", "mod-o"),
    ("Toggle the sidebar", "mod-b"),
    ("Next tab", "ctrl-tab"),
];

fn help_sheet() -> impl IntoElement {
    v_flex()
        .gap_2()
        .children(SHORTCUTS.iter().enumerate().map(|(row, (what, keys))| {
            h_flex()
                .justify_between()
                .child(*what)
                .child(ShortcutKeys::new(("help-row", row), *keys))
        }))
}

fn bound_key(action: &dyn Action, window: &Window) -> Option<KeyHint> {
    KeyHint::binding_for_action(action, None, window)
}
```

## Props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `ShortcutKeys::new` | `(id, shortcut)` | none | Keys joined by `-`, steps separated by spaces. `mod`, `shift`, `alt`, `ctrl`, `enter`, `esc`, the arrows and letters are written per platform. |
| `ShortcutKeys::platform` | `KeyPlatform` | the build's platform | Whose way of writing keys to use. |
| `KeyHint::text` | `(label, spoken)` | none | One cap with any label and its spoken word. |
| `KeyHint::binding_for_action` | `(&dyn Action, Option<&str>, &Window)` | none | The cap for the key bound to an action, if there is one. |
