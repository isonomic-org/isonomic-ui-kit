# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later

"""Check narrow diagram keyboard navigation on the recorded X display."""

import json
import math

from PIL import Image, ImageChops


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


# Label rectangles relative to marker centres in the minimum-width release
# grid. Use them as search regions, never as evidence that text was painted.
LABELS = {
    "Brief": (-26, 13, 52),
    "Share out": (9, 9, 62),
    "Make patch": (-31, -31, 62),
    "Tests": (-26, -31, 52),
    "Sum it up": (-31, 13, 62),
    "Review": (-30, 13, 60),
    "Ship": (-23, 13, 46),
}


def metro_view(boxes):
    view, = [n for n in boxes if n["role"] == "panel" and n["name"] == "Launch 3.1 metro map"]
    return view


def named_child(boxes, view, name):
    target, = [n for n in children(boxes, view) if n["name"].startswith(name + ",")]
    return target


def reference(app, result):
    """Expose the entire 488 px grid without changing column spacing or truncation."""
    stem = "metro-full-grid"
    try:
        width = 360 + 488 - metro_view(app.atspi())["w"]
        app.set_width(width)
        boxes = app.atspi()
        view = metro_view(boxes)
        shot = app.shot(stem)
        if not shot:
            raise ValueError("Missing full grid screenshot")
        result["shots"][stem] = str(shot.relative_to(app.out.parent))
        (app.out / (stem + ".json")).write_text(json.dumps(boxes, indent=1))
        image = Image.open(shot).convert("RGB")
        if (app.scale != 1 or image.width != width or view["w"] != 488
                or not contains(dict(x=0, y=0, w=image.width, h=image.height), view)):
            raise ValueError("Unverified full grid dimensions")
        return image, boxes, view
    finally:
        app.set_width(360)


def ink(image, box):
    crop = image.crop((box["x"], box["y"], box["x"] + box["w"], box["y"] + box["h"]))
    # Sample the padded interior, away from rounded corners and route lines.
    bg = Image.new("RGB", crop.size, crop.getpixel((2, 8)))
    mask = ImageChops.difference(crop, bg).convert("L").point(lambda v: 255 if v > 24 else 0)
    bounds = mask.getbbox()
    if not bounds:
        raise ValueError("No label ink")
    left, top, right, bottom = bounds
    if (left < 2 or right > crop.width - 2 or top == 0 or bottom == crop.height
            or right - left < 12 or bottom - top < 6):
        raise ValueError("Indistinct label ink")
    return mask, dict(x=box["x"] + left, y=box["y"] + top, w=right - left, h=bottom - top)


def measure_metro(ref, shot, step):
    full, boxes, panel = ref
    image = Image.open(shot).convert("RGB")
    window, view, target = step["window"], step["viewport"], step["target"]
    name = step["expected"]
    original = named_child(boxes, panel, name)
    if (image.size != (window["w"], window["h"]) or not 0 < view["w"] <= 360
            or target["w"] != target["h"] or target["w"] not in (10, 12)
            or any(original[k] != target[k] for k in ("w", "h", "name"))
            or original["y"] - panel["y"] != target["y"] - view["y"]):
        raise ValueError("Inconsistent screenshot or station geometry")

    radius = target["w"] // 2 + 4
    cx, cy = target["x"] + radius - 4, target["y"] + radius - 4
    dx, dy, width = LABELS[name]
    label = dict(x=cx + dx, y=cy + dy, w=width, h=18)
    ring = dict(x=cx - radius, y=cy - radius, w=2 * radius, h=2 * radius)
    sample = dict(label, x=label["x"] + original["x"] - target["x"],
                  y=label["y"] + original["y"] - target["y"])
    step.update(label=label, ring=ring, reference_label=sample)
    if not contains(panel, sample) or not all(
            contains(region, box) for region in (window, view) for box in (label, ring)):
        raise ValueError("Label or focus ring outside visible area")

    expected, step["reference_ink"] = ink(full, sample)
    actual, step["label_ink"] = ink(image, label)
    if ImageChops.difference(expected, actual).getbbox():
        raise ValueError("Label differs from the unobstructed grid")

    # Require blue paint around the marker, including diagonals. A route
    # crossing the marker alone cannot cover all sixteen angular sectors.
    sectors = [0] * 16
    for y in range(-radius, radius):
        for x in range(-radius, radius):
            if radius - 2 <= math.hypot(x + 0.5, y + 0.5) <= radius:
                red, green, blue = image.getpixel((cx + x, cy + y))
                if blue > red + 45 and blue > green + 25:
                    angle = math.atan2(y + 0.5, x + 0.5)
                    sectors[math.floor(angle * 16 / math.tau)] += 1
    step["blue_pixels_by_sector"] = sectors
    if min(sectors) < 2:
        raise ValueError("Incomplete focus ring")


def landings(metro):
    if metro:
        # Start on Lead. Cross the other two lines before the first station.
        for index, name in enumerate(LABELS):
            yield ["Tab"] * (3 if index == 0 else 1), name
        for index, name in enumerate(reversed(LABELS)):
            yield (["Tab", "shift+Tab"] if index == 0 else ["shift+Tab"]), name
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
    ref = None
    if metro:
        try:
            ref = reference(app, result)
        except (KeyError, OSError, TypeError, ValueError) as error:
            # Still collect every narrow landing when calibration fails.
            result["metro_reference_error"] = str(error)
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
            view = metro_view(boxes) if metro else next(
                n for n in boxes if n["role"] == "tree" and n["name"] == "Operations")
            target = named_child(boxes, view, name)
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
                if metro:
                    if ref is None:
                        raise ValueError("No verified full grid reference")
                    measure_metro(ref, shot, step)
                step["status"] = "pass"
        except (KeyError, IndexError, OSError, StopIteration, TypeError, ValueError) as error:
            step["error"] = f"Missing or ambiguous landing: {type(error).__name__} {error}"
        finally:
            if metro:
                evidence["landing"] = step
            (app.out / step["evidence"]).write_text(json.dumps(evidence, indent=1))

    failed = [step["evidence"] for step in steps if step["status"] == "fail"]
    return {"status": "fail" if failed else "pass",
            "note": "Failed landings: " + ", ".join(failed) if failed else
                    f"All {len(steps)} keyboard landings visible at 360 px"}
