# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later

"""Checks C12's part picking and verdicts without a window, so it runs
anywhere: python3 -m unittest qa/runner/driver/test_interaction.py"""
import json
import sys
from itertools import repeat
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, call, patch
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import interaction as I  # noqa: E402


def node(role, name="", x=10, y=10, w=80, h=24, states=("enabled",), actions=()):
    return {"role": role, "name": name, "x": x, "y": y, "w": w, "h": h, "states": list(states),
            "actions": list(actions)}


class GallerySampling(unittest.TestCase):
    def test_native_gallery_sends_modified_return_as_enter(self):
        import qa_driver as driver
        app = Mock()
        with patch.object(driver, "NATIVE", True):
            driver.App.key(app, "Return", "ctrl+Return", "shift+Tab")
        self.assertEqual(app.send.call_args_list,
                         [call("key enter"), call("key ctrl-enter"), call("key shift-tab")])

    def test_router_snapshot_is_scoped_to_interaction_children(self):
        import qa_driver as driver

        key = "ISONOMIC_UI_ROUTER_SNAPSHOT"
        with TemporaryDirectory() as out, patch.dict(driver.os.environ, {key: "inherited"}), \
                patch.object(driver, "story_name", side_effect=lambda slug: slug), \
                patch.object(driver.subprocess, "Popen") as launch:
            launch.return_value.poll.return_value = 0
            for slug, sample, expected in [("agent-router", True, "1"), ("agent-router", False, None),
                                           ("button", True, None)]:
                with self.subTest(slug=slug, sample=sample):
                    app = driver.App(slug, "light", 960, Path(out), interaction_sample=sample)
                    app.close()
                    self.assertEqual(launch.call_args.kwargs["env"].get(key), expected)
                    self.assertEqual(driver.os.environ[key], "inherited")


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


