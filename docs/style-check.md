# The style check

The kit gives every app the same text roles, ink levels, surfaces, corner
radii and press states, so the apps read as one system. The style check finds
the places where an app (or the kit itself) writes a value out instead:

| Rule | Finds | Use instead |
|---|---|---|
| `fixed-colour` | `rgb(..)`, `rgba(..)`, `hsla(..)`, `black()`, `white()`, `opaque_grey(..)`, a `Hsla { .. }` literal | `cx.theme().<token>`, `look::ink::*` (strong, muted, subtle, faint, wash, hairline, tray), `look::data_palette(cx)` |
| `raw-text-size` | `.text_size(..)` other than the theme's font size, `.line_height(px(..))` | a `look::TextRole`: `text_body`, `text_label`, `text_caption`, `text_title`, `text_heading`, ... The finding names the role for the size it read |
| `raw-font-weight` | `.font_weight(FontWeight::..)` other than normal | the role that carries the weight: medium in `text_label` and `text_title`, semibold in the heading roles |
| `fixed-corner` | `.rounded(px(..))` and its sides, `.rounded_md()` and the other fixed steps, `.rounded_full()` | `cx.theme().radius`, `radius_lg`, `radius_tokens()`, `radius_2xl()`, `.rounded_full_style(cx)`. A corner inside another is the outer radius less the gap |
| `pointer-cursor` | `.cursor_pointer()`, `CursorStyle::PointingHand` | `.pressable(enabled)` with `.press_tint(cx)` |
| `press-cursor` | a press handler on a plain element in a function that sets no cursor | `.pressable(enabled)`, or a kit control that takes the press |
| `press-hover` | a plain element with the pointing hand and no hover or press state | `.press_tint(cx)`, or `.hover(..)` and `.active(..)` |
| `fixed-size` | spacing and sizes in pixels, `const X: Pixels = px(..)`; off unless enabled | `cx.theme().spacing_tokens()` for spacing on the scale; one place per size the app owns |

`isonomic-style-check --rules` prints the same list. Every finding names its
file and line and says what to use instead.

## What it reads

Every `.rs` file under the app's root: all crates, the binaries and
onboarding included. It leaves out what is not the app's interface:

- `target`, `vendor`, `node_modules`, `tests`, `benches`, `examples` and
  `fixtures` directories, and hidden ones;
- `tests.rs`, `*_tests.rs` and `build.rs` files;
- a file's trailing `#[cfg(test)] mod`, comments and the inside of strings.

Anything else an app wants left out, such as a story harness, goes in its
allow file with a reason.

The check reads text, not types, so it is coarse: a value hidden behind a
helper is found where the helper writes it, once. Remove the helper and its
callers take a role.

## The allow file

`kit-style.txt` at the app's root lists the known exceptions. Every line
says why after a `#`; a line without a reason is an error.

```text
skip crates/stories                            # story harnesses, not the app
allow fixed-colour crates/ui/src/logo.rs       # the maker mark keeps its own colours
allow * crates/ui/src/art/                     # illustrations
enable fixed-size                              # also report fixed sizes
disable pointer-cursor                         # checked by another test
```

A path is a file or a directory, from the app's root. `allow *` covers every
rule.

## The baseline

`kit-style-baseline.txt` holds the findings an app has not fixed yet, as
`<rule> <count> <path>` (`<path>::<function>` for the press rules). Only
findings beyond those counts fail, so an app takes the check on as it is
and only new findings stop a merge. Fixing one leaves the count higher than
needed; a note says to lower it, and `--strict` makes that an error too.

```sh
isonomic-style-check --write-baseline    # write today's findings
```

Write it once when the app adopts the check, then only lower it.

## Running it

The check is the `isonomic-ui-style-check` crate. It has no dependencies, so
it builds in seconds without GPUI. Take it at the kit commit the app builds
with (its `UI_REF`), so the rules move with the kit. `UI_REF` holds the
kit commit's full 40-character SHA, alone on its line; a short SHA, a branch
or a tag is refused.

### In a pull request

Add one job to the app's workflow:

```text
jobs:
  kit-style:
    uses: isonomic-org/isonomic-ui-kit/.github/workflows/style-check.yml@<kit commit>
    secrets: inherit
```

`<kit commit>` is the full 40-character SHA too. It checks the kit out at the
app's `UI_REF` (or the `kit-ref` input), reads
it with the `UI_DEPLOY_KEY` secret when the caller has one, builds the check
and runs it over the whole app. New findings show on their lines in the pull
request. An app whose root is not its repository's root sets the `path`
input (`with: { path: app }`); the check runs there and names files from the
repository's root (`--path-prefix`), so each finding lands on its line. The
`args` input passes more options, such as `--strict`.

### In `cargo test`

An app that builds the kit from a checkout beside it adds the crate as a
development dependency of one of its crates:

```toml
[dev-dependencies]
isonomic-ui-style-check = { path = "../../../isonomic-ui/crates/style-check" }
```

and a test that checks the whole repository with its allow file and
baseline:

```rust
#[test]
fn the_app_uses_the_kit_for_what_it_offers() {
    isonomic_ui_style_check::assert_clean(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
}
```

Point it at the repository's root, not the crate's, so no crate is left out.
An app that takes the kit from git names the crate the same way,
`{ git = "https://github.com/isonomic-org/isonomic-ui-kit", rev = "<kit commit>" }`.

### By hand

```sh
cargo run --manifest-path ../isonomic-ui/Cargo.toml -p isonomic-ui-style-check -- .
cargo install --git https://github.com/isonomic-org/isonomic-ui-kit --rev <kit commit> --locked isonomic-ui-style-check
isonomic-style-check . --counts            # findings by crate and rule
isonomic-style-check . --no-baseline       # every finding, with its fix
```

It exits 0 when nothing new is found, 1 when something is, and 2 when the
allow file or the baseline cannot be read (one that is not there reads as
empty).

`--write-baseline` with `--only`, or with a rule turned off, rewrites the
counts of the rules that ran and keeps the others as they were. `--only`
runs the rules it names even when the allow file turns one off.

## The kit runs it too

The kit checks itself with the same crate: `kit-style.txt` and
`kit-style-baseline.txt` at its root, and
`crates/style-check/tests/kit.rs`. The baseline holds the kit's own parts
that still write values out; it only goes down. The press rules run there
through `crates/ui/tests/cursor_rule.rs`, which keeps a reason for each
function it lets through.
