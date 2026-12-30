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
    "Ship": (-22, 13, 44),
}


# Independent expectations for the release example before approval. Finished
# lines still paint trains at Review but only running trains are announced.
STATION_NAMES = {
    "Brief": "Brief, Lead line, done",
    "Share out": "Share out, interchange, Lead, Coder and Writer lines, done",
    "Make patch": "Make patch, Coder line, done",
    "Tests": "Tests, Coder line, done",
    "Sum it up": "Sum it up, Writer line, done",
    "Review": "Review, interchange, Lead, Coder and Writer lines, done",
    "Ship": "Ship, Lead line, waiting for approval, a train is here",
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


def crop_label(image, box):
    return image.crop((box["x"], box["y"], box["x"] + box["w"], box["y"] + box["h"]))


def ink(image, box):
    crop = crop_label(image, box)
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
    for key, box in (("label", label), ("ring", ring)):
        fits = all(contains(region, box) for region in (window, view))
        step[key + "_viewport"] = "pass" if fits else "clipped"

    # Measure paint independently of label errors. Never sample offscreen
    # pixels or mistake a clipped ring for an overlay inside the viewport.
    if step["ring_viewport"] == "pass":
        measure_ring(image, cx, cy, radius, step)

    # Both images use the same truncating text layout. Keep both crops for
    # inspection: equal masks only establish scrolling fidelity.
    if step["label_viewport"] == "pass":
        if not contains(panel, sample):
            raise ValueError("Reference label outside full grid")
        for source, box, suffix in ((full, sample, "reference"), (image, label, "landing")):
            path = shot.with_name(f"{shot.stem}-label-{suffix}.png")
            crop_label(source, box).save(path)
            step[suffix + "_label_crop"] = str(path.relative_to(shot.parent.parent))
        expected, step["reference_ink"] = ink(full, sample)
        actual, step["label_ink"] = ink(image, label)
        matches = ImageChops.difference(expected, actual).getbbox() is None
        step["label_scroll_fidelity"] = "pass" if matches else "fail"


def measure_ring(image, cx, cy, radius, step):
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
    step["ring_paint"] = "pass" if min(sectors) >= 2 else "incomplete_or_occluded"


def measure_root_border(shot, step):
    image = Image.open(shot).convert("RGB")
    window, target = step["window"], step["target"]
    if image.size != (window["w"], window["h"]) or not contains(window, target):
        raise ValueError("Unverified root card screenshot bounds")

    # Sample the straight span of the two-pixel focus border. Start at the
    # card's own top, even when the tree clips the first row.
    left = target["x"] + 16
    right = target["x"] + target["w"] - 16
    if right <= left or target["h"] < 2:
        raise ValueError("Invalid root card dimensions")
    rows = step["top_border_rows"] = []
    for y in range(target["y"], target["y"] + 2):
        pixels = (image.getpixel((x, y)) for x in range(left, right))
        count = sum(b > r + 45 and b > g + 25 for r, g, b in pixels)
        rows.append(dict(y=y, blue_pixels=count, expected=right - left))
    step["top_border_paint"] = "pass" if all(
        row["blue_pixels"] == row["expected"] for row in rows) else "incomplete_or_occluded"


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
        root_return = not metro and keys == ["Up"] and name == "Lena Okafor"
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
        if metro:
            step.update(expected_accessible_name=STATION_NAMES[name], accessible_name="fail",
                        ring_viewport="unverified", label_viewport="unverified",
                        ring_paint="unverified", label_scroll_fidelity="unverified")
        elif root_return:
            step["top_border_paint"] = "unverified"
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
                active = (len(focus) == 1
                          and focus[0]["label"] == target["name"] == STATION_NAMES[name])
                step["accessible_name"] = "pass" if active else "fail"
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
            if shot and active and window["w"] == 360:
                if metro:
                    if ref is None:
                        raise ValueError("No verified full grid reference")
                    measure_metro(ref, shot, step)
                    if any(step[key] != "pass" for key in (
                            "ring_viewport", "label_viewport", "ring_paint", "label_scroll_fidelity")):
                        continue
                elif root_return:
                    measure_root_border(shot, step)
                    if step["top_border_paint"] != "pass":
                        continue
                if contains(window, target) and contains(view, target):
                    step["status"] = "pass"
        except (KeyError, IndexError, OSError, StopIteration, TypeError, ValueError) as error:
            step["error"] = f"Missing or ambiguous landing: {type(error).__name__} {error}"
        finally:
            if metro or root_return:
                evidence["landing"] = step
            (app.out / step["evidence"]).write_text(json.dumps(evidence, indent=1))

    failed = [step["evidence"] for step in steps if step["status"] == "fail"]
    return {"status": "fail" if failed else "pass",
            "note": "Failed landings: " + ", ".join(failed) if failed else
                    f"All {len(steps)} keyboard landings visible at 360 px"
                    + (" (label comparison checks scrolling fidelity only)" if metro else "")}
