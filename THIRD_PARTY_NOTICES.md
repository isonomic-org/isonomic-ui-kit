# Third-party notices

Isonomic UI includes or is derived from the work below. Keep this file with
any copy of the source, and ship its contents with any application built on it.

## GPUI Kit

Portions of `crates/base`, `crates/component`, `crates/macros`, `crates/assets`,
`crates/ui`, `crates/gallery` and `crates/fps` are derived from GPUI Kit.

Copyright 2024 - 2026 Longbridge. Licensed under the Apache License,
Version 2.0. The files have been modified by Isonomic.

License text: [LICENSES/Apache-2.0.txt](LICENSES/Apache-2.0.txt)

## IBM Carbon icons

The icons in `crates/assets/assets/icons` are from IBM Carbon (`@carbon/icons`).

Copyright IBM Corp. Licensed under the Apache License, Version 2.0.

License text: [LICENSES/Apache-2.0.txt](LICENSES/Apache-2.0.txt)

## IBM Plex

The fonts in `crates/assets/fonts` are IBM Plex Sans (including Light),
IBM Plex Mono and IBM Plex Serif, unmodified.

Copyright © 2017 IBM Corp. with Reserved Font Name "Plex". Licensed under the
SIL Open Font License, Version 1.1.

License text: [LICENSES/OFL-1.1-IBM-Plex.txt](LICENSES/OFL-1.1-IBM-Plex.txt)

## Tailwind CSS colour palette

The colour scales in `crates/component/src/theme/default-colors.json` are the
Tailwind CSS palette.

Copyright (c) Tailwind Labs, Inc. Licensed under the MIT License.

License text: [LICENSES/MIT-Tailwind-CSS.txt](LICENSES/MIT-Tailwind-CSS.txt)

## GPUI

`vendor/gpui-pre-macros` is a copy of GPUI's macro crate with one change: it
looks for the `isonomic-ui` umbrella crate.

`vendor/gpui-pre` is a copy of GPUI with these changes: a line holding
right-to-left text is wrapped in reading order and each row put in drawn order
by itself (`src/text_system/bidi_wrap.rs`, called from
`src/text_system/line_layout.rs`, which also reads a row's first byte from its
glyphs rather than from the glyph drawn first), and `src/text_system/line.rs`
looks up the style run of each glyph rather than stepping through the runs in
drawn order. Each shaped line is listed from the left, whichever way the
platform shaper lists it. A host can also give a text the direction it is shaped and wrapped
in (`StyledText::with_base_direction`,
`TextSystem::shape_text_in_direction`). Its examples, tests and benches are
left out.

On Linux, Anud Inc. modified `src/window.rs` and `src/window/a11y.rs` and
added `src/window/a11y/atspi.rs` to expose named labels without an explicit
value to the platform accessibility service.

Copyright Zed Industries, Inc. Licensed under the Apache License, Version 2.0.

License text: [vendor/gpui-pre-macros/LICENSE-APACHE](vendor/gpui-pre-macros/LICENSE-APACHE),
[vendor/gpui-pre/LICENSE-APACHE](vendor/gpui-pre/LICENSE-APACHE)

## Recorded reference outputs

`fixtures/reference/fuzzy-match/cases.jsonl` holds outputs recorded from
the `fuzzy` package, version 0.1.3, for inputs of our own; no source or
test suite of it is included. The recorder is in `tools/reference-recorder`.

Copyright (c) 2012 Matt York. Licensed under the MIT License.

License text: [LICENSES/MIT-fuzzy.txt](LICENSES/MIT-fuzzy.txt)
