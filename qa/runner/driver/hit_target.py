# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later

"""Read the platform element at a gallery point with the probe interpreter."""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "probe"))


def hit_target(pid, x, y):
    if sys.platform == "darwin":
        import ax_probe
        ax = ax_probe.AX()
        app = ax.app(pid)
        origin = ax_probe.content_origin(ax, app)
        err, el = ax.A.AXUIElementCopyElementAtPosition(app, origin[0] + x, origin[1] + y, None)
        return None if err or el is None else ax_probe.node(ax, el, 0, origin)
    if sys.platform == "win32":
        import uia_probe
        uia_probe.dpi_aware()
        import uiautomation as auto
        win = uia_probe.window(pid)
        if win:
            el = auto.ControlFromPoint(win["x"] + x, win["y"] + y)
            if el and el.ProcessId == pid:
                return uia_probe.node(el, 0, win)
        return None

    import atspi_probe
    import pyatspi
    app = atspi_probe.find_app()
    if app is None or "qa-gallery" not in (app.name or "") or app.childCount != 1:
        return None
    el = app.getChildAtIndex(0)
    for depth in range(64):
        child = el.queryComponent().getAccessibleAtPoint(x, y, pyatspi.DESKTOP_COORDS)
        if child is None or child == el:
            return atspi_probe.node(el, depth)
        el = child
    return None


if __name__ == "__main__":
    print(json.dumps(hit_target(*map(int, sys.argv[1:]))))
