# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later

"""Check focus continuity across one controlled reset of the live call."""
import json
import time


def control(name):
    return f'Name("voice-rail-2-{name}")'


def check(open_app, signal, out):
    app = None
    samples = []
    previous = -1

    def capture(stage, target, legend):
        nonlocal previous
        deadline = time.monotonic() + 5
        first = None
        expected = control(target)
        while time.monotonic() < deadline:
            nodes = app.tree()
            frame = nodes[0].get("frame", {}) if nodes else {}
            number = frame.get("frame_number", -1)
            ids = [n["element_id"] for n in nodes]
            focus = [n["element_id"] for n in nodes if n["focused"]]
            parts = [i for i in ids if i and i.startswith('Name("voice-rail-2-part-')]
            count = frame.get("tab_stop_count")
            samples.append(dict(stage=stage, frame=number, stops=count, focus=focus, parts=parts))
            # The active clock keeps painting. Require the same focus on two
            # distinct frames. This check makes no claim about outline pixels.
            if (number > previous and focus == [expected] and ids.count(expected) == 1
                    and len(parts) == (5 if legend else 0) and count == (14 if legend else 9)):
                if first is not None and number > first:
                    previous = number
                    shot = app.grab()
                    if shot is None:
                        raise ValueError(f"{stage}: missing screenshot")
                    shot.save(out / f"transition-{stage}.png")
                    (out / f"transition-{stage}.json").write_text(json.dumps(nodes, indent=1))
                    return
                first = number
            else:
                first = None
            time.sleep(0.1)
        raise ValueError(f"{stage}: expected stable focus on {target} with the correct stop count")

    try:
        app = open_app()
        app.send("tabstart")
        capture("settings", "settings", True)
        app.key("Tab", settle=False)
        capture("before", "part-Endpoint", True)
        # No key, pointer event or focus assignment between these snapshots.
        signal.touch(exist_ok=False)
        capture("after", "pause", False)
        app.key("Tab", settle=False)
        capture("next", "barge", False)
        return {"status": "pass", "note": "Removing Endpoint transfers focus to Pause, then Tab reaches Barge in"}
    except Exception as error:
        return {"status": "fail", "note": f"{type(error).__name__}: {error}"}
    finally:
        (out / "transition-samples.json").write_text(json.dumps(samples, indent=1))
        if app is not None:
            app.close()
