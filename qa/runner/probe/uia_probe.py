# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later

"""Windows counterpart of atspi_probe.py and ax_probe.py: reads the QA gallery's
accessibility tree through UI Automation and finds its window for capture.

Usage (needs the `uiautomation` Python package for `tree` and `action`):
  uia_probe.py tree <pid>              -> JSON list of nodes, same fields as atspi_probe.py
  uia_probe.py window <pid>            -> {"id": <window handle>, "x", "y", "w", "h", "scale"}
  uia_probe.py action <pid> <id|label> [action-name]

`window` gives the client area in physical screen pixels, so a capture of that
box is the content without the title bar. Node boxes stay in device pixels,
relative to the client area, matching the capture. Roles use the Linux
probe's names, so specs and the parity matcher see the same words everywhere.
"""
import ctypes
import json
import sys
from ctypes import wintypes

# UI Automation control types to the role names the Linux probe reports.
ROLES = {
    "ButtonControl": "push button",
    "CheckBoxControl": "check box",
    "RadioButtonControl": "radio button",
    "HyperlinkControl": "link",
    "ListControl": "list box",
    "ListItemControl": "list item",
    "TreeControl": "tree",
    "TreeItemControl": "tree item",
    "TableControl": "table",
    "DataGridControl": "table",
    "DataItemControl": "table cell",
    "GroupControl": "panel",
    "PaneControl": "panel",
    "CustomControl": "panel",
    "TextControl": "label",
    "EditControl": "entry",
    "DocumentControl": "text",
    "ComboBoxControl": "combo box",
    "MenuControl": "menu",
    "MenuBarControl": "menu bar",
    "MenuItemControl": "menu item",
    "SliderControl": "slider",
    "SpinnerControl": "spin button",
    "ProgressBarControl": "progress bar",
    "TabControl": "page tab list",
    "TabItemControl": "page tab",
    "ToolBarControl": "tool bar",
    "ImageControl": "image",
    "ScrollBarControl": "scroll bar",
    "WindowControl": "frame",
    "HeaderControl": "heading",
    "SeparatorControl": "separator",
    "SplitButtonControl": "push button",
    "ToolTipControl": "tool tip",
}

user32 = ctypes.windll.user32 if sys.platform == "win32" else None


def dpi_aware():
    # Per-monitor aware v2, so every box is in physical pixels.
    try:
        user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
    except (AttributeError, OSError):
        pass


def hwnds(pid: int) -> list[int]:
    found: list[int] = []
    proc = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)

    def cb(hwnd, _):
        owner = wintypes.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value == pid and user32.IsWindowVisible(hwnd):
            found.append(hwnd)
        return True

    user32.EnumWindows(proc(cb), 0)
    return found


def client_rect(hwnd: int) -> dict:
    """The client area in physical screen pixels."""
    r = wintypes.RECT()
    user32.GetClientRect(hwnd, ctypes.byref(r))
    p = wintypes.POINT(0, 0)
    user32.ClientToScreen(hwnd, ctypes.byref(p))
    try:
        scale = user32.GetDpiForWindow(hwnd) / 96.0
    except (AttributeError, OSError):
        scale = 1.0
    return {"id": int(hwnd), "x": p.x, "y": p.y, "w": r.right - r.left, "h": r.bottom - r.top, "scale": scale}


def window(pid: int) -> dict | None:
    best = None
    for h in hwnds(pid):
        cand = client_rect(h)
        if best is None or cand["w"] * cand["h"] > best["w"] * best["h"]:
            best = cand
    return best


def node(el, depth: int, origin: dict) -> dict:
    r = el.BoundingRectangle
    # Both tree walks and point hits use UIA screen pixels. Only the driver
    # converts a client point to logical coordinates for gallery input.
    x, y = r.left - origin["x"], r.top - origin["y"]
    w, h = r.right - r.left, r.bottom - r.top
    states = []
    if el.HasKeyboardFocus:
        states.append("focused")
    if el.IsEnabled:
        states.append("enabled")
    if el.IsKeyboardFocusable:
        states.append("focusable")
    actions = []
    for name, getter, label in (("Invoke", "GetInvokePattern", "click"), ("Toggle", "GetTogglePattern", "toggle"),
                                ("ExpandCollapse", "GetExpandCollapsePattern", "expand or contract"),
                                ("SelectionItem", "GetSelectionItemPattern", "select")):
        try:
            pat = getattr(el, getter)()
        except Exception:  # noqa: BLE001 (a pattern the element lacks)
            pat = None
        if not pat:
            continue
        actions.append(label)
        if name == "Toggle" and getattr(pat, "ToggleState", 0) == 1:
            states.append("checked")
        if name == "SelectionItem" and getattr(pat, "IsSelected", False):
            states.append("selected")
        if name == "ExpandCollapse" and getattr(pat, "ExpandCollapseState", 0) == 1:
            states.append("expanded")
    ctype = el.ControlTypeName
    return {
        "id": el.AutomationId or "",
        "role": ROLES.get(ctype, ctype.removesuffix("Control").lower()),
        "uia_role": ctype,
        "name": el.Name or "",
        "description": el.HelpText or "",
        "x": x, "y": y, "w": w, "h": h,
        "states": states,
        "actions": actions,
        "attrs": {},
        "depth": depth,
    }


def walk(el, depth: int, origin: dict, out: list):
    if depth > 64:
        return
    # An element can go away while the tree is read (a story redrawing):
    # skip it and what is under it rather than lose the whole tree.
    try:
        out.append(node(el, depth, origin))
        children = el.GetChildren()
    except Exception:  # noqa: BLE001 (any platform error on a vanished element)
        return
    for child in children:
        walk(child, depth + 1, origin, out)


def root(pid: int):
    import uiautomation as auto  # noqa: PLC0415 (Windows only)
    win = window(pid)
    if not win:
        return None, None
    return auto.ControlFromHandle(win["id"]), win


def main(argv: list[str]) -> int:
    if len(argv) < 3:
        print(__doc__, file=sys.stderr)
        return 2
    dpi_aware()
    cmd, pid = argv[1], int(argv[2])
    if cmd == "window":
        print(json.dumps(window(pid)))
        return 0
    el, win = root(pid)
    if el is None:
        print(json.dumps([] if cmd == "tree" else {"ok": False, "error": "no window"}))
        return 1
    if cmd == "tree":
        out: list[dict] = []
        walk(el, 0, win, out)
        if out:
            out[0]["name"] = out[0]["name"] or "qa-gallery"
        print(json.dumps(out))
        return 0
    if cmd == "action":
        target, want = argv[3], (argv[4] if len(argv) > 4 else None)
        stack = [(el, 0)]
        while stack:
            cur, depth = stack.pop()
            n = node(cur, depth, win)
            if target in (n["id"], n["name"]) and n["actions"]:
                act = want if want in n["actions"] else n["actions"][0]
                getter = {"click": "GetInvokePattern", "toggle": "GetTogglePattern",
                          "expand or contract": "GetExpandCollapsePattern", "select": "GetSelectionItemPattern"}[act]
                pat = getattr(cur, getter)()
                fn = {"click": "Invoke", "toggle": "Toggle", "select": "Select"}.get(act)
                if fn:
                    getattr(pat, fn)()
                else:
                    (pat.Collapse if "expanded" in n["states"] else pat.Expand)()
                print(json.dumps({"ok": True, "node": n}))
                return 0
            stack.extend((c, depth + 1) for c in cur.GetChildren())
        print(json.dumps({"ok": False, "error": f"no node {target!r} with action {want!r}"}))
        return 1
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
