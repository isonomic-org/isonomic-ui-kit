# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later

"""Checks C12's part picking and verdicts without a window, so it runs
anywhere: python3 -m unittest qa/runner/driver/test_interaction.py"""
import sys
import unittest
from unittest.mock import Mock, patch
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import interaction as I  # noqa: E402


def node(role, name="", x=10, y=10, w=80, h=24, states=("enabled",), actions=()):
    return {"role": role, "name": name, "x": x, "y": y, "w": w, "h": h, "states": list(states),
            "actions": list(actions)}


class PickParts(unittest.TestCase):
    def test_null_nodes_and_null_coordinates_are_skipped(self):
        # A platform tree can hold nulls; they must not stop the check.
        nodes = [None, {"role": "push button", "name": "Save", "x": None, "y": 10, "w": 80, "h": 24,
                        "states": ["enabled"]}, node("push button", "Send", y=40)]
        names = [p["name"] for p in I.pick_parts(nodes, 960, 2400)]
        self.assertIn("Send", names)
        self.assertNotIn("Save", names)

    def test_roles_window_and_sampling(self):
        nodes = [node("push button", "Save"), node("label", "Hello", y=40),
                 node("push button", "Off screen", x=2000), node("check box", "Agree", y=80, states=()),
                 *[node("table cell", f"c{i}", y=200 + 30 * i) for i in range(10)]]
        parts = I.pick_parts(nodes, 960, 2400)
        names = [p["name"] for p in parts]
        self.assertIn("Save", names)
        self.assertNotIn("Hello", names)
        self.assertNotIn("Off screen", names)
        # A few cells stand for the whole grid.
        self.assertEqual(sum(1 for p in parts if p["kind"] == "grid"), I.PER_ROLE["grid"])
        agree = next(p for p in parts if p["name"] == "Agree")
        self.assertFalse(agree["disabled"], "a probe that reports no states says nothing about disabled")

    def test_disabled_needs_states_without_enabled(self):
        self.assertTrue(I.disabled(node("push button", states=("focusable",))))
        self.assertFalse(I.disabled(node("push button", states=("enabled", "focusable"))))


class Cursor(unittest.TestCase):
    def test_named_and_fingerprinted_readings(self):
        self.assertEqual(I.cursor_is("pointing_hand", "arrow", "pointing_hand"), "pass")
        self.assertEqual(I.cursor_is("arrow", "arrow", "pointing_hand"), "warn")
        self.assertEqual(I.cursor_is("ibeam", "arrow", "not_arrow"), "pass")
        # Linux without cursor names: the same fingerprint as the empty spot is the arrow.
        self.assertEqual(I.cursor_is("other:aa", "other:aa", "pointing_hand"), "warn")
        self.assertEqual(I.cursor_is("other:bb", "other:aa", "pointing_hand"), "pass")
        self.assertEqual(I.cursor_is("other:bb", "other:aa", "arrow"), "warn")
        self.assertEqual(I.cursor_is("unknown", "arrow", "pointing_hand"), "info")


class Judge(unittest.TestCase):
    def part(self, role, disabled=False):
        p = node(role, "X")
        return {**p, "kind": I.kind_of(role), "disabled": disabled}

    def test_button_with_every_state(self):
        v = I.judge_part(self.part("push button"), "pointing_hand", "arrow", 0.2, 0.3, 0.1)
        self.assertEqual({k: s for k, (s, _) in v.items()}, {"cursor": "pass", "hover": "pass", "pressed": "pass"})

    def test_button_press_same_as_hover_is_no_pressed_state(self):
        v = I.judge_part(self.part("push button"), "pointing_hand", "arrow", 0.2, 0.2, 0.0)
        self.assertEqual(v["pressed"][0], "warn")

    def test_dead_button_looks_disabled(self):
        v = I.judge_part(self.part("push button"), "arrow", "arrow", 0.0, 0.0, 0.0)
        self.assertEqual(v["cursor"][0], "warn")
        self.assertEqual(v["hover"][0], "warn")
        self.assertEqual(v["disabled"][0], "warn")

    def test_disabled_part_must_not_answer(self):
        v = I.judge_part(self.part("push button", disabled=True), "pointing_hand", "arrow", 0.2, 0.0, 0.0)
        self.assertEqual(list(v), ["disabled"])
        self.assertEqual(v["disabled"][0], "warn")
        ok = I.judge_part(self.part("push button", disabled=True), "arrow", "arrow", 0.0, 0.0, 0.0)
        self.assertEqual(ok["disabled"][0], "pass")

    def test_text_field_wants_the_text_cursor(self):
        v = I.judge_part(self.part("entry"), "pointing_hand", "arrow", 0.05, 0.1, 0.05)
        self.assertEqual(v["cursor"][0], "warn")

    def test_grid_cells_judged_only_when_selectable(self):
        cell = self.part("table cell")
        self.assertEqual(I.judge_part(cell, "arrow", "arrow", 0.0, 0.0, 0.0)["hover"][0], "info")
        sel = {**cell, "actions": ["click"]}
        self.assertEqual(I.judge_part(sel, "arrow", "arrow", 0.0, 0.0, 0.0)["hover"][0], "warn")


