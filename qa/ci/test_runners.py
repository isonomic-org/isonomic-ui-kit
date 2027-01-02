# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later
"""Tests for qa/ci/runners.py: the machine list and the hosted-macOS guard."""
from __future__ import annotations

import io
import json
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import plan  # noqa: E402
import runners  # noqa: E402

MAC = {"name": "mac1", "os": "macos", "labels": ["self-hosted", "macOS", "mac1"]}


def scan(text: str) -> list[str]:
    with tempfile.TemporaryDirectory() as d:
        wf = Path(d) / "wf.yml"
        wf.write_text(text)
        return runners.problems([], [wf])


class StorySelection(unittest.TestCase):
    def test_nested_changes_select_the_owning_story_once(self):
        paths = ["crates/extra/src/deep_research_progress/render_sources.rs",
                 "crates/extra/src/agent_router.rs",
                 "crates/extra/src/deep_research_progress.rs",
                 "crates/extra/src/orb/geometry/agent/tools.rs",
                 "crates/extra/src/orb/geometry/tests.rs",
                 "crates/extra/src/deep_research_progress/notes.md"]
        self.assertEqual(plan.changed(paths), "deep-research-progress agent-router orb")

    def test_nested_files_respect_the_component_limit(self):
        paths = [f"crates/extra/src/card_{n}/render.rs" for n in range(plan.PR_LIMIT)]
        self.assertEqual(len(plan.changed(paths + paths).split()), plan.PR_LIMIT)
        with mock.patch("sys.stderr", new_callable=io.StringIO):
            self.assertEqual(plan.changed(paths + ["crates/extra/src/other/render.rs"]), "")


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

    def test_linux_first_pr_uses_only_the_hosted_shard(self):
        linux = {"name": "linux-x64", "os": "linux", "scales": "1 2",
                 "labels": ["self-hosted", "Linux", "X64", "isonomic-parity", "linux-x64"]}
        others = [dict(MAC, name="mac2-m1"), dict(MAC, name="mac-m4"),
                  {"name": "windows-x64", "os": "windows", "labels": ["self-hosted", "Windows"]}]
        with mock.patch.dict(os.environ, {"MACHINES": json.dumps([linux, *others])}):
            for args, expected in [(["--first"], []), ([], others)]:
                with mock.patch("sys.stdout", new_callable=io.StringIO) as output:
                    self.assertEqual(runners.main(["runners.py", "machines", *args]), 0)
                    self.assertEqual(json.loads(output.getvalue()), expected)
        self.assertEqual(plan.changed(["crates/extra/src/repo_map.rs",
                                       "crates/gallery/src/stories/extra/approval_stack.rs"]),
                         "repo-map approval-stack")

    def test_hosted_shard_covers_linux_x64(self):
        try:
            import yaml
        except ModuleNotFoundError:
            self.skipTest("the YAML module is not installed")
        jobs = yaml.safe_load((runners.REPO / ".github/workflows/component-qa.yml").read_text())["jobs"]
        linux = jobs["linux"]
        self.assertEqual(linux["runs-on"], "ubuntu-latest")
        self.assertTrue({"1", "2"} <= set(linux["env"]["QA_SCALES"].split()))
        checks = next(step for step in linux["steps"] if step.get("name") == "Run the checks")
        self.assertIn("needs.plan.outputs.slugs", checks["env"]["QA_SLUGS"])
        self.assertIn("steps.harness.outputs.harness", checks["env"]["QA_PARITY"])
        self.assertIn("Xvfb", checks["run"])
        self.assertIn("qa/ci/run.sh", checks["run"])

    def test_only_equivalent_linux_work_is_folded(self):
        linux = {"name": "linux-x64", "os": "linux", "labels": ["self-hosted", "Linux"]}
        other = [dict(linux, name="linux-arm64"), dict(linux, scales="1 2 3")]
        self.assertEqual(runners.additional_machines([MAC, linux], first=True), [MAC])
        self.assertEqual(runners.additional_machines([linux, *other]), other)
        self.assertEqual(runners.additional_machines([], first=True), [])
        self.assertTrue(runners.machine_problems([dict(linux, labels=["ubuntu-latest"])]))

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
