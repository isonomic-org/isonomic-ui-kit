# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later

"""C12 Interaction states: hover, pressed, cursor, focus, disabled and keyboard
for every interactive part of a story, on every platform the driver runs on.

qa_driver.py calls `run` for every story after C6, in a fresh window at 960 px
in the light theme. Nothing here needs a script: the parts come from the
accessibility tree, so a new story is covered the day it lands.

For each part on screen (buttons, links, checkboxes, switches, radios, tabs,
menu items, fields, sliders, and the rows, cells and headers of tables and
data grids, a few of each kind), it

- reads the cursor over the part (cursor_probe.py) against the cursor over an
  empty spot, which is the arrow;
- hovers it and compares the part's pixels with its rest look;
- presses it without releasing, compares again, then leaves before letting go
  so the press never becomes a click;
- for a part the platform reports as disabled, expects none of that: no hover,
  no press, the arrow, and no Tab stop.

Then it walks the Tab stops and activates each one from the keyboard (Enter,
Space, typing or an arrow, by role) and expects the screen to answer.

The verdicts follow docs/design-language.md (Cursor, Focus, States). They are
warnings, like C2, C3, C6 and C9: each is a lead to confirm on the saved strip
before a defect is filed. Results go to results.json under "interaction".
"""
from __future__ import annotations

import os
from pathlib import Path

FACETS = ("hover", "pressed", "cursor", "focus", "disabled", "keyboard")
ACTION = {"push button", "button", "toggle button", "link", "menu item", "menuitem", "page tab", "tab",
          "summary", "split button", "menu button", "disclosure triangle"}
CHOICE = {"check box", "checkbox", "radio button", "radio", "switch", "check menu item", "radio menu item",
          "option", "list item", "listitem", "tree item", "treeitem"}
TEXT = {"entry", "text", "textbox", "password text", "searchbox", "textarea", "input", "editbar",
        "text input", "multiline text input"}
INPUT = {"combo box", "combobox", "slider", "spin button", "spinbutton", "scroll bar", "color chooser",
         "date editor", "dial"}
# The pieces of tables and data grids: one sampled per kind is enough to cover the piece.
GRID = {"table cell", "cell", "grid cell", "column header", "row header", "table column header",
        "table row header", "table row", "row"}
MAX_PARTS = int(os.environ.get("QA_INTERACTION_PARTS", "24"))
PER_ROLE = {"grid": 3, "choice": 6, "action": 12, "text": 4, "input": 4}
MAX_KEYS = int(os.environ.get("QA_INTERACTION_KEYS", "12"))
# A part "changed" when more than this share of its pixels moved by more than NOTICEABLE (0-255).
NOTICEABLE = 6
CHANGED_FRAC = 0.01
ORDER = {"n/a": 0, "info": 1, "pass": 2, "warn": 3, "fail": 4}


# Role names that differ between accessibility API versions and platforms:
# newer AT-SPI says "button" where older AT-SPI and the Windows probe say
# "push button". A script may use either.
ROLE_ALIASES = {"push button": "button"}


def same_role(a: str | None, b: str | None) -> bool:
    """Whether two platform role names mean the same role."""
    def norm(r: str | None) -> str:
        r = (r or "").lower()
        return ROLE_ALIASES.get(r, r)
    return norm(a) == norm(b)


def kind_of(role: str) -> str | None:
    r = (role or "").lower()
    for name, roles in (("action", ACTION), ("choice", CHOICE), ("text", TEXT), ("input", INPUT), ("grid", GRID)):
        if r in roles:
            return name
    return None


def disabled(n: dict) -> bool:
    states = n.get("states") or []
    return bool(states) and "enabled" not in states and "sensitive" not in states


