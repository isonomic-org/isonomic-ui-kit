#!/usr/bin/env python3
# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later
"""Pick what the component QA workflow tests.

  plan.py changed < paths                     slugs whose component, story or script changed
  plan.py shard --index I --of N              keep every N-th slug read from stdin, starting at I
  plan.py parity                              slugs on stdin that have a parity spec

`changed` prints one line, the slugs separated by spaces, or nothing when no
component changed. Shared code (the base crate, assets, the QA harness) is
left to the nightly run, so a pull request only pays for what it touched.
"""
from __future__ import annotations

import argparse
import os
import re
import sys
from pathlib import Path

QA = Path(__file__).resolve().parent.parent
SPECS = Path(os.environ.get("PARITY_SPECS") or QA / "parity/specs")
# A pull request that touches more than this many components is left to the nightly run.
PR_LIMIT = 24

RULES = [
    (re.compile(r"^crates/extra/src/([a-z0-9_]+)(?:/[a-z0-9_]+)*\.rs$"), lambda m: m[1].replace("_", "-")),
    (re.compile(r"^crates/gallery/src/stories/extra/([a-z0-9_]+)\.rs$"), lambda m: m[1].replace("_", "-")),
    (re.compile(r"^crates/component/src/([a-z0-9_]+)\.rs$"), lambda m: "base-" + m[1].replace("_", "-")),
    (re.compile(r"^qa/scripts/([a-z0-9-]+)\.yaml$"), lambda m: m[1]),
]
IGNORE = {"mod", "lib"}


def slugs_for(paths: list[str]) -> list[str]:
    out: list[str] = []
    for p in paths:
        for rx, f in RULES:
            m = rx.match(p)
            if m and m[1] not in IGNORE:
                s = f(m)
                if s not in out:
                    out.append(s)
    return out


def changed(paths: list[str]) -> str:
    slugs = slugs_for(paths)
    if len(slugs) > PR_LIMIT:
        print(f"{len(slugs)} components changed; leaving them to the nightly run", file=sys.stderr)
        return ""
    return " ".join(slugs)


def main() -> int:
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("changed", help="changed file paths on stdin, one per line")
    s = sub.add_parser("shard")
    s.add_argument("--index", type=int, required=True)
    s.add_argument("--of", type=int, required=True)
    sub.add_parser("parity")
    a = ap.parse_args()
    words = sys.stdin.read().split()
    if a.cmd == "changed":
        print(changed(words))
        return 0
    slugs = words
    if a.cmd == "shard":
        print(" ".join(slugs[a.index::a.of]))
    else:
        print(" ".join(x for x in slugs if (SPECS / f"{x}.yaml").exists()))
    return 0


if __name__ == "__main__":
    sys.exit(main())
