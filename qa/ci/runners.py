#!/usr/bin/env python3
# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later
"""The machines the component QA workflow runs on, and a guard on them.

  runners.py machines [--first]     additional self-hosted jobs as a JSON list: the
                                    repository variable QA_RUNNERS (env MACHINES)
                                    if set, else the machines in machines.json
                                    marked "registered": true (none by default)
  runners.py check                  fail if a QA workflow would use GitHub's macOS
                                    machines, or a listed machine is not self-hosted

Every macOS job runs on the project's own cloud Mac runners, which cost no
Actions minutes. Linux and Windows run on GitHub's machines (free for a
public repository). The hosted Linux shards also cover the linux-x64 entry
at scales 1 and 2. Other configured machines keep their own jobs.

The guard reads every line of the QA workflows that is not a comment, so a
hosted macOS label is caught wherever it is: in runs-on, in a matrix value,
in an include entry or inside an expression such as
${{ inputs.mac && 'macos-14' || 'ubuntu-latest' }}.

A line whose comment says "hosted-mac: allowed" is let through. Use it only
for a job that needs a machine nobody else uses, such as the overlay check
in qa.yml, which a public repository runs for free.
"""
from __future__ import annotations

import json
import os
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parent.parent
WORKFLOWS = [REPO / ".github/workflows/component-qa.yml", REPO / ".github/workflows/qa.yml"]
# GitHub's macOS images: macos-latest, macos-14, macos-15-xlarge, macos-13-large...
# The self-hosted label "macOS" has no suffix and does not match.
HOSTED_MAC = re.compile(r"(?<![\w-])macos-(?:latest|\d+)(?:[\w.-]*)", re.I)
ALLOWED = "hosted-mac: allowed"


def machines() -> list[dict]:
    """QA_RUNNERS when set (even to []), else the registered machines.json entries.

    A job for a machine that is not registered waits in the queue until it
    times out, so an entry only counts once it is marked registered.
    """
    raw = (os.environ.get("MACHINES") or "").strip()
    if raw:
        return json.loads(raw)
    listed = json.loads((HERE / "machines.json").read_text())
    return [m for m in listed if m.get("registered") is True]


def additional_machines(listed: list[dict], *, first: bool = False) -> list[dict]:
    """Select the PR slot before folding duplicate work into the Ubuntu shards."""
    selected = listed[:1] if first else listed
    return [
        machine for machine in selected
        if not (
            machine.get("os") == "linux"
            and machine.get("name") == "linux-x64"
            and set(str(machine.get("scales") or "1").split()) <= {"1", "2"}
        )
    ]


def strip_comment(line: str) -> str:
    """The line without a YAML comment: a # at the start or after a space,
    outside quotes."""
    quote = None
    for i, ch in enumerate(line):
        if quote:
            if ch == quote:
                quote = None
        elif ch in "'\"":
            quote = ch
        elif ch == "#" and (i == 0 or line[i - 1].isspace()):
            return line[:i]
    return line


def hosted_mac_lines(text: str) -> list[tuple[int, str]]:
    """(line number, label) for every hosted macOS label outside comments,
    except on a line whose comment says it is allowed."""
    out = []
    for n, line in enumerate(text.splitlines(), 1):
        code = strip_comment(line)
        if ALLOWED in line[len(code):]:
            continue
        for m in HOSTED_MAC.finditer(code):
            out.append((n, m.group(0)))
    return out


def machine_problems(listed: list[dict]) -> list[str]:
    out = []
    for m in listed:
        labels = m.get("labels") or []
        if "self-hosted" not in labels:
            out.append(f"machine {m.get('name')!r} is not self-hosted: {labels}")
        hosted = [label for label in labels if HOSTED_MAC.fullmatch(str(label))]
        if hosted:
            out.append(f"machine {m.get('name')!r} carries GitHub's macOS label {hosted[0]!r}")
        if not m.get("name") or m.get("os") not in ("macos", "linux", "windows"):
            out.append(f"machine {m!r} needs a name and an os of macos, linux or windows")
    return out


def problems(listed: list[dict], workflows: list[Path] = WORKFLOWS) -> list[str]:
    out = machine_problems(listed)
    for wf in workflows:
        if not wf.exists():
            continue
        name = wf.relative_to(REPO) if wf.is_relative_to(REPO) else wf
        for n, label in hosted_mac_lines(wf.read_text()):
            out.append(f"{name}:{n} uses GitHub's macOS machines ({label}); use the project's Mac runners")
    return out


def main(argv: list[str]) -> int:
    cmd = argv[1] if len(argv) > 1 else ""
    listed = machines()
    if cmd == "machines":
        print(json.dumps(additional_machines(listed, first="--first" in argv)))
        return 0
    if cmd == "check":
        # Every machines.json entry is checked too, registered or not.
        catalogue = json.loads((HERE / "machines.json").read_text())
        bad = list(dict.fromkeys(problems(listed) + machine_problems(catalogue)))
        for b in bad:
            print("::error::" + b)
        if not bad:
            print(f"{len(listed)} self-hosted machine(s) configured; no QA job uses GitHub's macOS machines")
        return 1 if bad else 0
    print(__doc__, file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
