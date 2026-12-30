# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later

"""Checks uia_probe's tree walk against fake UI Automation elements, so it runs
on any platform: python3 -m unittest qa/runner/probe/test_uia_probe.py"""
import sys
import unittest
from pathlib import Path
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent))
import uia_probe  # noqa: E402


class El:
    def __init__(self, ctype, box, name="", children=(), toggle=None, invoke=False, focused=False, ident=""):
        self.ControlTypeName = ctype
        self.BoundingRectangle = SimpleNamespace(left=box[0], top=box[1], right=box[0] + box[2], bottom=box[1] + box[3])
        self.Name, self.AutomationId, self.HelpText = name, ident, ""
        self.HasKeyboardFocus, self.IsEnabled = focused, True
        self.IsKeyboardFocusable = ctype not in ("TextControl", "PaneControl", "WindowControl")
        self.kids, self.toggle, self.invoke = list(children), toggle, invoke

    def GetChildren(self):  # noqa: N802 (the library's name)
        return self.kids

    def GetInvokePattern(self):  # noqa: N802
        return SimpleNamespace() if self.invoke else None

    def GetTogglePattern(self):  # noqa: N802
        return None if self.toggle is None else SimpleNamespace(ToggleState=self.toggle)

    def GetExpandCollapsePattern(self):  # noqa: N802
        return None

    def GetSelectionItemPattern(self):  # noqa: N802
        return None


class TreeWalk(unittest.TestCase):
    def test_roles_boxes_and_states(self):
        button = El("ButtonControl", (148, 248, 80, 32), "Send", invoke=True, focused=True, ident="send")
        check = El("CheckBoxControl", (148, 300, 20, 20), "Agree", toggle=1)
        label = El("TextControl", (148, 340, 60, 16), "Hello")
        win = El("WindowControl", (100, 200, 800, 600), "", children=[button, check, label])
        # Client area at (100, 200) on a 2x screen: boxes stay in device pixels.
        out: list = []
        uia_probe.walk(win, 0, {"x": 100, "y": 200, "scale": 2.0}, out)
        by = {n["name"]: n for n in out}
        self.assertEqual(out[0]["role"], "frame")
        self.assertEqual(by["Send"]["role"], "push button")
        self.assertEqual((by["Send"]["x"], by["Send"]["y"], by["Send"]["w"], by["Send"]["h"]), (48, 48, 80, 32))
        self.assertIn("focused", by["Send"]["states"])
        self.assertIn("click", by["Send"]["actions"])
        self.assertEqual(by["Send"]["id"], "send")
        self.assertEqual(by["Agree"]["role"], "check box")
        self.assertIn("checked", by["Agree"]["states"])
        self.assertEqual(by["Hello"]["role"], "label")
        self.assertNotIn("focusable", by["Hello"]["states"])


if __name__ == "__main__":
    unittest.main()
