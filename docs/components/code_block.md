# Code block

A panel for code that people read and copy. Its header names the file or
the language and holds a copy button; the body keeps exact spacing, can
number and mark lines, scrolls long lines sideways inside the panel, and is
colored by the kit's syntax highlighter.

## Keyboard

Tab reaches the code after the header controls when some of it is out of view.
Left and Right scroll long unwrapped lines. Up and Down move one line at a time.
Page Up and Page Down move a page, and Home and End jump to the top and bottom.
When the whole snippet fits, Tab moves straight to the next control.

## When to use

- Code someone is going to copy: a terminal command, a configuration file,
  an example call, a snippet an assistant wrote
- Tool input and output, logs or structured payloads whose spacing has to
  stay exactly as it is
- Drawing attention to a few lines: `highlight_lines` marks them and
  `line_numbers` gives readers something to point at

## When not to use

- One name or value inside a sentence: use inline code, or a [`KeyHint`] chip
  for a shortcut
- A secret that is copied once, such as an access key: a read-only input
  with a copy button suits it better
- Two versions of the same code side by side: use [`InlineDiffReview`]
- A whole tool call with arguments and result: use [`ToolCallCard`]

[`KeyHint`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/key_hint.rs
[`InlineDiffReview`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/inline_diff_review.rs
[`ToolCallCard`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/tool_call_card.rs

## Usage

```rust
use isonomic_ui::*;
use isonomic_ui_extra::code_block::CodeBlock;

const SETTINGS: &str = r#"[server]
host = "0.0.0.0"
port = 8080

[limits]
# Refuse uploads above this size
max_upload_mb = 25
requests_per_minute = 600
"#;

fn server_settings() -> impl IntoElement {
    CodeBlock::new("server-settings", SETTINGS)
        .language("toml")
        .filename("config/server.toml")
        .line_numbers(true)
        .highlight_lines([6, 7])
}
```

## Examples

### A one-line command

```rust
use isonomic_ui::*;
use isonomic_ui_extra::code_block::CodeBlock;

fn run_command() -> impl IntoElement {
    CodeBlock::new("run", "cargo run --release -- --port 8080").language("bash")
}
```

### A long result that scrolls inside

Past `max_height` the code scrolls within the block. `on_copy` receives the
copied text, which is handy for a confirmation toast.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::code_block::CodeBlock;

fn query_result(body: SharedString) -> impl IntoElement {
    CodeBlock::new("query-result", body)
        .language("json")
        .filename("Response")
        .max_height(px(320.))
        .on_copy(|text, _window, _cx| {
            println!("copied {} characters", text.len());
        })
}
```

## API reference

### CodeBlock

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `CodeBlock::new` | `(impl Into<ElementId>, impl Into<SharedString>)` | none | The block and its code. Copy hands over the text untouched, and a single final newline is not drawn as a blank line. |
| `language` | `impl Into<SharedString>` | none | `"rust"`, `"json"`, `"toml"`, `"bash"` and so on. Colors the code when the application has enabled a grammar for it, otherwise it is plain text. Names the header when there is no file name. |
| `filename` | `impl Into<SharedString>` | none | Shown in the header in place of the language; a long name is cut off with an ellipsis. |
| `language_tag` | `bool` | `false` | Shows the language as a small tag beside the file name. |
| `line_numbers` | `bool` | `false` | Numbers every line; the numbers stay put while long lines scroll sideways. |
| `highlight_lines` | `IntoIterator<Item = usize>` | none | Lines to mark, counted from 1, with a light tint and a thin edge. |
| `wrap` | `bool` | `false` | Wraps long lines instead of scrolling them sideways. |
| `max_height` | `impl Into<Pixels>` | none | Beyond this height the code scrolls inside the block. |
| `copyable` | `bool` | `true` | The copy button. Without it, and with no file name or language, the block has no header. |
| `on_copy` | `Fn(SharedString, &mut Window, &mut App)` | none | Runs after the code was copied. |
| `Styled` methods | `w`, `max_w`, ... | none | Size and place the block. |

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves to the header buttons in turn |
| `Enter` or `Space` | Presses the focused button: copies the code, flips wrapping, or folds and unfolds |

## Accessibility

- The block is a group; the header names it by file or language
- The copy button names the file or language, such as "Copy code from
  src/retry.rs" or "Copy code from Bash". An untitled block uses "Copy code".
  The tooltip stays "Copy code".
- The wrap toggle and the fold row say what they will do when pressed

## Motion

- After a copy the copy icon turns into a check for a moment, then turns
  back

## Responsive behavior

- Keeps to the width of its parent: long lines scroll within the panel, or
  wrap with `wrap(true)`, instead of pushing the layout wider
- Light and dark follow the active theme, and so do the code colors

## Performance

- Coloring comes from the kit's shared syntax highlighter and is worked out
  for the lines of the block only
- A few hundred lines draw at once; for very long files set `max_height`
  or `fold_after`

## Related

- [`ToolCallCard`]: one tool call, folding open to its arguments and result
- [`InlineDiffReview`]: suggested edits shown inline, accepted or rejected
  one by one
- [`ChatThread`]: a conversation whose answers can hold code blocks

[`ChatThread`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/chat_thread.rs

## Overview

Code inside an answer: a file name, the language, line numbers, a wrap
toggle in the header, copy, and folding for long snippets. The plain block
and these extras are one component; each extra is a builder method.

## Usage with your data

Render each code part of an answer with its own language and file name,
fold long ones to their first lines, and record copies.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::code_block::CodeBlock;

struct Snippet {
    text: SharedString,
    lang: SharedString,
    file: Option<SharedString>,
}

fn answer_snippet(ix: usize, snippet: &Snippet) -> impl IntoElement {
    let block = CodeBlock::new(("answer-code", ix), snippet.text.clone())
        .language(snippet.lang.clone())
        .line_numbers(true)
        .wrap_toggle(true)
        .fold_after(16)
        .on_copy(|_, _window, _cx| println!("snippet copied"));
    match &snippet.file {
        Some(file) => block.filename(file.clone()).language_tag(true),
        None => block,
    }
}
```

## Props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `fold_after` | `usize` | off | Shows only the first lines of a longer snippet, with a "Show all" row under them. Snippets that would hide fewer than three lines are left whole. |
| `default_expanded` | `bool` | `false` | Starts a foldable snippet unfolded. |
| `on_expand_change` | `Fn(bool, &mut Window, &mut App)` | none | Runs when the reader folds or unfolds, with whether it is now open. |
| `line_numbers` | `bool` | `false` | Numbers in a gutter that stays put. |
| `wrap_toggle` | `bool` | `false` | Puts a wrap switch in the header; it starts from `wrap`. |
| `on_wrap_change` | `Fn(bool, &mut Window, &mut App)` | none | Runs when the reader flips wrapping. |
| `on_copy` | `Fn(SharedString, &mut Window, &mut App)` | none | Runs after the code is on the clipboard. |

The code, language, file name and marked lines are plain builder calls:

```rust
use isonomic_ui::*;
use isonomic_ui_extra::code_block::CodeBlock;

fn marked_script() -> impl IntoElement {
    CodeBlock::new("backup-script", "set -e\ntar czf backup.tgz data\necho done\n")
        .language("bash")
        .filename("backup.sh")
        .highlight_lines([2])
}
```
