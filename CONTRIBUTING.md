# Contributing to Isonomic UI

See [README.md](README.md) for the layout and how to build, and
[docs/design-language.md](docs/design-language.md) for the design.

- This repository holds the library, its tests and the documents a user of
  the library needs. `crates/ui/tests/public_tree.rs` lists the documents
  `docs/` may hold and fails on anything else.
- Branch from main and open a pull request with one topic. Required checks: "rust / fmt, clippy, test (ubuntu-latest)" and "rust / file sizes and names". The same check also runs on macOS and Windows on every pull request.
- Never commit secrets, keys or tokens. Report a security problem as `SECURITY.md` describes.
- This repository is licensed GPL-3.0-or-later. Keep `LICENSE` unmodified, keep `license = "GPL-3.0-or-later"` in every `Cargo.toml`, and start every new source file with `Copyright 2026 Anud Inc.` and `SPDX-License-Identifier: GPL-3.0-or-later`. Keep existing copyright and licence notices. The code under `vendor/` keeps its upstream Apache-2.0 licence and headers: do not change them.
