# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later
"""Tests for qa/ci/runners.py: the machine list and the hosted-macOS guard."""
from __future__ import annotations

import json
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import runners  # noqa: E402

MAC = {"name": "mac1", "os": "macos", "labels": ["self-hosted", "macOS", "mac1"]}


def scan(text: str) -> list[str]:
    with tempfile.TemporaryDirectory() as d:
        wf = Path(d) / "wf.yml"
        wf.write_text(text)
        return runners.problems([], [wf])


class Machines(unittest.TestCase):
    def test_unset_lists_only_registered_machines(self):
        with mock.patch.dict(os.environ, {"MACHINES": ""}):
            listed = runners.machines()
        catalogue = json.loads((runners.HERE / "machines.json").read_text())
        self.assertEqual(listed, [m for m in catalogue if m.get("registered") is True])
        self.assertTrue(all(m.get("registered") is True for m in listed))

    def test_unset_with_nothing_registered_is_empty(self):
        catalogue = [dict(MAC, registered=False), dict(MAC, name="mac2")]
        with mock.patch.dict(os.environ, {"MACHINES": ""}), \
                mock.patch.object(Path, "read_text", return_value=json.dumps(catalogue)):
            self.assertEqual(runners.machines(), [])

    def test_unset_keeps_registered_entries(self):
        catalogue = [dict(MAC, registered=True), dict(MAC, name="mac2", registered=False)]
        with mock.patch.dict(os.environ, {"MACHINES": ""}), \
                mock.patch.object(Path, "read_text", return_value=json.dumps(catalogue)):
            self.assertEqual([m["name"] for m in runners.machines()], ["mac1"])

    def test_variable_wins_and_empty_list_means_none(self):
        with mock.patch.dict(os.environ, {"MACHINES": json.dumps([MAC])}):
            self.assertEqual(runners.machines(), [MAC])
        with mock.patch.dict(os.environ, {"MACHINES": "[]"}):
            self.assertEqual(runners.machines(), [])

    def test_machine_must_be_self_hosted_and_not_hosted_mac(self):
        self.assertEqual(runners.machine_problems([MAC]), [])
        bad = runners.machine_problems([{"name": "x", "os": "macos", "labels": ["macos-14"]}])
        self.assertEqual(len(bad), 2)


class Guard(unittest.TestCase):
    def test_plain_runs_on(self):
        self.assertTrue(scan("jobs:\n  a:\n    runs-on: macos-latest\n"))
        self.assertTrue(scan("    runs-on: [macos-14]\n"))
        self.assertTrue(scan("    runs-on:\n      - macos-15-xlarge\n"))

    def test_matrix_values(self):
        self.assertTrue(scan("    strategy:\n      matrix:\n        os: [ubuntu-latest, macos-13]\n"
                             "    runs-on: ${{ matrix.os }}\n"))
        self.assertTrue(scan("        include:\n          - os: 'macos-latest'\n"))
        self.assertTrue(scan("        os:\n          - ubuntu-latest\n          - \"macos-14-large\"\n"))

    def test_expressions(self):
        self.assertTrue(scan("    runs-on: ${{ inputs.mac && 'macos-14' || 'ubuntu-latest' }}\n"))
        self.assertTrue(scan("    runs-on: ${{ fromJSON('[\"macos-latest\"]') }}\n"))
        self.assertTrue(scan("  RUNNER: ${{ vars.MAC || 'macos-latest' }}\n"))

    def test_allowed_line_is_let_through(self):
        self.assertFalse(scan("    runs-on: macos-15 # hosted-mac: allowed\n"))
        self.assertTrue(scan("    runs-on: macos-15 # hosted-mac: not allowed\n"))
        self.assertTrue(scan("    runs-on: macos-15\n    # hosted-mac: allowed\n"))
        self.assertTrue(scan("    runs-on: 'macos-15 hosted-mac: allowed'\n"))

    def test_line_is_reported(self):
        bad = scan("a: 1\n    runs-on: macos-latest\n")
        self.assertEqual(len(bad), 1)
        self.assertIn(":2 ", bad[0])
        self.assertIn("macos-latest", bad[0])

    def test_self_hosted_and_comments_pass(self):
        self.assertEqual(scan("    runs-on: [self-hosted, macOS, isonomic-parity]\n"
                              "    runs-on: ${{ matrix.machine.labels }}\n"
                              "# never use macos-latest here\n"
                              "    runs-on: ubuntu-latest  # not macos-14\n"
                              "    if: runner.os == 'macOS'\n"), [])

    def test_hash_inside_quotes_is_not_a_comment(self):
        self.assertTrue(scan("    run: echo '# x' macos-latest\n"))

    def test_repository_workflows_pass(self):
        self.assertEqual(runners.problems([]), [])


if __name__ == "__main__":
    unittest.main()