def pick_parts(nodes: list[dict], width: int, height: int, clipped=None) -> list[dict]:
    """Interactive parts inside the window, a few of each role, top to bottom."""
    seen, per, out = set(), {}, []
    nodes = [n for n in nodes if isinstance(n, dict)]
    for n in sorted(nodes, key=lambda n: (n.get("y") or 0, n.get("x") or 0)):
        k = kind_of(n.get("role", ""))
        if k is None:
            continue
        box = [n.get(key) for key in ("x", "y", "w", "h")]
        if any(v is None for v in box):
            # Where it is is not known: never press at 0, 0 instead.
            continue
        x, y, w, h = box
        if w < 4 or h < 4:
            continue
        if x < 0 or y < 0 or x + w > width or y + h > height:
            # Keep clipped controls separate so they cannot crowd visible
            # samples out of the per-role or total budget.
            if clipped is not None:
                clipped.append({**n, "kind": k, "disabled": disabled(n)})
            continue
        box = (x, y, w, h)
        if box in seen:
            continue
        role = (k, n.get("role"), disabled(n))
        if per.get(role, 0) >= PER_ROLE.get(k, 4):
            continue
        seen.add(box)
        per[role] = per.get(role, 0) + 1
        out.append({**n, "kind": k, "disabled": disabled(n)})
    return out[:MAX_PARTS]


def crop(img, p: dict, scale: float, pad: int = 2):
    if img is None:
        return None
    x0, y0 = max(int(p["x"]) - pad, 0), max(int(p["y"]) - pad, 0)
    x1, y1 = min(int(p["x"] + p["w"]) + pad, img.width), min(int(p["y"] + p["h"]) + pad, img.height)
    return img.crop((x0, y0, x1, y1)) if x1 > x0 and y1 > y0 else None


def moved(a, b, *, luminance_only=False) -> float:
    """Share of pixels that differ noticeably between two crops of the same box."""
    from PIL import ImageChops
    if a is None or b is None or a.size != b.size:
        return 0.0
    delta = ImageChops.difference(a, b)
    if luminance_only:
        strength = delta.convert("L")
    else:
        # A tint can change noticeably in one channel but average below the cutoff.
        red, green, blue = delta.convert("RGB").split()
        strength = ImageChops.lighter(ImageChops.lighter(red, green), blue)
    d = strength.point(lambda v: 255 if v > NOTICEABLE else 0)
    return d.histogram()[255] / max(1, a.width * a.height)


def screen_changed(a, b) -> bool:
    from PIL import ImageChops
    return a is not None and b is not None and ImageChops.difference(a, b).getbbox() is not None


def centre(p: dict, scale: float) -> tuple[int, int]:
    return round((p["x"] + p["w"] / 2) / scale), round((p["y"] + p["h"] / 2) / scale)


def in_frame(img, p):
    if img is None or not p or any(p.get(k) is None for k in ("x", "y", "w", "h")):
        return False
    return (p["w"] > 0 and p["h"] > 0 and 0 <= p["x"] <= img.width - p["w"]
            and 0 <= p["y"] <= img.height - p["h"])


def painted(img, part):
    """Platform bounds can extend past a nested viewport into blank space."""
    if not in_frame(img, part):
        return False
    tile = crop(img, part, 1, pad=0)
    return any(high - low > NOTICEABLE for low, high in tile.convert("RGB").getextrema())


def same_bounds(a, b):
    return bool(a and b and all(a.get(k) == b.get(k) for k in ("x", "y", "w", "h")))


def reacquire(nodes, part):
    return resolve_part(nodes, part)[0]


def resolve_part(nodes, part):
    matches = [n for n in nodes if n and same_role(n.get("role"), part["role"])
               and n.get("name") == part.get("name") and disabled(n) == disabled(part)
               and (not part.get("id") or n.get("id") == part["id"])]
    if not matches:
        return None, "missing bounds"
    if len(matches) > 1:
        return None, "ambiguous bounds"
    return {**matches[0], "kind": kind_of(part["role"]), "disabled": disabled(part)}, None


