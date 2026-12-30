# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later

"""Check narrow diagram keyboard navigation on the recorded X display."""

import json


def children(nodes, parent):
    """Limit matches to the first example, since the list repeats the tree's IDs."""
    start = nodes.index(parent) + 1
    for node in nodes[start:]:
        if node["depth"] <= parent["depth"]:
            break
        yield node


def contains(view, box):
    return all(view[p] <= box[p] and 0 < box[size]
               and box[p] + box[size] <= view[p] + view[size]
               for p, size in (("x", "w"), ("y", "h")))


def landings(metro):
    if metro:
        # Start on Lead. Walk through the other lines and all seven stations.
        yield ["Tab"] * 3, "Brief"
        yield ["Tab"] * 5, "Review"
        yield ["Tab"], "Ship"
        yield ["Tab", "shift+Tab"], "Ship"
        yield ["shift+Tab"], "Review"
        yield ["shift+Tab"] * 5, "Brief"
    else:
        row = ["Triage", "Refunds", "Code review", "Test runner", "Docs writer"]
        yield ["Down"], "Noah Brandt"
        yield ["Down"], row[0]
        for name in row[1:]:
            yield ["Right"], name
        for name in reversed(row[:-1]):
            yield ["Left"], name
        yield ["Up"], "Noah Brandt"
        yield ["Up"], "Lena Okafor"


def run(app, result):
    metro = app.slug == "agent-metro-map"
    role, title = ("panel", "Launch 3.1 metro map") if metro else ("tree", "Operations")
    steps = result["keyboard_360"] = []
    app.send("tabstart")
    app.settle()
    for index, (keys, name) in enumerate(landings(metro), 1):
        departure = None
        for key in keys:
            app.key(key)
            if keys == ["Tab", "shift+Tab"] and key == "Tab":
                departure = [n["label"] for n in app.tree() if n["focused"]]
        stem = f"keyboard-360-{index:02d}-{name.lower().replace(' ', '-')}"
        shot = app.shot(stem)
        if shot:
            result["shots"][stem] = str(shot.relative_to(app.out.parent))
        tree, boxes = app.tree(), app.atspi()
        evidence = {"app": tree, "atspi": boxes}
        step = {"keys": keys, "expected": name, "evidence": stem + ".json", "status": "fail"}
        steps.append(step)
        try:
            frame = tree[0]["frame"]["viewport_size"]
            window = dict(x=0, y=0, w=frame["width"], h=frame["height"])
            view = next(n for n in boxes if n["role"] == role and n["name"] == title)
            target, = [n for n in children(boxes, view) if n["name"].startswith(name + ",")]
            focus = [n for n in tree if n["focused"]]
            step.update(window=window, viewport=view, target=target, focus=focus)
            if metro:
                active = len(focus) == 1 and focus[0]["label"] == target["name"]
                if departure is not None:
                    step["departure"] = departure
                    active = active and len(departure) == 1 and departure[0].startswith("Guide line,")
            else:
                # The tree owns focus. Verify the cursor by opening its card only
                # after measuring and photographing the arrow-key landing.
                first = next(n for n in tree if n["role"] == "Tree")
                app.key("Return")
                opened = evidence["after_enter"] = app.tree()
                app.key("Escape")
                owner = next(n for n in opened if n["role"] == "Tree")
                expanded = [n["label"] for n in children(opened, owner)
                            if n["role"] == "TreeItem" and n["aria"].get("expanded")]
                step["expanded"] = expanded
                active = focus == [first] and expanded == [target["name"]]
            if (shot and active and window["w"] == 360 and contains(window, target)
                    and contains(view, target)):
                step["status"] = "pass"
        except (KeyError, IndexError, StopIteration, ValueError) as error:
            step["error"] = f"Missing or ambiguous landing: {type(error).__name__} {error}"
        finally:
            (app.out / step["evidence"]).write_text(json.dumps(evidence, indent=1))

    failed = [step["evidence"] for step in steps if step["status"] == "fail"]
    return {"status": "fail" if failed else "pass",
            "note": "Failed landings: " + ", ".join(failed) if failed else
                    f"All {len(steps)} keyboard landings visible at 360 px"}