class Viewport(unittest.TestCase):
    def setUp(self):
        try:
            from PIL import Image
        except ImportError:
            self.skipTest("image checks require Pillow")
        self.blank = Image.new("RGB", (960, 600), "white")
        self.peer = node("button", "Invite", 41, 345, 57, 28)
        self.target = node("button", "Export", 41, 483, 62, 28)
        self.parts = I.pick_parts([self.peer, self.target], 960, 600)
        self.before = self.blank.copy()
        from PIL import ImageDraw
        ImageDraw.Draw(self.before).rectangle((41, 345, 97, 372), outline="blue")

    def walk_samples(self, samples, evidence="outline", stops=2, frames=None):
        import qa_driver as driver
        app = Mock()
        app.tree.return_value = [{"frame": {"tab_stop_count": stops}}]
        app.atspi.return_value = [self.peer, self.target]
        app.grab.return_value = self.blank
        app.grab.side_effect = frames
        app.settle.return_value = True
        if isinstance(evidence, str):
            evidence = repeat(evidence)
        with patch.object(driver, "focused", side_effect=samples), \
                patch.object(driver, "focus_evidence", side_effect=evidence):
            return driver.keyboard_walk(app)

    def test_reused_key_keeps_each_stop_and_reverse_sample(self):
        invite = {"key": 7, "element_id": "invite", "label": "Invite"}
        export = {"key": 7, "element_id": "export", "label": "Export"}
        result = self.walk_samples([invite, export, invite, export, invite])
        self.assertEqual(result["sequence"], ["invite", "export"] * 2)
        self.assertEqual(result["reached"], ["invite", "export"])
        self.assertEqual(result["reached_labels"], ["Invite", "Export"])
        self.assertEqual(result["shift_tab_back"], "invite")
        self.assertTrue(result["wraps"])
        self.assertEqual(result["status"], "pass")

    def test_reused_key_alone_cannot_prove_wrap_or_visible_focus(self):
        invite = {"key": 7, "element_id": "invite", "label": "Invite"}
        export = {"key": 7, "element_id": "export", "label": "Export"}
        other = dict(invite, key=8)
        # Export shares the key and the other Invite shares the local ID.
        # Neither outline belongs to the first Invite.
        evidence = ["no change", "outline", "outline", "outline"]
        result = self.walk_samples([invite, export, other, export, other], evidence=evidence)
        self.assertEqual(result["focus_evidence"], evidence)
        self.assertFalse(result["wraps"])
        self.assertEqual(result["no_visible_change"], ["invite"])
        self.assertEqual(result["status"], "warn")

    def test_stationary_stop_still_reports_a_trap(self):
        invite = {"key": 7, "element_id": "invite", "label": "Invite"}
        result = self.walk_samples([invite] * 5, evidence="no change")
        self.assertFalse(result["wraps"])
        self.assertIn("Tab stops moving at invite", result["note"])
        self.assertIn("Shift+Tab does not move focus back", result["note"])
        self.assertEqual(result["status"], "warn")

    def test_repeating_first_target_before_leaving_is_not_a_wrap(self):
        invite = {"key": 7, "element_id": "invite", "label": "Invite"}
        export = {"key": 7, "element_id": "export", "label": "Export"}
        result = self.walk_samples([invite, invite, export, export, invite])
        self.assertFalse(result["wraps"])

    def test_stationary_reverse_warns_after_successful_forward_cycle(self):
        invite = {"key": 7, "element_id": "invite", "label": "Invite"}
        export = {"key": 7, "element_id": "export", "label": "Export"}
        result = self.walk_samples([invite, export, invite, export, export])
        self.assertTrue(result["wraps"])
        self.assertEqual(result["shift_tab_back"], "export")
        self.assertIn("Shift+Tab does not move focus back", result["note"])
        self.assertEqual(result["status"], "warn")

    def test_shift_tab_must_reach_the_previous_control(self):
        invite = {"key": 7, "element_id": "invite", "label": "Invite"}
        export = {"key": 8, "element_id": "export", "label": "Export"}
        for wrong in (None, dict(invite, key=9), dict(export, key=7)):
            with self.subTest(wrong=wrong):
                result = self.walk_samples([invite, export, invite, export, wrong])
                self.assertEqual(result["status"], "warn")
                self.assertIn("Shift+Tab", result["note"])

    def test_missing_focus_after_wrap_does_not_pass_the_walk(self):
        invite = {"key": 7, "element_id": "invite", "label": "Invite"}
        export = {"key": 8, "element_id": "export", "label": "Export"}
        result = self.walk_samples([invite, export, invite, None])
        self.assertEqual(result["status"], "warn")
        self.assertIn("focus", result["note"])

    def test_change_checks_require_both_screenshots(self):
        import qa_driver as driver
        for expected in (False, True):
            for before, after in ((None, None), (None, self.blank), (self.blank, None)):
                ok, note = driver.check(None, {"changed": expected}, before, after)
                self.assertFalse(ok)
                self.assertIn("screenshot", note)
        for after in (self.blank.copy(), self.before):
            changed = after is self.before
            self.assertEqual(driver.check(None, {"changed": changed}, self.blank, after), (True, ""))
        smaller = self.blank.crop((0, 0, 80, 80))
        self.assertFalse(driver.check(None, {"changed": False}, self.blank, smaller)[0])

    def test_resize_must_finish_before_the_window_settles(self):
        import qa_driver as driver
        app = Mock()
        smaller = self.blank.crop((0, 0, 80, 80))
        app.grab.side_effect = [self.blank, smaller, smaller.copy()]
        self.assertTrue(driver.App.settle(app, quiet=0, timeout=2))
        self.assertEqual(app.grab.call_count, 3)

    def test_matching_endpoints_cannot_certify_an_unsettled_wait(self):
        import qa_driver as driver
        app = Mock()
        app.grab.return_value = self.blank
        step = {"check": "C8", "wait": 0, "expect": [{"changed": False}]}
        app.settle.return_value = False
        ok, note = driver.run_step(app, step, {})
        self.assertFalse(ok)
        self.assertIn("settle", note)
        app.settle.return_value = True
        self.assertEqual(driver.run_step(app, step, {}), (True, ""))

    def test_focused_label_distinguishes_editors_with_a_shared_id(self):
        import qa_driver as driver
        app = Mock()
        nodes = {"root": {"children": ["a", "b", "c"]},
                 "a": {"element_id": "input-state", "aria": {"label": "Share the report with"}},
                 "b": {"element_id": "input-state", "aria": {"label": "Labels"}},
                 "c": {"element_id": "input-state", "aria": {"value": "Labels"}}}
        for focus, label, expected in (("b", "Labels", True), ("a", "Labels", False),
                                       ("b", "Label", False), ("c", "Labels", False),
                                       (None, "Labels", False), (None, None, False)):
            with self.subTest(focus=focus, label=label):
                app.tree.return_value = driver.flatten_tree({"nodes": nodes, "root": "root", "gpui_focus": focus})
                ok, note = driver.check(app, {"focused_label": label}, None, None)
                self.assertEqual(ok, expected, note)
                self.assertEqual(bool(note), not expected)
                self.assertEqual(driver.check(app, {"focused": "input"}, None, None)[0], focus is not None)

    def test_focus_movement_ignores_adjacent_pixel(self):
        import qa_driver as driver
        adjacent = self.before.copy()
        adjacent.putpixel((self.peer["x"] + self.peer["w"], self.peer["y"]), (0, 0, 0))
        self.assertFalse(driver.focus_pixels_moved(self.before, adjacent, self.peer))

    def test_composite_reverse_requires_visible_movement(self):
        invite = {"key": 7, "element_id": "invite", "label": "Invite"}
        export = {"key": 7, "element_id": "export", "label": "Export"}
        samples = [invite, invite, export, invite, invite, invite]
        forward = [self.blank, self.blank, self.before, self.blank, self.blank, self.before]
        for reverse, expected in ((self.blank, "pass"), (self.before, "warn")):
            with self.subTest(expected=expected):
                result = self.walk_samples(samples, stops=3, frames=forward + [reverse])
                self.assertTrue(result["wraps"])
                self.assertEqual(result["shift_tab_back"], "invite")
                self.assertNotIn("Tab stops moving at", result["note"])
                self.assertEqual(result["status"], expected)
                self.assertEqual("Shift+Tab does not move focus back" in result["note"], expected == "warn")

    def test_forward_trap_does_not_mask_reverse_movement(self):
        export = {"key": 7, "element_id": "export", "label": "Export"}
        invite = {"key": 7, "element_id": "invite", "label": "Invite"}
        samples = [export, export, invite, invite, invite]
        frames = [self.blank, self.blank, self.blank, self.blank, self.before, self.blank]
        result = self.walk_samples(samples, frames=frames)
        self.assertEqual(result["shift_tab_back"], "invite")
        self.assertEqual(result["status"], "warn")
        self.assertEqual(result["note"], "Tab stops moving at export (possible focus trap)")

    def test_single_stop_can_wrap_and_reverse_to_itself(self):
        invite = {"key": 7, "element_id": "invite", "label": "Invite"}
        result = self.walk_samples([invite] * 4, stops=1)
        self.assertTrue(result["wraps"])
        self.assertEqual(result["shift_tab_back"], "invite")
        self.assertEqual(result["status"], "pass")

    def test_incomplete_stop_cannot_borrow_a_known_identity(self):
        invite = {"key": 7, "element_id": "invite", "label": "Invite"}
        missing = {"key": 7, "label": "Export"}
        result = self.walk_samples([invite, missing, invite, missing])
        self.assertFalse(result["wraps"])
        self.assertEqual(result["sequence"], ["invite", None] * 2)
        self.assertEqual(result["reached_labels"], ["Invite"])
        self.assertEqual(result["status"], "warn")

    def test_old_ring_disappearing_is_not_focus_on_export(self):
        import qa_driver as driver
        app = Mock()
        app.tree.return_value = [{"frame": {"tab_stop_count": 2}}]
        app.atspi.return_value = [self.peer, self.target]
        app.grab.side_effect = [self.blank, self.before, self.blank, self.before, self.blank]
        invite, export = [{"key": name, "label": name, "element_id": name} for name in ("Invite", "Export")]
        with patch.object(driver, "focused", side_effect=[invite, export, invite, export, invite]):
            result = driver.keyboard_walk(app)
        self.assertEqual(result["no_visible_change"], ["Export"])
        self.assertEqual(result["status"], "warn")

    def test_scroll_into_view_without_a_ring_warns(self):
        import qa_driver as driver
        app = Mock()
        app.tree.return_value = [{"frame": {"tab_stop_count": 2}}]
        app.settle.return_value = True
        original = [self.peer, self.target]
        shifted = [dict(n, y=n["y"] - 110) for n in original]
        ordinary = self.blank.copy()
        ordinary.paste("black", (41, 373, 103, 401))
        app.atspi.side_effect = [original, original, shifted, original, shifted, shifted, shifted, shifted]
        app.grab.side_effect = [
            self.blank, self.before, ordinary, self.before, ordinary,
            ordinary, ordinary, ordinary,  # Settled forward, away, and back without a ring.
        ]
        invite, export = [{"key": name, "label": name, "element_id": name} for name in ("Invite", "Export")]
        walk = [invite, export, invite, export, invite]
        with patch.object(driver, "focused", side_effect=walk + [invite, export, invite, export]):
            result = driver.keyboard_walk(app)
        self.assertEqual(result["focus_evidence"][1], "blur comparison: no change")
        self.assertIn("Export", result["no_visible_change"])
        self.assertEqual(result["status"], "warn")

    def test_revealed_focus_requires_a_stable_round_trip_after_the_walk(self):
        import qa_driver as driver
        from PIL import ImageDraw
        original = [self.peer, self.target]
        shifted = [self.peer, dict(self.target, y=390)]
        ring = self.blank.copy()
        ImageDraw.Draw(ring).rectangle((41, 390, 102, 417), outline="blue")
        invite, export = [{"key": name, "label": name, "element_id": name} for name in ("Invite", "Export")]
        for case in ("visible", "different key", "duplicate", "moved", "timeout",
                     "forward timeout", "forward ring lost", "reverse only", "no return"):
            with self.subTest(case=case):
                app = Mock()
                app.tree.return_value = [{"frame": {"tab_stop_count": 2}}]
                app.settle.side_effect = [True] * 5 + [case != "forward timeout", True, case != "timeout"]
                away = shifted + [shifted[1]] if case == "duplicate" else shifted
                back = [shifted[0], dict(shifted[1], y=391)] if case == "moved" else shifted
                app.atspi.side_effect = [original, original, shifted, original, shifted, shifted, away, back]
                shown = self.blank if case == "reverse only" else ring
                # Select by key press so skipping a capture cannot shift later frames.
                forward = self.blank if case == "forward ring lost" else shown
                frames = [self.before, shown, self.before, shown, self.blank, forward,
                          self.blank, self.blank if case == "no return" else ring]
                app.grab.side_effect = lambda: frames[app.key.call_count] if app.send.called else self.blank
                returned = dict(export, key="other") if case == "different key" else export
                walk = [invite, export, invite, export, invite]
                with patch.object(driver, "focused", side_effect=walk + [invite, export, invite, returned]):
                    result = driver.keyboard_walk(app)
                self.assertEqual(result["sequence"], ["Invite", "Export"] * 2)
                self.assertEqual(result["shift_tab_back"], "Invite")
                self.assertEqual(result["status"], "pass" if case == "visible" else "warn")
                self.assertEqual(result["no_visible_change"], [] if case == "visible" else ["Export"])
                if case == "visible":
                    self.assertEqual(app.key.call_args_list, [call("Tab", settle=False)] * 3 + [
                        call("shift+Tab", settle=False), call("Tab", settle=False), call("Tab", settle=False),
                        call("shift+Tab", settle=False), call("Escape")])

    def test_filled_perimeter_needs_contrast_and_quiet_surroundings(self):
        import qa_driver as driver
        from PIL import ImageDraw
        tile = self.blank.copy()
        draw = ImageDraw.Draw(tile)
        draw.rectangle((41, 483, 102, 510), fill="lightgray")

        def evidence():
            return driver.focus_evidence(self.blank, tile, self.target)

        self.assertEqual(evidence(), "no distinct perimeter")
        draw.line((41, 483, 102, 483), fill="blue")
        draw.line((41, 510, 102, 510), fill="blue")
        self.assertEqual(evidence(), "no distinct perimeter")
        draw.rectangle((38, 480, 105, 513), outline="blue", width=3)
        self.assertEqual(evidence(), "filled outline")
        self.assertFalse(driver.focus_changed(self.blank, tile, self.target))
        tile.putpixel((36, 495), (0, 0, 0))
        self.assertEqual(evidence(), "surroundings changed")
        tile = self.blank.copy()
        ImageDraw.Draw(tile).rectangle((41, 483, 102, 510), outline="blue")
        tile.putpixel((60, 495), (0, 0, 0))
        self.assertEqual(evidence(), "irregular interior change")

    def test_shrinking_fill_exposes_background_even_after_scroll_and_replay(self):
        import qa_driver as driver
        dark = self.before.copy()
        dark.paste("black", (41, 483, 103, 511))
        smaller = self.blank.copy()
        smaller.paste("gray", (43, 485, 101, 509))
        self.assertEqual(driver.focus_evidence(dark, smaller, self.target), "no distinct perimeter")

        # Scrolling into view bypasses the first comparison. Even a perfectly
        # repeatable resize on every blur and return must fail during replay.
        app = Mock()
        app.tree.return_value = [{"frame": {"tab_stop_count": 2}}]
        app.settle.return_value = True
        offscreen = [self.peer, dict(self.target, y=700)]
        nodes = [self.peer, self.target]
        app.atspi.side_effect = [offscreen] * 2 + [nodes] * 8
        app.grab.side_effect = [self.blank, self.before, smaller, dark, smaller,
                                smaller, dark, smaller, dark, smaller]
        invite, export = [{"key": name, "label": name, "element_id": name} for name in ("Invite", "Export")]
        with patch.object(driver, "focused", side_effect=[invite, export] * 2 + [invite] + [invite, export] * 3):
            result = driver.keyboard_walk(app)
        self.assertEqual(result["status"], "warn")
        self.assertIn("Export", result["no_visible_change"])
        self.assertEqual(result["focus_evidence"][1], "blur comparison: no distinct perimeter")

    def test_transient_traversal_or_reversal_blocks_focus_and_replay(self):
        import qa_driver as driver
        from PIL import ImageDraw
        invite, export = [{"key": name, "label": name, "element_id": name} for name in ("Invite", "Export")]
        for fill in (None, "lightgray"):
            ring = self.blank.copy()
            ImageDraw.Draw(ring).rectangle((41, 483, 102, 510), outline="blue", fill=fill)
            for failed in range(5):
                with self.subTest(fill=fill, failed=failed):
                    app = Mock()
                    app.tree.return_value = [{"frame": {"tab_stop_count": 2}}]
                    app.settle.side_effect = [i != failed for i in range(5)]
                    app.atspi.return_value = [self.peer, self.target]
                    app.grab.side_effect = [self.blank, self.before, ring, self.before, ring]
                    with patch.object(driver, "focused", side_effect=[invite, export] * 2 + [invite]):
                        result = driver.keyboard_walk(app)
                    self.assertEqual(result["status"], "warn")
                    self.assertIn("Shift+Tab did not settle" if failed == 4 else "Tab traversal did not settle",
                                  result["note"])
                    self.assertIn("Export", result["no_visible_change"])
                    self.assertEqual(result["shift_tab_back"], None if failed == 4 else "Invite")
                    self.assertEqual(app.key.call_count, 5)

    def test_filled_focus_requires_repeatable_focus_and_blur(self):
        import qa_driver as driver
        from PIL import ImageDraw
        ring = self.blank.copy()
        ImageDraw.Draw(ring).rectangle((38, 480, 105, 513), outline="blue", width=3, fill="lightgray")
        noisy = self.before.copy()
        noisy.putpixel((65, 490), (0, 0, 0))
        invite, export = [{"key": name, "label": name, "element_id": name} for name in ("Invite", "Export")]
        nodes = [self.peer, self.target]
        for case in ("visible", "duplicate", "moved", "timeout", "lost ring", "blur changed",
                     "wrong return", "failed reverse", "scroll"):
            with self.subTest(case=case):
                app = Mock()
                app.tree.return_value = [{"frame": {"tab_stop_count": 2}}]
                app.settle.side_effect = [True] * 9 + [case != "timeout"]
                initial = [self.peer, dict(self.target, y=700)] if case == "scroll" else nodes
                away = nodes
                if case == "duplicate":
                    away = nodes + [self.target]
                if case == "moved":
                    away = [self.peer, dict(self.target, y=484)]
                app.atspi.side_effect = [initial, initial, nodes, nodes, nodes, nodes, nodes, nodes, away, nodes]
                app.grab.side_effect = [
                    self.blank, self.before, ring, self.before, ring,
                    self.blank if case == "lost ring" else ring, self.before, ring,
                    noisy if case == "blur changed" else self.before, ring,
                ]
                walk = [invite, export, invite, export, export if case == "failed reverse" else invite]
                replay = [invite, export, invite, export, invite,
                          dict(export, key="other") if case == "wrong return" else export]
                with patch.object(driver, "focused", side_effect=walk + replay):
                    result = driver.keyboard_walk(app)
                passed = case in ("visible", "scroll")
                self.assertEqual(result["no_visible_change"], [] if passed else ["Export"])
                self.assertEqual(result["focus_evidence"][1] == "verified filled outline", passed)
                if case == "blur changed":
                    self.assertEqual(result["focus_evidence"][1], "blur pixels or bounds changed")

    def test_adjacent_ring_and_ambiguous_bounds(self):
        import qa_driver as driver
        peer = dict(self.peer, y=455)
        before = self.blank.copy()
        before.putpixel((45, 483), (0, 0, 0))
        self.assertFalse(driver.focus_changed(before, self.blank, self.target, peer))
        after = self.blank.copy()
        after.putpixel((45, 495), (0, 0, 0))
        self.assertFalse(driver.focus_changed(before, after, self.target, peer))
        from PIL import ImageDraw
        after = self.blank.copy()
        ImageDraw.Draw(after).rectangle((41, 483, 102, 510), outline="blue")
        self.assertTrue(driver.focus_changed(before, after, self.target, peer))
        self.assertIsNone(driver.focus_box([self.target, self.target], {"label": "Export"}))

    def test_departing_ring_at_guard_requires_stable_unique_neighbors(self):
        import qa_driver as driver
        from PIL import ImageDraw
        invite, export = [{"key": name, "label": name, "element_id": name} for name in ("Invite", "Export")]
        # Eight pixels between controls puts the third stroke pixel in the guard.
        for peer in (dict(self.peer, y=447), dict(self.peer, x=111, y=483)):
            nodes = [peer, self.target]
            x, y = peer["x"], peer["y"]
            before = self.blank.copy()
            ImageDraw.Draw(before).rectangle((x - 3, y - 3, x + 59, y + 30), outline="blue", width=3)
            for case in ("ring", "moved", "missing", "duplicate", "guard", "scroll", "outgoing only",
                         "isolated pixel", "mixed edge", "missing key", "missing element_id"):
                with self.subTest(case=case, x=x):
                    prior = invite.copy()
                    if case in ("missing key", "missing element_id"):
                        prior.pop(case.split()[1])
                    app = Mock()
                    app.tree.return_value = [{"frame": {"tab_stop_count": 2}}]
                    current = nodes
                    if case == "moved":
                        current = [dict(peer, y=y + 1), self.target]
                    elif case == "missing":
                        current = [self.target]
                    elif case == "duplicate":
                        current = nodes + [dict(peer, x=x + 100)]
                    old = before
                    after = self.blank.copy()
                    if case != "outgoing only":
                        ImageDraw.Draw(after).rectangle((38, 480, 105, 513), outline="blue", width=3)
                    if case == "guard":
                        after.putpixel((60, 478), (0, 0, 0))
                    elif case == "scroll":
                        after.paste("black", (20, 477, 130, 479))
                    elif case == "mixed edge":
                        # One disappearing pixel matches the interior despite the surrounding ring.
                        old = before.copy()
                        point, inside = ((60, 477), (60, 471)) if x == 41 else ((108, 495), (114, 495))
                        old.putpixel(point, (0, 0, 0))
                        old.putpixel(inside, (0, 0, 0))
                        after.putpixel(inside, (0, 0, 0))
                    elif case == "isolated pixel":
                        old = self.blank.copy()
                        old.putpixel((60, 477) if x == 41 else (108, 495), (0, 0, 255))
                    app.atspi.side_effect = [nodes, nodes, current, nodes, current]
                    app.grab.side_effect = [self.blank, old, after, old, after]
                    with patch.object(driver, "focused", side_effect=[prior, export, prior, export, prior]):
                        result = driver.keyboard_walk(app)
                    self.assertEqual(result["focus_evidence"][1] == "outline", case == "ring")
                    self.assertEqual("Export" in result["no_visible_change"], case != "ring")

    def test_departing_ring_over_a_resting_shadow(self):
        for radius in (0, 6):
            with self.subTest(radius=radius):
                self.check_departing_ring_over_a_resting_shadow(radius)

    def check_departing_ring_over_a_resting_shadow(self, radius):
        import qa_driver as driver
        from PIL import ImageDraw

        def draw_ring(image, bounds):
            draw = ImageDraw.Draw(image)
            if radius:
                draw.rounded_rectangle(bounds, radius=radius, outline="blue", width=3)
            else:
                draw.rectangle(bounds, outline="blue", width=3)

        tokens = node("button", "Tokens", 346, 100, 63, 28)
        cost = node("button", "Cost", 411, 100, 47, 28)
        before = self.blank.copy()
        draw_ring(before, (343, 97, 411, 130))
        resting = self.blank.copy()
        # Exact equality would leave only 8 of 63 bottom samples, below half.
        # The two-pixel gap puts x=405 and 406 in the incoming guard.
        for x in range(352, 407):
            resting.putpixel((x, 130), (254, 253, 255))
        focused = resting.copy()
        draw_ring(focused, (408, 97, 460, 130))

        def evidence(after):
            return driver.focus_evidence(before, after, cost, tokens, stationary=True)

        self.assertEqual(evidence(focused), "outline")
        self.assertEqual(evidence(resting), "incomplete outline")
        for case, point, color in (
                ("one channel exceeds tolerance", (405, 130), (254, 253, 252)),
                ("outer sample moved", (405, 131), (254, 255, 255)),
                ("unrelated guard change", (406, 132), (0, 0, 0))):
            with self.subTest(case=case):
                after = focused.copy()
                after.putpixel(point, color)
                self.assertEqual(evidence(after), "surroundings changed")

    def test_departing_ring_is_reacquired_on_replay(self):
        import qa_driver as driver
        from PIL import ImageDraw
        peer = dict(self.peer, y=447)
        nodes = [peer, self.target]
        away, back = self.blank.copy(), self.blank.copy()
        ImageDraw.Draw(away).rectangle((38, 444, 100, 477), outline="blue", width=3)
        ImageDraw.Draw(back).rectangle((38, 480, 105, 513), outline="blue", width=3, fill="lightgray")
        invite, export = [{"key": name, "label": name, "element_id": name} for name in ("Invite", "Export")]
        for returned in (nodes, [self.target], [dict(peer, y=446), self.target], nodes + [peer]):
            with self.subTest(returned=returned):
                app = Mock()
                app.tree.return_value = [{"frame": {"tab_stop_count": 2}}]
                app.atspi.side_effect = [nodes] * 9 + [returned]
                app.grab.side_effect = [self.blank, away, back, away, back, back, away, back, away, back]
                walk = [invite, export, invite, export, invite]
                replay = [invite, export, invite, export, invite, export]
                with patch.object(driver, "focused", side_effect=walk + replay):
                    result = driver.keyboard_walk(app)
                self.assertEqual(result["focus_evidence"][1] == "verified filled outline", returned is nodes)

    def test_scroll_beneath_stationary_action_is_not_a_focus_ring(self):
        import qa_driver as driver
        from PIL import ImageDraw
        app = Mock()
        app.tree.return_value = [{"frame": {"tab_stop_count": 2}}]
        app.atspi.return_value = [self.peer, self.target]
        invite, export = [{"key": name, "label": name, "element_id": name} for name in ("Invite", "Export")]
        for scroll in (True, False):
            after = self.blank.copy()
            if scroll:
                # Content moves under the fixed action, including its padded crop.
                after.paste("black", (20, 482, 120, 489))
            else:
                ImageDraw.Draw(after).rectangle((40, 482, 103, 511), outline="blue")
            app.grab.side_effect = [self.blank, self.before, after, self.before, after]
            with self.subTest(scroll=scroll), patch.object(driver, "focused", side_effect=[
                    invite, export, invite, export, invite]):
                result = driver.keyboard_walk(app)
                self.assertEqual(result["no_visible_change"], ["Export"] if scroll else [])
                self.assertEqual(result["status"], "warn" if scroll else "pass")

    def test_render_check_requires_each_requested_capture(self):
        import qa_driver as driver
        app = Mock()
        app.atspi.return_value = []
        themes, widths = ["light", "dark"], [480, 720]
        with TemporaryDirectory() as folder:
            good = Path(folder) / "good.png"
            self.before.save(good)
            corrupt = Path(folder) / "corrupt.png"
            corrupt.write_bytes(b"invalid image")
            for index, shot in [(0, None), (2, None), (3, corrupt), (3, Path(folder) / "absent.png")]:
                key = f"{themes[index // 2]}-{widths[index % 2]}"
                with self.subTest(key=key, shot=shot):
                    shots = [good] * 4
                    shots[index] = shot
                    app.shot.side_effect = shots
                    renders, bands, _, missing = driver.render_matrix(app, themes, widths)
                    check = driver.render_check(renders, themes, widths, True, [])
                    self.assertEqual(check["status"], "fail")
                    self.assertIn(key, check["note"])
                    self.assertNotIn(key, renders)
                    self.assertNotIn(key, bands)
                    theme = driver.theme_check(bands, themes, widths, [])
                    self.assertEqual(theme["status"], "warn")
                    self.assertIn(key, theme["note"])
                    self.assertEqual(missing, [480] if index == 0 else [])

    def test_theme_check_reports_only_requested_captures(self):
        import qa_driver as driver
        for themes in (["dark"], ["light", "dark"]):
            with self.subTest(themes=themes):
                bands = {f"{theme}-{width}": (0.35, 0.35) for theme in themes for width in [480, 720]}
                check = driver.theme_check(bands, themes, [480, 720], [])
                self.assertEqual(check["status"], "pass")
                self.assertEqual(check["note"], "theme colours only; captures read: " + ", ".join(bands))

    def test_theme_check_keeps_colour_warnings_with_missing_captures(self):
        import qa_driver as driver
        literals = [{"line": 1}]
        bands = {"dark-480": (0.36, 0), "light-480": (0, 0.36)}
        check = driver.theme_check(bands, ["light", "dark"], [480, 720], literals)
        self.assertEqual(check["status"], "warn")
        self.assertEqual(check["literals"], literals)
        for warning in ("1 colour literal", "large light areas in the dark theme",
                        "large dark areas in the light theme", "light-720", "dark-720"):
            self.assertIn(warning, check["note"])

    def test_render_check_custom_matrix_and_failures(self):
        import qa_driver as driver
        app = Mock()
        app.atspi.return_value = []
        themes, widths = ["dark"], [480, 720]
        with TemporaryDirectory() as folder:
            app.shot.return_value = Path(folder) / "shot.png"
            for image in (self.before, self.blank):
                image.save(app.shot.return_value)
                renders, _, _, _ = driver.render_matrix(app, themes, widths)
                check = driver.render_check(renders, themes, widths, True, [])
                if image is self.before:
                    self.assertEqual(check, {"status": "pass", "note": "renders: dark-480, dark-720"})
                else:
                    self.assertEqual(check, {"status": "fail", "note": "blank render: dark-480, dark-720"})
                for alive, log in [(False, []), (True, ["panicked at startup"])]:
                    panic = driver.render_check(renders, themes, widths, alive, log)
                    self.assertEqual(panic["status"], "fail")
                    self.assertIn("panicked", panic["note"])

    def test_windows_layout_uses_current_capture_width_for_physical_bounds(self):
        import qa_driver as driver
        from PIL import Image
        app = Mock(scale=1.5)
        app.shot.side_effect = [Path("light-960.png"), None]
        app.atspi.return_value = [node("button", "Fits", x=1120), node("button", "Overflow", x=1380)]
        with patch.object(driver.Image, "open", return_value=Image.new("RGB", (1440, 900), "white")):
            _, _, overflow, missing = driver.render_matrix(app, ["light"], [960, 360])
        self.assertEqual(overflow, {960: [{"role": "button", "name": "Overflow", "x": 1380,
                                          "w": 80, "right": 1460}]})
        self.assertEqual(missing, [360])
        app.atspi.assert_called_once_with()

    def test_windows_tree_crop_input_and_hit_share_one_scale_conversion(self):
        import hit_target
        import qa_driver as driver
        import uia_probe
        win = {"x": -300, "y": 125, "scale": 1.5}
        button = SimpleNamespace(ProcessId=7, ControlTypeName="ButtonControl", Name="Export",
                                 AutomationId="export", HelpText="", HasKeyboardFocus=False,
                                 IsEnabled=True, IsKeyboardFocusable=True, GetChildren=lambda: [],
                                 BoundingRectangle=SimpleNamespace(left=-239, top=200, right=-145, bottom=242))
        nodes = []
        uia_probe.walk(button, 0, win, nodes)
        auto = Mock()
        auto.ControlFromPoint.return_value = button
        app = Mock(scale=1.5)
        app.proc.pid = 7
        with patch.object(driver, "MAC", False), patch.object(driver, "NATIVE", True), \
                patch.object(driver.subprocess, "run") as run:
            run.return_value.stdout = json.dumps(nodes)
            part, = driver.App.atspi(app)
            self.assertEqual(I.crop(self.blank, part, app.scale, 0).size, (94, 42))
            point = I.centre(part, app.scale)
            self.assertEqual(point, (72, 64))
            self.assertEqual(driver.node_center(app, part), point)
            driver.App.hover_at(app, *point)
            app.send.assert_called_once_with("move 72 64")
            with patch.object(sys, "platform", "win32"), patch.dict(sys.modules, uiautomation=auto), \
                    patch.object(uia_probe, "dpi_aware"), patch.object(uia_probe, "window", return_value=win):
                run.return_value.stdout = json.dumps(hit_target.hit_target(7, 108, 96))
            auto.ControlFromPoint.assert_called_once_with(-192, 221)
            hit = driver.App.hit_target(app, *point)
            self.assertEqual(run.call_args.args[0][-3:], ["7", "108", "96"])
            self.assertTrue(I.same_bounds(part, hit))
            self.assertEqual((hit["x"], hit["y"]), (61, 75))

    def test_scroll_reacquires_device_pixel_bounds_before_press(self):
        app = Mock()
        fresh = dict(self.target, y=355)
        after = self.blank.copy()
        after.putpixel((50, 365), (0, 0, 0))
        app.atspi.return_value = [fresh]
        app.grab.return_value = after
        found, rest, attempted = I.reveal(app, self.parts[1], self.parts, self.before, 2, (476, 296))
        self.assertTrue(attempted)
        self.assertEqual(app.method_calls, [call.send("scroll 35 180 0 -69"), call.send("move 476 296"),
                                            call.settle(), call.atspi(), call.grab()])
        self.assertIs(rest, after)
        self.assertEqual(I.centre(found, 2), (36, 184))
        app.atspi.return_value = [fresh, fresh]
        self.assertIsNone(I.reveal(app, self.parts[1], self.parts, self.before, 2, (476, 296))[0])
        app.reset_mock()
        app.settle.return_value = False
        self.assertEqual(I.reveal(app, self.parts[1], self.parts, self.before, 2, (476, 296)),
                         (None, None, True))
        app.atspi.assert_not_called()
        app.grab.assert_not_called()

    def test_revealed_hover_needs_both_center_lines(self):
        app = Mock()
        fresh = dict(self.target, y=355)
        app.atspi.return_value = [fresh]
        app.hit_target.return_value = fresh
        part = I.reacquire([fresh], self.parts[1])
        # At scale 2 the sampled center rounds to (72, 368). The stripe at x=71
        # changes one of 31 horizontal pixels and misses the vertical column.
        for bounds, reason in [((41, 367, 103, 368), "missing horizontal response"),
                               ((71, 355, 72, 383), "missing vertical response"),
                               ((41, 368, 72, 369), "missing vertical response"),
                               ((72, 355, 73, 368), "missing horizontal response"),
                               ((41, 355, 103, 383), None)]:
            with self.subTest(bounds=bounds):
                hover = self.blank.copy()
                hover.paste("black", bounds)
                self.assertEqual(I.action_rejection(app, part, 2, self.blank, hover), reason)

    def test_only_reversible_four_sided_feedback_allows_press(self):
        from PIL import ImageDraw
        target = dict(self.target, id="export")
        for offset in (0, 1):
            box = (41 - offset, 483 - offset, 102 + offset, 510 + offset)
            rest = self.blank.copy()
            ImageDraw.Draw(rest).rounded_rectangle(box, radius=5, outline="#efefef")
            rest.paste("black", (60, 494, 84, 500))
            hover = rest.copy()
            ImageDraw.Draw(hover).rounded_rectangle(box, radius=5, outline="#e5e5e5")
            changed = hover.copy()
            changed.putpixel((60, 494), (255, 255, 255))
            for case, parked, repeated, nodes, hit in [
                    ("stable", rest, hover, [target], target),
                    ("persistent", hover, hover, [target], target),
                    ("different", rest, changed, [target], target),
                    ("missing", rest, None, [target], target),
                    ("stale", rest, hover, [dict(target, x=42)], target),
                    ("duplicate", rest, hover, [target, target], target),
                    ("replacement", rest, hover, [dict(target, id="other")], target),
                    ("overlay", rest, hover, [target], dict(target, name="Close"))]:
                with self.subTest(offset=offset, case=case):
                    app = Mock(scale=1)
                    app.cursor_at.side_effect = ["arrow", "pointing_hand"]
                    app.atspi.side_effect = [[target], [target], [target], nodes]
                    app.hit_target.side_effect = [target, hit]
                    app.grab.side_effect = [rest, hover, parked, repeated, self.blank, rest]
                    with patch.object(I, "save_strip"):
                        result = I.run(lambda: app, None, {}, Path("."), 960, 600)
                    if case == "stable":
                        self.assertEqual(app.hit_target.call_args_list, [call(72, 497)] * 2)
                        self.assertEqual(app.hover_at.call_args_list[:2], [call(956, 596), call(72, 497)])
                        app.send.assert_any_call("down 72 497")
                        self.assertEqual(result["checked_parts"], 1)
                    else:
                        app.send.assert_not_called()
                        self.assertEqual(result["checked_parts"], 0)

    def test_perimeter_rejects_clips_cursor_noise_and_surrounding_changes(self):
        from PIL import ImageDraw
        rest = self.blank.copy()
        ImageDraw.Draw(rest).rectangle((40, 482, 103, 511), outline="gray")
        rest.paste("black", (60, 494, 84, 500))
        hover = rest.copy()
        ImageDraw.Draw(hover).rectangle((40, 482, 103, 511), outline="black")
        noise = rest.copy()
        for point in ((40, 497), (103, 497), (72, 482), (72, 511)):
            noise.putpixel(point, (0, 0, 0))
        invalid = [rest, noise]
        for box in ((40, 482, 41, 512), (103, 482, 104, 512),
                    (40, 482, 104, 483), (40, 511, 104, 512)):
            clipped = hover.copy()
            clipped.paste(rest.crop(box), box)
            invalid.append(clipped)
        for point in ((36, 497), (51, 489)):
            overlay = hover.copy()
            overlay.putpixel(point, (0, 0, 0))
            invalid.append(overlay)
        for frame in invalid:
            app = Mock(scale=1)
            app.cursor_at.side_effect = ["arrow", "pointing_hand"]
            app.atspi.return_value = [self.target]
            app.hit_target.return_value = self.target
            app.grab.side_effect = [rest, frame]
            result = I.run(lambda: app, None, {}, Path("."), 960, 600)
            self.assertEqual(result["checked_parts"], 0)
            app.send.assert_not_called()

    def test_window_clipping_is_reported_without_pressing(self):
        app = Mock(scale=1)
        app.atspi.return_value = [dict(self.target, y=590), dict(self.peer, x=-10),
                                  node("button", "Below", y=620)]
        app.grab.return_value = self.blank
        result = I.run(lambda: app, None, {}, Path("."), 960, 600)
        self.assertEqual({p["name"] for p in result["parts"] if p["unreachable"]}, {"Export", "Invite", "Below"})
        self.assertEqual(result["checked_parts"], 0)
        self.assertEqual(result["status"], "warn")
        app.send.assert_not_called()

    def test_clipped_edge_and_unrelated_footer_never_authorize_down(self):
        rest = self.blank.copy()
        rest.paste("black", (41, 483, 103, 486))
        footer = self.blank.copy()
        footer.paste("gray", (41, 483, 103, 511))
        for hit, hovered in [(self.target, rest), (dict(self.target, name="Close"), footer), (None, footer)]:
            with self.subTest(hit=hit):
                app = Mock(scale=1)
                app.hit_target.return_value = hit
                app.atspi.return_value = [self.target]
                app.grab.side_effect = [rest, hovered]
                result = I.run(lambda: app, None, {}, Path("."), 960, 600)
                self.assertEqual(result["status"], "warn")
                reason = "missing horizontal response" if hit == self.target else "hit mismatch"
                self.assertEqual(result["parts"][0]["reason"], reason)
                self.assertIn(reason, result["note"])
                self.assertNotIn("Close", result["note"])
                self.assertEqual(result["checked_parts"], 0)
                app.send.assert_not_called()

    def test_verified_center_allows_press_and_rejects_stale_or_duplicate_bounds(self):
        app = Mock(scale=1)
        app.hit_target.return_value = self.target
        rest = self.blank.copy()
        from PIL import ImageDraw
        draw = ImageDraw.Draw(rest)
        draw.rounded_rectangle((41, 483, 102, 510), radius=4, fill="navy")
        draw.text((54, 491), "Export", fill="white")
        for nodes, reason in [([self.target], None), ([], "missing bounds"),
                              ([self.target, self.target], "ambiguous bounds"),
                              ([dict(self.target, y=400)], "stale bounds")]:
            with self.subTest(nodes=nodes):
                app.reset_mock()
                app.atspi.side_effect = [[self.target], nodes]
                app.grab.side_effect = [rest, self.blank, self.blank, rest]
                with patch.object(I, "save_strip"):
                    result = I.run(lambda: app, None, {}, Path("."), 960, 600)
                app.hit_target.assert_called_once_with(72, 497)
                if nodes == [self.target]:
                    app.send.assert_any_call("down 72 497")
                    self.assertEqual(result["checked_parts"], 1)
                else:
                    app.send.assert_not_called()
                    self.assertEqual(result["parts"][0]["reason"], reason)
                    self.assertEqual(result["checked_parts"], 0)

    def test_missing_hover_tile_never_authorizes_press(self):
        app = Mock(scale=1)
        app.atspi.return_value = [self.target]
        app.hit_target.return_value = self.target
        rest = self.blank.copy()
        rest.putpixel((50, 490), (0, 0, 0))
        app.grab.side_effect = [rest, None]
        result = I.run(lambda: app, None, {}, Path("."), 960, 600)
        self.assertEqual(result["status"], "warn")
        self.assertEqual(result["parts"][0]["reason"], "missing tile")
        app.send.assert_not_called()

    def test_unreachable_action_warns_without_pressing_blank_space(self):
        app = Mock(scale=1)
        app.atspi.return_value = [self.target]
        app.grab.return_value = self.blank
        result = I.run(lambda: app, None, {}, Path("."), 960, 600)
        app.send.assert_not_called()
        self.assertEqual(result["status"], "warn")
        self.assertIn("unreachable", result["note"])
        self.assertIn("unpainted tile", result["note"])
        self.assertEqual(result["checked_parts"], 0)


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

    def test_press_feedback_counts_tint_changes_above_noise_and_area_cutoffs(self):
        try:
            from PIL import Image
        except ImportError:
            self.skipTest("image checks require Pillow")
        hover = Image.new("RGB", (10, 10), (242, 251, 246))
        for color, pixels, expected in [
            ((242, 242, 242), 100, "pass"),
            ((236, 245, 240), 100, "warn"),  # Six levels of noise in every channel.
            ((242, 242, 242), 1, "warn"),    # Exactly one percent of the control.
        ]:
            with self.subTest(color=color, pixels=pixels):
                press = hover.copy()
                press.paste(color, (0, 0, 10, 10) if pixels == 100 else (0, 0, 1, 1))
                verdict = I.judge_part(self.part("button"), "pointing_hand", "arrow",
                                       0.2, 0.2, I.moved(hover, press))
                self.assertEqual(verdict["pressed"][0], expected)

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

    def test_removing_first_stop_preserves_original_activation_order(self):
        labels = ["Try it", "Set up", "Turn on", "Invite", "Get the app", "See plans",
                  "Export", "Connect", "Import", "Close"]
        activated, windows = [], []

        def open_app():
            live = labels.copy()
            position = 0
            app = Mock(scale=1)
            app.atspi.return_value = []
            app.alive.return_value = True
            app.tree.side_effect = lambda: [{"frame": {"tab_stop_count": len(live)}}]
            app.focused.side_effect = lambda: {"label": live[position], "role": "Button"}

            def key(name, **kwargs):
                nonlocal position
                if name == "Tab":
                    position = (position + 1) % len(live)
                elif name == "Return":
                    activated.append(live[position])
                    if live[position] == "Try it":
                        live.pop(position)

            def send(command):
                nonlocal position
                if command == "tabstart":
                    position = 0

            app.key.side_effect = key
            app.send.side_effect = send
            windows.append(app)
            return app

        kb = {"tab_stops": len(labels), "sequence_labels": labels}
        with patch.object(I, "screen_changed", return_value=True):
            result = I.run(open_app, lambda app: app.focused(), kb, Path("."), 960, 720)
        self.assertEqual(activated, labels)
        self.assertEqual(result["facets"]["keyboard"]["status"], "pass")
        self.assertEqual(result["restarts"], 1)
        self.assertEqual(len(windows), 2)
        for app in windows:
            app.close.assert_called_once_with()

    def test_same_count_label_change_replays_once_and_checks_again(self):
        for replay, verdict in (("Invoices: 10", "pass"), ("Invoices: 3", "warn")):
            with self.subTest(replay=replay):
                original, fresh = Mock(), Mock()
                radio = {"role": "RadioButton", "label": "Last month", "focused": True,
                         "aria": {"selected": False}}
                original.tree.side_effect = [[radio], [dict(radio, aria={"selected": True})],
                                             [{"frame": {"tab_stop_count": 2}}]]
                reopen = Mock(return_value=fresh)
                focused = Mock(side_effect=[
                    radio,
                    {"role": "Button", "label": "Invoices: 3", "element_id": "row-0"},
                    {"role": "Button", "label": replay, "element_id": "row-0"},
                ])
                with patch.object(I, "screen_changed", return_value=True):
                    rows = I.keyboard(original, focused, 2, ["Last month", "Invoices: 10"], reopen=reopen)
                reopen.assert_called_once_with()
                self.assertEqual([r["status"] for r in rows], ["pass", verdict])
                self.assertEqual(original.key.call_args_list,
                                 [call("Escape"), call("space"), call("Escape"), call("Tab", settle=False)])
                replay_keys = [call("Escape"), call("Tab", settle=False)]
                if verdict == "pass":
                    replay_keys.append(call("Return"))
                else:
                    self.assertIn("Invoices: 3", rows[1]["note"])
                self.assertEqual(fresh.key.call_args_list, replay_keys)

    def test_unchanged_pixels_require_confirmed_focused_selection(self):
        for role, before, after, verdict in (
            ("Button", False, True, "pass"), ("Button", True, False, "pass"),
            ("Button", True, True, "warn"), ("RadioButton", True, True, "info"),
            ("RadioButton", False, False, "warn"), ("RadioButton", True, None, "warn"),
            ("RadioButton", False, "true", "warn"),
        ):
            with self.subTest(role=role, before=before, after=after):
                target = {"role": role, "label": "Period", "focused": True, "aria": {"selected": before}}
                app = Mock()
                app.tree.side_effect = [[target], [dict(target, aria={"selected": after})]]
                with patch.object(I, "screen_changed", return_value=False):
                    row, = I.keyboard(app, lambda _: target, 1, ["Period"])
                self.assertEqual(row["status"], verdict)

    def test_radio_requires_selection_even_when_pixels_change(self):
        for pixels in (False, True):
            for before, after, verdict in (
                (False, True, "pass"), (True, True, "info"),
                (True, False, "warn"), (False, False, "warn"), (True, None, "warn"),
            ):
                with self.subTest(pixels=pixels, before=before, after=after):
                    target = {"role": "RadioButton", "label": "Period", "focused": True,
                              "aria": {"selected": before}}
                    app = Mock()
                    app.tree.side_effect = [[target], [dict(target, aria={"selected": after})]]
                    with patch.object(I, "screen_changed", return_value=pixels):
                        row, = I.keyboard(app, lambda _: target, 1, ["Period"])
                    self.assertEqual(row["status"], verdict)

    def test_selection_evidence_cannot_come_from_another_meter(self):
        target = {"role": "Button", "label": "Invoices", "element_id": "row-0", "key": "d",
                  "focused": True, "aria": {"selected": False}}
        changed = dict(target, aria={"selected": True})
        other = dict(changed, label="Large", key="o")
        for before, after, verdict in (
            ([target, dict(other, focused=False)], [changed, dict(other, focused=False)], "pass"),
            ([target], [dict(target, focused=False), other], "warn"),
            ([target], [changed, other], "warn"),
            ([target], [dict(changed, key="o")], "warn"),
            ([target], [changed, dict(changed, key="o", focused=False)], "warn"),
            ([target, other], [changed], "warn"),
            ([target], [], "warn"),
        ):
            with self.subTest(before=before, after=after):
                app = Mock()
                app.tree.side_effect = [before, after]
                with patch.object(I, "screen_changed", return_value=False):
                    row, = I.keyboard(app, lambda _: target, 1, ["Invoices"])
                self.assertEqual(row["status"], verdict)

    def test_wrong_or_missing_focus_and_unchanged_screen_warn(self):
        app = Mock()
        app.tree.return_value = [{"frame": {"tab_stop_count": 3}}]
        reopen = Mock()
        first = {"label": "Search", "role": "Button"}
        with patch.object(I, "screen_changed", return_value=False):
            rows = I.keyboard(app, Mock(side_effect=[first, first, None]), 3,
                              ["Search", "Password", "Favorite website"], reopen=reopen)
        self.assertEqual([row["status"] for row in rows], ["warn"] * 3)
        self.assertIn("changes nothing", rows[0]["note"])
        reopen.assert_not_called()
        self.assertEqual([c.args[0] for c in app.key.call_args_list].count("Return"), 1)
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