def reveal(app, part, parts, img, scale, park):
    """Scroll over a painted peer in the same column, never over the blank target."""
    if not in_frame(img, part):
        return None, img, False
    peers = [p for p in parts if same_role(p["role"], part["role"]) and p["y"] < part["y"]
             and p["x"] <= part["x"] + part["w"] / 2 < p["x"] + p["w"] and painted(img, p)]
    if not peers:
        return None, img, False
    anchor = max(peers, key=lambda p: p["y"])
    x, y = centre(anchor, scale)
    distance = max(1, round((part["y"] - anchor["y"]) / scale))
    app.send(f"scroll {x} {y} 0 -{distance}")
    # The wheel event can leave the gallery hovering the newly exposed
    # control even when the platform pointer is elsewhere.
    app.send(f"move {park[0]} {park[1]}")
    if not app.settle():
        return None, None, True
    fresh = reacquire(app.atspi(), part)
    img = app.grab()
    if fresh and painted(img, fresh) and fresh["y"] < part["y"]:
        return fresh, img, True
    return None, img, True


def cursor_is(cur: str, rest: str, want: str) -> str:
    """pass, warn or info for a cursor reading.

    Readings the probe cannot name ("other:...") are judged against the cursor
    over an empty spot: the same fingerprint is the arrow, a different one is
    "not the arrow", which passes for any `want` but the arrow.
    """
    if cur == "unknown" or rest == "unknown" and cur.startswith("other:"):
        return "info"
    shown = "arrow" if cur == rest else cur
    if shown.startswith("other:"):
        return "warn" if want == "arrow" else "pass"
    return "pass" if shown == want or want == "not_arrow" and shown != "arrow" else "warn"


def judge_part(p: dict, cur: str, rest_cursor: str, hover: float, press: float, press_from_hover: float) -> dict:
    """Facet verdicts for one part: {"hover": (status, note), ...}.

    `hover` and `press` are how far the part moved from its rest look,
    `press_from_hover` how far the press moved it from the hover look.
    """
    k, name = p["kind"], (p.get("name") or p.get("role") or "")[:40]
    v: dict[str, tuple[str, str]] = {}
    hovered, pressed = hover > CHANGED_FRAC, press > CHANGED_FRAC
    shown = "arrow" if cur == rest_cursor else cur
    if p["disabled"]:
        bad = [s for s, b in (("answers the hover", hovered), ("answers a press", pressed)) if b]
        c = cursor_is(cur, rest_cursor, "arrow")
        if c == "warn":
            bad.append(f"shows {shown}, not the arrow")
        v["disabled"] = ("warn" if bad else "pass", f"disabled {name!r} " + ", ".join(bad) if bad else "")
        return v
    want = {"action": "pointing_hand", "choice": "pointing_hand", "text": "ibeam", "input": "not_arrow"}.get(k)
    if want:
        c = cursor_is(cur, rest_cursor, want)
        v["cursor"] = (c, f"{name!r} shows {shown}, not {want.replace('_', ' ')}" if c == "warn" else "")
    else:
        v["cursor"] = ("info", "")
    if k in ("action", "choice", "text"):
        v["hover"] = ("pass", "") if hovered else ("warn", f"no hover state on {name!r}")
        distinct = press_from_hover > CHANGED_FRAC if hovered else pressed
        v["pressed"] = ("pass", "") if distinct else ("warn", f"no pressed state on {name!r}")
        if not hovered and not pressed and shown == "arrow" and k != "text":
            v["disabled"] = ("warn", f"{name!r} looks disabled (no hover, no press, the arrow) "
                                     "but is not reported disabled")
    else:
        selectable = bool(p.get("actions")) or "selectable" in (p.get("states") or [])
        if k == "grid" and selectable and not hovered:
            v["hover"] = ("warn", f"selectable {p.get('role')} {name!r} has no hover state")
        else:
            v["hover"] = ("pass" if hovered else "info", "")
        v["pressed"] = ("pass" if pressed else "info", "")
    return v


ACTIVATE = (("checkbox", "space"), ("check box", "space"), ("switch", "space"), ("radio", "space"),
            ("toggle", "space"), ("slider", "Right"), ("spin", "Up"), ("textinput", "type"),
            ("text input", "type"), ("passwordinput", "type"), ("textbox", "type"), ("entry", "type"),
            ("searchbox", "type"),
            ("combobox", "Down"), ("combo box", "Down"), ("button", "Return"), ("link", "Return"),
            ("menuitem", "Return"), ("menu item", "Return"), ("tab", "Return"), ("treeitem", "Return"),
            ("tree item", "Return"), ("listitem", "Return"), ("list item", "Return"), ("option", "Return"),
            ("row", "Return"), ("cell", "Return"), ("header", "Return"))


