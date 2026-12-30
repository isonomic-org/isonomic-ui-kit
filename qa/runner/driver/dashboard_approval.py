# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later

"""Check the two narrow gallery stories on the recorded Linux display."""

import json

from PIL import Image, ImageOps

DASHBOARD = "Dashboard"
LIVE = "Fix the order export, Waiting for you"
NOTIFICATIONS = "Notifications, 3"
GATE = "Sign off build, approval, You, Waiting"


def landings(dashboard):
    if dashboard:
        # The selected tab starts at Analytics. Cross the wrap in both directions.
        yield [], "Analytics"
        yield ["Right"], "Reports"
        yield ["Right"], NOTIFICATIONS
        yield ["Right"], "Overview"
        yield ["Left"], NOTIFICATIONS
        yield ["Left"], "Reports"
        yield ["Left"], "Analytics"
    else:
        # Five lane controls precede the tasks in column order.
        yield [], "You lane, Owner"
        yield ["Tab"] * 11, "Review diff, Reviewer, Done"
        yield ["Tab"], GATE
        yield ["Tab"], "Deploy, Deploy, Queued"
        yield ["Tab"], "Shipped, end, You, Queued"
        yield ["shift+Tab"], "Deploy, Deploy, Queued"
        yield ["shift+Tab"], GATE
        yield ["shift+Tab"], "Review diff, Reviewer, Done"


def scoped(nodes, field, title, name):
    roles = {"Group"} if field == "label" else {"panel", "group", "grouping"}
    index, = [i for i, node in enumerate(nodes)
              if node[field] == title and node["role"] in roles]
    group = nodes[index]
    controls = []
    if title == DASHBOARD:
        control_roles = {"Tab", "page tab", "tab"}
    else:
        control_roles = {"Button", "push button", "button"}
    for node in nodes[index + 1:]:
        if node["depth"] <= group["depth"]:
            break
        if node["role"] in control_roles:
            controls.append(node)
    position, = [i for i, node in enumerate(controls, 1) if node[field] == name]
    target = controls[position - 1]
    if title == DASHBOARD and field == "name":
        selected = [tab for tab in controls if "selected" in tab["states"]]
        require(len(selected) == 1 and selected[0] is target,
                "Expected only the focused Dashboard tab to be selected")
    return group, target, position


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def contains(box, rect):
    x, y, r, b = rect
    return (box["x"] <= x < r <= box["x"] + box["w"]
            and box["y"] <= y < b <= box["y"] + box["h"])


def check_ring(image, rect, step):
    """Sample the straight middle of each outside edge against the adjacent lane."""
    x, y, r, b = rect
    sides = step["ring_samples"] = []
    for dx, dy, u, v in [(-1, 0, x, y), (1, 0, r-1, y), (0, -1, x, y), (0, 1, x, b-1)]:
        def pixel(i, distance):
            return image.getpixel((u + dx * distance + abs(dy) * i,
                                   v + dy * distance + abs(dx) * i))

        # A connector can cross the middle of a side.
        sides.append([max(abs(a-b) for a, b in zip(pixel(i, 1), pixel(i, 4)))
                      for i in range(7, 19)])
    require(all(sum(delta >= 15 for delta in side) >= 8 for side in sides),
            "Missing contrast along the approval focus ring")


def read_text(image, rect, expected, step, ocr):
    crop = ImageOps.autocontrast(image.crop(rect).convert("L"))
    readings = step["ocr"] = []
    for sample in (crop, crop.point(lambda p: 255 if p > 165 else 0)):
        words = ocr(sample.resize((crop.width * 2, crop.height * 2)), psm=7)
        readings.append(words.strip())
        if "".join(words.split()) == expected.replace(" ", ""):
            return
    raise ValueError(f"Could not read {expected} in the landing")


def run(app, result, ocr):
    dashboard = app.slug == "segmented-switcher"
    title = DASHBOARD if dashboard else LIVE
    steps = result["keyboard_360"] = []
    require(app.wid and app.scale == 1, "Expected a live 1x gallery window")
    app.send("tabstart")
    app.settle()
    inset = None
    for index, (keys, name) in enumerate(landings(dashboard)):
        stem = f"keyboard-360-{index:02d}"
        step = {"keys": keys or ["tabstart"], "expected": name,
                "evidence": stem + ".json", "status": "fail"}
        steps.append(step)
        for key in keys:
            app.key(key)
        shot = app.shot(stem)
        if shot:
            result["shots"][stem] = str(shot.relative_to(app.out.parent))
        tree, boxes = app.tree(), app.atspi()
        (app.out / step["evidence"]).write_text(json.dumps({"app": tree, "atspi": boxes}, indent=1))
        try:
            frame = tree[0]["frame"]["viewport_size"]
            require(shot and frame["width"] == 360, "Missing capture or wrong viewport")
            with Image.open(shot) as source:
                image = source.convert("RGB")
            require(image.size == (360, frame["height"]), "Capture size mismatch")
            owner, focus, position = scoped(tree, "label", title, name)
            group, target, platform_position = scoped(boxes, "name", title, name)
            step.update(focus=focus, group=group, target=target, position=position,
                        platform_position=platform_position)
            require(position == platform_position, "Trees disagree on control position")
            if name in (NOTIFICATIONS, GATE):
                require(position == (4 if dashboard else 13), "Unexpected control position")
            require(owner["role"] == "Group" and focus["role"] == ("Tab" if dashboard else "Button")
                    and [n for n in tree if n["focused"]] == [focus], "Wrong focus owner or control")
            x, y = target["x"], target["y"]
            r, b = x + target["w"], y + target["h"]
            rect = (x, y, r, b)
            require(contains(group, rect), "Control outside its group")
            # The lane group scrolls with its content. Measure the symmetric
            # viewport inset before the first Tab moves it.
            if index == 0:
                inset = group["x"]
            require(inset is not None and inset >= 0, "Missing initial viewport")
            view = dict(x=inset, y=0, w=360 - 2 * inset, h=image.height)
            step["viewport"] = view
            require(contains(view, rect), "Control clipped by viewport")
            if name == NOTIFICATIONS:
                read_text(image, rect, "Notifications 3", step, ocr)
            if name == GATE:
                require((r-x, b-y) == (26, 26), "Unexpected approval bounds")
                mid = x + 13
                caption = step["caption"] = (mid-80, b+2, mid+80, b+20)
                require(contains(view, caption) and contains(group, caption)
                        and contains(view, (x-2, y-2, r+2, b+2)), "Approval or caption clipped")
                check_ring(image, rect, step)
                read_text(image, caption, "Sign off build", step, ocr)
            step["status"] = "pass"
        except (KeyError, IndexError, ValueError, OSError) as error:
            step["error"] = str(error)

    failed = [s["evidence"] for s in steps if s["status"] != "pass"]
    return {"status": "fail" if failed else "pass",
            "note": "Failed landings: " + ", ".join(failed) if failed else
                    f"Verified {len(steps)} keyboard landings at 360 px"}
