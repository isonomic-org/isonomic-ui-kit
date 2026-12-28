# isonomic-ui

Shared GPUI component library and design system for Isonomic apps.

## Layout

| Crate | Path | What it is |
|---|---|---|
| `isonomic-ui` | `crates/ui` | The one crate applications depend on. Re-exports GPUI and the layers below. |
| `isonomic-ui-base` | `crates/base` | Headless behavior: text editing, input methods, focus, overlays, virtual lists, accessibility. |
| `isonomic-ui-component` | `crates/component` | The styled components and the theme. |
| `isonomic-ui-extra` | `crates/extra` | Components for agent and assistant apps, built on the ones above. |
| `isonomic-ui-overlay` | `crates/overlay` | A panel that floats over other applications and never takes the keyboard. |
| `isonomic-ui-assets` | `crates/assets` | The IBM Carbon icon set and the IBM Plex typefaces. |
| `isonomic-ui-macros` | `crates/macros` | Procedural macros. |
| `isonomic-ui-gallery` | `crates/gallery` | Isonomic UI Playground, the desktop app with one story per component (binary `isonomic-ui-playground`). |
| `isonomic-ui-fps` | `crates/fps` | Performance HUD used by the gallery. |
| `isonomic-ui-docs` | `crates/docs` | Compiles the examples of the component pages in `docs/components`. |
| `isonomic-ui-automation-guard` | `crates/automation-guard` | Stops a build without debug assertions that turns on the automation port. |
| `isonomic-ui-style-check` | `crates/style-check` | The style check the kit and every app run over all their crates (binary `isonomic-style-check`). See [docs/style-check.md](docs/style-check.md). |

This is the only repository that names a GPUI version. Every other Isonomic
repository gets GPUI through `isonomic-ui`.

## Develop

```sh
script/bootstrap          # Linux system packages; a no-op on macOS
cargo run                 # Isonomic UI Playground
cargo test --workspace --features isonomic-ui-gallery/test-support
```

Render every story to `crates/gallery/target/screenshots/` in light and dark:

```sh
cargo test -p isonomic-ui-gallery --features test-support --test screenshots
```

Isonomic UI Playground shows documentation under a story's demo when `docs/components/`
holds a Markdown file for its panel: `<panel>.md`, with dashes or underscores
(`otp-input.md` or `otp_input.md` for the OTP input story). The files are
built into the gallery. Each document opens with the lines that add the
library to an app. A panel without a file shows its demo alone.

Every Rust example on the pages is compiled by the `isonomic-ui-docs` crate
(`crates/docs`), and its tests check the pages themselves:

```sh
cargo test -p isonomic-ui-docs
```

On macOS, `script/bundle-macos` builds Isonomic UI Playground in release mode
and wraps it in `target/release/Isonomic UI Playground.app` with its icon.
The icon is drawn in `crates/gallery/resources/app-icon.svg`; after changing
it, `script/app-icon` renders it at every size from 16 to 1024 pixels and
rebuilds `crates/gallery/resources/macos/AppIcon.icns`.

## Use it in an app

```toml
[dependencies]
isonomic-ui = { git = "https://github.com/isonomic-org/isonomic-ui-kit" }
# The components for agent and assistant apps, when the app uses them.
isonomic-ui-extra = { git = "https://github.com/isonomic-org/isonomic-ui-kit" }

# GPUI's macros look for the `isonomic-ui` crate through this copy of them,
# and this copy of GPUI wraps right-to-left paragraphs in reading order.
[patch.crates-io]
gpui-pre-macros = { git = "https://github.com/isonomic-org/isonomic-ui-kit" }
gpui-pre = { git = "https://github.com/isonomic-org/isonomic-ui-kit" }
```

Pin both patches to the same commit as the kit itself. Without the `gpui-pre`
patch an app still builds, with one copy of GPUI, but right-to-left
paragraphs longer than one row wrap in drawn order. Never depend on the copy
by path or git outside `[patch]`: that links two copies of GPUI. The patch
covers the default backend only: with the `gpui-fast` feature, right-to-left
paragraphs still wrap in drawn order.

With the patch in place, an app can also turn on the `bidi-direction`
feature of `isonomic-ui`. A paragraph given a direction with
`with_direction` is then shaped and wrapped in that direction, rather than
the one its first strong character implies, so `abc אבג` set right to left
starts at the right. The feature needs the patch: without it the build
fails. Pieces of paragraphs that hold inline images still take their
direction from their text. With `gpui-fast` the feature does nothing.

Or `cargo add isonomic-ui --git https://github.com/isonomic-org/isonomic-ui-kit`,
then add the patch by hand.

## Drive an app from a UI test

A check build turns on the `automation` feature of `isonomic-ui` and starts
the port on its window when a test runner asks for it:

```rust
use isonomic_ui::automation::{Automation, AutomationOptions};

if let Some(options) = AutomationOptions::from_env() {
    // ISONOMIC_UI_AUTOMATION_SOCKET names the socket.
    let port = Automation::start(window.into(), options, cx)?;
    // Keep `port` alive for as long as the window should answer.
}
```

The port listens on a Unix socket only its owner can reach and answers one
JSON line per request: `tree` (every control with its role, name, value,
state, bounds, actions and id path), `find`, `act` (click, double, right,
hover, press, release, drag_to, scroll, focus), `key`, `type`, `wait`
(present, absent, focused, value, idle), `shot`, `window` (size, theme,
scale, text size, reduced motion) and `log`. Input goes through the window's
own event dispatch, so no system permission is needed. Every call and its
answer are appended to `port.jsonl`. The protocol is documented on the
`isonomic_ui::automation` module.

Three calls are about the application rather than the window. `state`
answers facts the application declares by implementing `AppState` and
handing it to `AutomationOptions::state` (its route, the open dialog, what is
running). `clock` pins and moves `isonomic_ui::clock`, and `seed` fixes
`isonomic_ui::random`, so a view that reads the time or picks something at
random through them behaves the same on every run, without waiting.

A settings window takes ids for the controls it draws, so a test finds them
by id rather than by their wording: `Settings::search_id`,
`SettingPage::sidebar_id`, `SettingPage::tab_ids`, `SettingPage::back_id`
and `SettingItem::id` (the switch, checkbox, text field or menu of a
setting, or the row of a link).

The feature never compiles into a release build: it requires debug
assertions, so a check build uses a profile that keeps them on:

```toml
[profile.check]
inherits = "release"
debug-assertions = true
```

Every accessibility node of a library control carries its element id path
as its author id, the same string the port's `tree` writes, and
`crates/ui/tests/named_controls.rs` checks that every pressable and every
field in the library has an id, a role and a name.

## Design

See [docs/design-language.md](docs/design-language.md) and
[docs/brand.md](docs/brand.md). [docs/style-check.md](docs/style-check.md)
shows how an app checks that it uses the kit's roles and tokens.

## Scope

This library draws interfaces for native Rust applications. It does not run
scripts or host apps written in other languages: there is no script engine or
app runtime here, and none is planned. Apps from outside run as Views, which
the desktop hosts in its own sandbox. Keeping a runtime out keeps the library
small, keeps every app on one code path, and leaves sandboxing to the one
place that enforces it.

## Licence

Copyright 2026 Anud Inc. Isonomic UI is free software, licensed under the GNU
General Public License, version 3 or (at your option) any later version
(`GPL-3.0-or-later`). See [LICENSE](LICENSE). The code under `vendor/` keeps its
upstream Apache-2.0 licence.

## Third-party work

See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