def activation_key(role: str) -> str | None:
    r = (role or "").lower()
    return next((k for name, k in ACTIVATE if name in r), None)


def worst(*s: str) -> str:
    return max(s, key=lambda v: ORDER.get(v, 0)) if s else "n/a"


def walk_to_stop(app, focused, i):
    app.key("Escape")
    app.send("blur")
    # Gallery commands and native keys arrive on separate queues. Wait for
    # each focus change to reach a frame before sending the next key.
    ready = app.ping()
    if ready:
        app.send("tabstart")
        ready = app.ping()
    for _ in range(i):
        if not ready:
            break
        app.key("Tab", settle=False)
        ready = app.ping()
    app.settle()
    return ready, focused(app) if ready else None


def focused_selection(app, target):
    """Require the same uniquely identifiable control and a single focus owner."""
    if not target.get("label") or not isinstance((target.get("aria") or {}).get("selected"), bool):
        return None
    tree = app.tree()
    # Different meters can reuse the same row ID. A tree key alone can also
    # refer to a different control after a layout change.
    matches = [n for n in tree if all(n.get(k) == target.get(k)
                                      for k in ("role", "label", "element_id"))]
    if len(matches) != 1 or matches[0].get("key") != target.get("key"):
        return None
    if not matches[0].get("focused") or sum(bool(n.get("focused")) for n in tree) != 1:
        return None
    selected = (matches[0].get("aria") or {}).get("selected")
    return selected if isinstance(selected, bool) else None


def keyboard(app, focused, stops: int, expected=(), *, reopen=None) -> list[dict]:
    """Activate each Tab stop from the keyboard, from a fresh walk each time."""
    rows = []
    mutated = False
    for i in range(min(stops, MAX_KEYS)):
        if i and reopen is not None:
            # Activation can remove a stop and shift every later C6 ordinal.
            if not app.alive():
                break
            tree = app.tree()
            count = tree[0].get("frame", {}).get("tab_stop_count") if tree else None
            if not app.alive():
                break
            if count is not None and count != stops:
                app = reopen()
                mutated = False
                if not app.alive():
                    break
        ready, f = walk_to_stop(app, focused, i)
        target = expected[i] if i < len(expected) else ""
        # An earlier activation can change labels without changing the count.
        # Replay once on a clean window, then apply the same exact label guard.
        if mutated and reopen is not None and f and target and f.get("label") != target:
            app = reopen()
            mutated = False
            if not app.alive():
                break
            ready, f = walk_to_stop(app, focused, i)
        if not f or (target and f.get("label") != target):
            actual = (f.get("label") or f.get("element_id")) if f else None
            note = f"stop {i + 1}: expected {target or 'focus'!r}, reached {actual!r}"
            rows.append({"n": i + 1, "name": target, "role": None, "status": "warn",
                         "note": note if ready else f"focus timed out at stop {i + 1}"})
            continue
        key = activation_key(f.get("role", ""))
        name = (f.get("label") or f.get("element_id") or f.get("role") or "")[:40]
        if key is None:
            rows.append({"n": i + 1, "name": name, "role": f.get("role"), "status": "info", "note": "no activation key"})
            continue
        selected = focused_selection(app, f)
        before = app.grab()
        if key == "type":
            app.type("a")
        else:
            app.key(key)
        after = app.grab()
        ok = screen_changed(before, after)
        what = "typing" if key == "type" else key
        status = "pass" if ok else "warn"
        note = "" if ok else f"{what} on {name!r} changes nothing on screen"
        radio = (f.get("role") or "").lower() in ("radiobutton", "radio button", "radio")
        current = None
        if (radio or not ok) and selected is not None and app.alive():
            current = focused_selection(app, f)
        if radio:
            if selected is False and current is True:
                status, note = "pass", f"{what} selected {name!r}"
            elif selected is True and current is True:
                status, note = "info", "already selected radio remains selected"
            elif selected is True and current is False:
                status, note = "warn", f"{what} deselected {name!r}"
            else:
                status, note = "warn", f"{what} did not confirm selection of {name!r}"
        elif current is not None and current != selected:
            status, note = "pass", f"{what} changed selection from {selected} to {current}"
        mutated = mutated or ok or (current is not None and current != selected)
        rows.append({"n": i + 1, "name": name, "role": f.get("role"), "key": what,
                     "status": status, "note": note})
        if key == "type":
            app.key("BackSpace")
        if not app.alive():
            break
    return rows


