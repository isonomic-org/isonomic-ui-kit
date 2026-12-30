# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later

"""Exercise the final completed pause on the full-width booking call."""

import json

import interaction

TARGET = 'Name("voice-rail-2-pause-2")'
LABEL = "The agent took 540 ms, 260 ms under; most of it in model"
BUTTON = {"role": "Button", "name": LABEL}
DIALOGUE = [
    ('Name("voice-rail-2-turn-p3")', "Label", "Jonah: Actually, an aisle seat is fine."),
    ('Name("voice-rail-2-turn-a3")', "Status",
     "Ava: Done. Aisle seat 24 in coach C, 09:30 on Friday. The new ticket is in your email."),
]


def require(condition, message):
    if not condition:
        raise ValueError(message)


def snapshot(app, folder, step, expanded):
    tree = app.tree()
    box = interaction.reacquire(app.atspi(), BUTTON)
    image = app.grab()
    if image is not None:
        image.save(folder / f"{step}.png")
    (folder / f"{step}.json").write_text(json.dumps({"tree": tree, "bounds": box}, indent=1))

    require(any(n["element_id"] == 'Name("voice-rail-2-pause-1")' and n["role"] == "Button"
                for n in tree), "missing over-budget pause")
    matches = [n for n in tree if n["element_id"] == TARGET]
    require(len(matches) == 1, "missing or ambiguous completed pause")
    target = matches[0]
    require(target["role"] == "Button" and target["label"] == LABEL, "wrong pause")
    require([n for n in tree if n["focused"]] == matches, "pause lost focus")
    require(target["aria"].get("expanded") is expanded, f"expected expanded={expanded}")
    lines = [(n["element_id"], n["role"], n["label"]) for n in tree
             if n["element_id"].startswith('Name("voice-rail-2-turn-')]
    require(lines == DIALOGUE, "unexpected visible speaker lines")
    require(box and interaction.painted(image, box), "missing or unpainted pause")
    return box, image


def point(app, previous):
    box = interaction.reacquire(app.atspi(), BUTTON)
    require(interaction.same_bounds(previous, box), "pause moved before input")
    xy = interaction.centre(box, app.scale)
    hit = interaction.reacquire([app.hit_target(*xy)], BUTTON)
    require(interaction.same_bounds(box, hit), "pause center did not hit the button")
    return xy


def exercise(app, folder, height):
    app.send("tabstart")
    app.settle()
    tree = app.tree()
    require(tree, "missing initial voice tree")
    stops = tree[0]["frame"]["tab_stop_count"]
    for _ in range(stops):
        if any(n["focused"] and n["element_id"] == TARGET for n in app.tree()):
            break
        app.key("Tab")

    box, image = snapshot(app, folder, "focused", False)
    for step, expanded in (("enter", True), ("space", False), ("hover", True),
                           ("click-close", False), ("click-open", True), ("leave", False)):
        if step in ("enter", "space"):
            app.key("Return" if step == "enter" else "space")
        elif step == "hover":
            app.hover_at(*point(app, box))
        elif step == "leave":
            app.hover_at(app.width - 4, height - 4)
        else:
            app.click_at(*point(app, box))
        try:
            fresh, after = snapshot(app, folder, step, expanded)
        except ValueError as error:
            raise ValueError(f"{step}: {error}") from error
        require(interaction.same_bounds(box, fresh), f"{step} shifted the pause")
        # Compare the breakdown above the label, excluding its focus ring.
        x, y = interaction.centre(fresh, app.scale)
        region = tuple(round(v * app.scale) for v in (x - 80, y - 150, x + 80, y - 24))
        require(interaction.moved(image.crop(region), after.crop(region)) > 0.05,
                f"{step} did not visibly toggle the breakdown")
        box, image = fresh, after


def check(open_app, out, height):
    folder = out / "voice-pause"
    folder.mkdir(exist_ok=True)
    app = open_app()
    try:
        exercise(app, folder, height)
        return {"status": "pass", "note": "Dialogue, focus, Enter, Space, hover and clicks verified",
                "evidence": folder.name}
    except ValueError as error:
        return {"status": "fail", "note": f"Voice pause: {error}", "evidence": folder.name}
    finally:
        app.close()