class Summary(unittest.TestCase):
    def test_every_facet_reported(self):
        rows = [{"name": "Save", "disabled": False,
                 "facets": {"hover": {"status": "pass", "note": ""}, "pressed": {"status": "warn", "note": "p"},
                            "cursor": {"status": "pass", "note": ""}}}]
        kb = {"tab_stops": 2, "no_visible_change": [], "reached_labels": ["Save"]}
        keys = [{"status": "pass", "note": ""}, {"status": "warn", "note": "Return on 'Save' changes nothing"}]
        res = I.summarise(rows, keys, kb, [{}])
        self.assertEqual(set(res["facets"]), set(I.FACETS))
        self.assertEqual(res["facets"]["disabled"]["status"], "n/a")
        self.assertEqual(res["facets"]["focus"]["status"], "pass")
        self.assertEqual(res["facets"]["keyboard"]["status"], "warn")
        self.assertEqual(res["status"], "warn")

    def test_activation_keys(self):
        self.assertEqual(I.activation_key("CheckBox"), "space")
        self.assertEqual(I.activation_key("Button"), "Return")
        self.assertEqual(I.activation_key("TextInput"), "type")
        self.assertEqual(I.activation_key("PasswordInput"), "type")
        self.assertEqual(I.activation_key("Slider"), "Right")
        self.assertIsNone(I.activation_key("GenericContainer"))


class KeyboardWalk(unittest.TestCase):
    def test_each_native_tab_follows_a_rendered_focus_change(self):
        app = Mock()
        app.alive.return_value = True
        pending = []
        position = -1

        def frame():
            nonlocal position
            self.assertLessEqual(len(pending), 1)
            if pending:
                command = pending.pop()
                position = -1 if command == "blur" else position + 1
            return True

        def key(name, **kwargs):
            if name == "Tab":
                pending.append(name)

        labels = ["Search", "Password", "Favorite website"]
        app.send.side_effect = pending.append
        app.ping.side_effect = frame
        app.key.side_effect = key

        def focused(_):
            self.assertFalse(pending)
            return {"label": labels[position], "role": "Button"}

        with patch.object(I, "screen_changed", return_value=True):
            rows = I.keyboard(app, focused, 3, labels)
        self.assertEqual([row["name"] for row in rows], labels)
        self.assertEqual([row["status"] for row in rows], ["pass"] * 3)

    def test_wrong_or_missing_focus_and_unchanged_screen_warn(self):
        app = Mock()
        first = {"label": "Search", "role": "Button"}
        with patch.object(I, "screen_changed", return_value=False):
            rows = I.keyboard(app, Mock(side_effect=[first, first, None]), 3,
                              ["Search", "Password", "Favorite website"])
        self.assertEqual([row["status"] for row in rows], ["warn"] * 3)
        self.assertIn("changes nothing", rows[0]["note"])
        self.assertIn("Password", rows[1]["note"])
        self.assertIn("Favorite website", rows[2]["note"])


class SameRole(unittest.TestCase):
    def test_push_button_and_button_are_one_role(self):
        self.assertTrue(I.same_role("push button", "button"))
        self.assertTrue(I.same_role("button", "push button"))
        self.assertTrue(I.same_role("Push Button", "button"))

    def test_other_roles_stay_apart(self):
        self.assertFalse(I.same_role("button", "toggle button"))
        self.assertFalse(I.same_role("column header", "button"))
        self.assertTrue(I.same_role("column header", "column header"))
        self.assertFalse(I.same_role(None, "button"))


if __name__ == "__main__":
    unittest.main()