def save_strip(crops: list, dest: Path) -> str | None:
    from PIL import Image
    crops = [c for c in crops if c is not None]
    if not crops:
        return None
    w, h = sum(c.width for c in crops) + 4 * len(crops), max(c.height for c in crops)
    sheet = Image.new("RGB", (w, h), (255, 0, 255))
    x = 0
    for c in crops:
        sheet.paste(c, (x, 0))
        x += c.width + 4
    dest.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(dest)
    return dest.name


def run(open_app, focused, kb: dict, out: Path, width: int, height: int) -> dict:
    """C12 for one story. `open_app()` opens a fresh window; `kb` is C6's walk."""
    holder = {"app": open_app()}
    try:
        return _run(holder, open_app, focused, kb, out, width, height)
    finally:
        if "app" in holder:
            holder["app"].close()


def unreachable(part, reason):
    note = f"{part.get('name') or part['role']!r} unreachable: could not verify target at center ({reason})"
    facets = ("disabled",) if part["disabled"] else ("hover", "pressed", "cursor")
    return {"name": part.get("name") or "", "role": part["role"], "kind": part["kind"],
            "disabled": part["disabled"], "unreachable": True, "reason": reason, "strip": None,
            "facets": {f: {"status": "warn", "note": note} for f in facets}}


def perimeter_feedback(part, unit, baseline, hovered, pad):
    """Require a painted rim that strengthens continuously on all four sides."""
    from PIL import ImageChops
    w, h = part["w"], part["h"]
    if (min(w, h) < 12 * unit or not painted(baseline, part) or not painted(hovered, part)
            or baseline.size != hovered.size):
        return False
    rest = crop(baseline, part, unit, pad)
    hover = crop(hovered, part, unit, pad)
    if rest.size != (w + 2 * pad, h + 2 * pad):
        return False

    # Leave room for rounded corners and the soft tail of a shadow. Neither
    # the interior nor the surrounding guard may change noticeably.
    delta = ImageChops.difference(rest, hover)
    right, bottom = pad + w, pad + h
    inset = 2 * unit
    interior = (pad + inset, pad + inset, right - inset, bottom - inset)
    if any(high > NOTICEABLE for _, high in delta.crop(interior).getextrema()):
        return False
    delta.paste(0, (pad - inset, pad - inset, right + inset, bottom + inset))
    if any(high > NOTICEABLE for _, high in delta.getextrema()):
        return False

    # A hairline can lie just inside or outside the accessibility bounds.
    # Sample the middle half of each side, excluding the rounded ends.
    before, after = rest.convert("L"), hover.convert("L")

    def stronger(edge, inside):
        a, b = before.crop(edge), after.crop(edge)
        face = before.crop(inside)
        for light, mid, dark in ((face, a, b), (b, a, face)):
            if (ImageChops.subtract(light, mid).getextrema()[0] > NOTICEABLE
                    and ImageChops.subtract(mid, dark).getextrema()[0] > NOTICEABLE):
                return True
        return False

    for vertical, end, length in ((True, right, h), (False, bottom, w)):
        lo, hi = pad + length // 4, pad + length - length // 4

        def line(pos):
            return (pos, lo, pos + 1, hi) if vertical else (lo, pos, hi, pos + 1)

        for edge, direction in ((pad, 1), (end - 1, -1)):
            inside = line(edge + direction * inset)
            if not any(stronger(line(edge + direction * offset), inside)
                       for offset in range(-unit, unit)):
                return False
    return True


def exact_target(part, node):
    return (isinstance(node, dict) and (node.get("id") or "") == (part.get("id") or "")
            and same_bounds(part, reacquire([node], part)))


def repeat_perimeter(app, part, scale, baseline, hovered, park):
    unit = max(1, round(scale))
    pad = 6 * unit
    if not perimeter_feedback(part, unit, baseline, hovered, pad):
        return False
    for point, expected in ((park, baseline), (centre(part, scale), hovered)):
        if app.hover_at(*point) is False:
            return False
        frame = app.grab()
        if (frame is None or frame.size != expected.size
                or crop(frame, part, scale, pad) != crop(expected, part, scale, pad)
                or not exact_target(part, reacquire(app.atspi(), part))):
            return False
    hit = app.hit_target(*centre(part, scale))
    return exact_target(part, hit)


def action_rejection(app, part, scale, baseline, hovered, park=None) -> str | None:
    # Accessibility bounds can extend beyond a nested clip. Require both a
    # matching hit and a local response around the actual rounded input point.
    x, y = centre(part, scale)
    hit = getattr(app, "hit_target", None)
    node = hit(x, y) if callable(hit) else None
    if not isinstance(node, dict) or not same_bounds(part, reacquire([node], part)):
        return "hit mismatch"
    fresh, reason = resolve_part(app.atspi(), part)
    if reason:
        return reason
    if not same_bounds(part, fresh):
        return "stale bounds"
    if part["disabled"]:
        return None
    cx, cy = round(x * scale), round(y * scale)
    # Text may cover the exact pixel. Check the central row and column,
    # keeping both samples inside the control.
    rx, ry = int(part["w"] / 4), int(part["h"] / 4)
    for dx, dy, axis in ((rx, 0, "horizontal"), (0, ry, "vertical")):
        line = {"x": cx - dx, "y": cy - dy, "w": 2 * dx + 1, "h": 2 * dy + 1}
        before = crop(baseline, line, scale, 0)
        after = crop(hovered, line, scale, 0)
        if before is None or after is None or before.size != after.size:
            return "missing tile"
        if moved(before, after, luminance_only=True) <= CHANGED_FRAC:
            if (park is not None and (part.get("id") or part.get("name"))
                    and exact_target(part, node) and exact_target(part, fresh)
                    and repeat_perimeter(app, part, scale, baseline, hovered, park)):
                return None
            return f"missing {axis} response"
    return None


def _run(holder, open_app, focused, kb, out, width, height):
    app = holder["app"]
    scale = getattr(app, "scale", 1.0) or 1.0
    park = (width - 4, height - 4)
    rest_cursor = app.cursor_at(*park)
    clipped = []
    parts = pick_parts(app.atspi(), round(width * scale), round(height * scale), clipped)
    rows, restarts = [], 0

    def reopen():
        nonlocal app, restarts
        holder.pop("app").close()
        app = holder["app"] = open_app()
        restarts += 1
        return app

    scrolled = False
    for i, original in enumerate(parts):
        nodes = app.atspi() if scrolled else None
        p, reason = resolve_part(nodes, original) if scrolled else (original, None)
        baseline = app.grab()
        for attempt in range(2):
            if not p:
                break
            if not in_frame(baseline, p):
                reason = "missing tile"
                p = None
                break
            if p["kind"] != "action" or painted(baseline, p):
                x, y = centre(p, scale)
                rest = crop(baseline, p, scale)
                cur = app.cursor_at(x, y)
                hovered = app.grab()
                hover = crop(hovered, p, scale)
                if p["kind"] != "action":
                    break
                reason = action_rejection(app, p, scale, baseline, hovered, park)
                if reason is None:
                    break
                app.hover_at(*park)
            else:
                reason = "unpainted tile"
            if attempt:
                p = None
                break
            peers = pick_parts(nodes, baseline.width, baseline.height) if scrolled else parts
            p, baseline, attempted = reveal(app, p, peers, baseline, scale, park)
            scrolled |= attempted
        if not p:
            rows.append(unreachable(original, reason))
            continue
        app.send(f"down {x} {y}")
        app.settle()
        press = crop(app.grab(), p, scale)
        app.send(f"move {park[0]} {park[1]}")
        app.send(f"up {park[0]} {park[1]}")
        app.hover_at(*park)
        h, pr = moved(rest, hover), moved(rest, press)
        verdicts = judge_part(p, cur, rest_cursor, h, pr, moved(hover, press))
        row = {"name": (p.get("name") or "")[:60], "role": p.get("role"), "kind": p["kind"],
               "disabled": p["disabled"], "cursor": cur, "hover_change": round(h, 3), "press_change": round(pr, 3),
               "facets": {f: {"status": s, "note": n} for f, (s, n) in verdicts.items()},
               "strip": save_strip([rest, hover, press], out / "shots" / f"c12-part-{i:02d}.png")}
        rows.append(row)
        # A press that opened something or changed a value leaves the story changed: undo it.
        if screen_changed(baseline, app.grab()):
            app.key("Escape")
            app.hover_at(*park)
            if screen_changed(baseline, app.grab()) and restarts < 6:
                reopen()
                app.hover_at(*park)
                scrolled = False
        if not app.alive():
            break
    exited = not app.alive()
    stops = (kb or {}).get("tab_stops", 0) or 0
    keys = []
    if stops and not exited:
        keys = keyboard(app, focused, stops, kb.get("sequence_labels", ()), reopen=reopen)
    rows.extend(unreachable(p, "outside frame") for p in clipped)
    res = summarise(rows, keys, kb or {}, parts)
    res["restarts"] = restarts
    if exited or not app.alive():
        # Hovering or pressing a part must never bring the story down.
        res["status"] = "fail"
        res["note"] = "the story exited during the interaction check (see gallery.log); " + res["note"]
    return res


def summarise(rows: list[dict], keys: list[dict], kb: dict, parts: list[dict]) -> dict:
    facets: dict[str, dict] = {}
    for f in ("hover", "pressed", "cursor", "disabled"):
        items = [(r["facets"][f]["status"], r["facets"][f]["note"]) for r in rows if f in r["facets"]]
        st = worst(*(s for s, _ in items)) if items else "n/a"
        warns = [n for s, n in items if s == "warn"]
        note = "; ".join(warns[:4]) + (f" (+{len(warns) - 4} more)" if len(warns) > 4 else "")
        if not note:
            empty = "no disabled parts in this story" if f == "disabled" else "no interactive parts on screen"
            note = f"{len(items)} part(s) checked" if items else empty
        facets[f] = {"status": st, "note": note}
    # Focus: C6's walk, plus no disabled part may take a Tab stop.
    reached = set(kb.get("reached_labels") or [])
    in_tab = [r["name"] for r in rows if r["disabled"] and r["name"] and r["name"] in reached]
    stops = kb.get("tab_stops", 0) or 0
    fst = "n/a" if not stops else ("warn" if kb.get("no_visible_change") or in_tab else "pass")
    fnote = "; ".join(x for x in [
        ("no visible focus on " + ", ".join(map(str, kb["no_visible_change"][:4]))) if kb.get("no_visible_change") else "",
        ("disabled part(s) take a Tab stop: " + ", ".join(in_tab[:4])) if in_tab else ""] if x)
    facets["focus"] = {"status": fst, "note": fnote or (f"focus visible on all {stops} stop(s)" if stops else
                                                        "no tab stops in this story")}
    kst = worst(*(k["status"] for k in keys)) if keys else "n/a"
    kwarn = [k["note"] for k in keys if k["status"] == "warn"]
    facets["keyboard"] = {"status": kst, "note": "; ".join(kwarn[:4]) or (
        f"{len(keys)} stop(s) answer the keyboard" if keys else "no tab stops to activate")}
    overall = worst(*(v["status"] for v in facets.values()))
    status = overall if overall in ("warn", "fail") else ("pass" if overall == "pass" else "info")
    notes = [f"{f}: {facets[f]['note']}" for f in FACETS if facets[f]["status"] == "warn"]
    return {"status": status, "facets": facets, "parts": rows, "keyboard": keys,
            "checked_parts": sum(not r.get("unreachable") for r in rows),
            "note": "; ".join(notes) or f"{len(parts)} part(s) and {len(keys)} tab stop(s): every state answers"}
