#!/usr/bin/env python3
# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later

"""QA driver for isonomic-ui component stories.

Runs each story in the QA gallery under a virtual X display, takes the
screenshots, reads the accessibility tree, plays the story's script and
writes one results JSON per component. `cargo run -p qa-runner -- ...` calls
this file; it can also be run directly with the system Python.

A slug names a story. A component of `crates/extra` has its file name as its
slug (`model-picker`). Every other gallery story has `base-` and its name
(`base-button`).

  qa_driver.py run <slug>... | --all  [--step N] [--out DIR] [--themes ..] [--widths ..]
  qa_driver.py list

How it sees and drives the app (no extra automation code inside the app):
  * screenshots: X window capture of the gallery window (software rendering)
  * input: real X pointer and keyboard events
  * structure: the app's own accessibility tree, dumped as JSON on request,
    and the same tree over the desktop accessibility bus for on-screen bounds
    and actions
"""
from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
import traceback
from collections import Counter
from pathlib import Path

import yaml
from PIL import Image, ImageChops, ImageOps, ImageStat

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import interaction  # noqa: E402 (beside this file)
import story_list  # noqa: E402 (beside this file)
QA = HERE.parent.parent  # qa/
REPO = QA.parent
STORIES_DIR = Path(os.environ.get("QA_STORIES_DIR", REPO / "crates/gallery/src/stories/extra"))
SCREENS_DIR = STORIES_DIR.parent / "screens"
COMPONENTS_DIR = REPO / "crates/extra/src"
BASE_DIR = REPO / "crates/component/src"
SCRIPTS_DIR = QA / "scripts"
GALLERY = Path(os.environ.get("QA_GALLERY", QA / ("target/debug/qa-gallery" + (".exe" if sys.platform == "win32" else ""))))
# On macOS the gallery runs on the real screen: windows are found and captured
# with the system tools, the tree comes from the accessibility API, and input
# goes through the gallery's own event dispatch.
MAC = sys.platform == "darwin"
# Windows works the same way, with UI Automation for the tree.
WIN = sys.platform == "win32"
NATIVE = MAC or WIN
PROBE = QA / ("runner/probe/ax_probe.py" if MAC else "runner/probe/uia_probe.py" if WIN
              else "runner/probe/atspi_probe.py")
CURSOR_PROBE = QA / "runner/probe/cursor_probe.py"
# The accessibility bindings are built for the system Python on Linux.
PY = os.environ.get("QA_PYTHON") or (sys.executable if NATIVE else next(
    (p for p in ("/usr/bin/python3.12", "/usr/bin/python3") if Path(p).exists()), sys.executable))
DISPLAY = os.environ.get("QA_DISPLAY", ":99")
# The virtual screen must hold the widest window at the largest scale tested:
# QA_SCREEN=4000x5200 for 1920 px at 2x.
SCREEN = tuple(int(v) for v in os.environ.get("QA_SCREEN", "1600x2600").split("x"))
THEMES = ["light", "dark"]
WIDTHS = [360, 960, 1440]
HEIGHT = int(os.environ.get("QA_HEIGHT", "2400"))

# Log lines that come from the virtual display, not from the component.
ENV_NOISE = [
    r"Found no xinput mouse pointers",
    r"DRI3",
    r"libEGL",
    r"system locale",
    r"SystemUIFont",
    r"zbus",
    r"portal",
    r"MESA",
    r"lavapipe",
    r"not a conformant vulkan implementation",
]


def log(*a):
    print(*a, file=sys.stderr, flush=True)


# ---------------------------------------------------------------- environment


def ensure_display():
    if NATIVE:
        return
    os.environ["DISPLAY"] = DISPLAY
    ok = subprocess.run(["xdpyinfo"], capture_output=True).returncode == 0 if shutil.which("xdpyinfo") else \
        subprocess.run(["xdotool", "getdisplaygeometry"], capture_output=True).returncode == 0
    if not ok:
        log(f"starting virtual display {DISPLAY}")
        subprocess.Popen(["Xvfb", DISPLAY, "-screen", "0", f"{SCREEN[0]}x{SCREEN[1]}x24", "-nolisten", "tcp"],
                         stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for _ in range(50):
            time.sleep(0.1)
            if subprocess.run(["xdotool", "getdisplaygeometry"], capture_output=True).returncode == 0:
                break
    # A window manager gives the gallery window an active state, which keyboard focus needs.
    if shutil.which("openbox") and subprocess.run(["pgrep", "-x", "openbox"], capture_output=True).returncode != 0:
        subprocess.Popen(["openbox"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1)
    geo = subprocess.run(["xdotool", "getdisplaygeometry"], capture_output=True, text=True).stdout.split()
    if geo and (int(geo[0]) < SCREEN[0] or int(geo[1]) < SCREEN[1]):
        log(f"warning: display is {geo[0]}x{geo[1]}; tall stories are cut at the screen edge")


def ensure_a11y():
    """The app only builds its accessibility tree once an assistive client asks.
    On macOS and Windows the probe asks itself, on every call."""
    if NATIVE:
        return
    if not os.environ.get("DBUS_SESSION_BUS_ADDRESS"):
        # Re-run inside a private session bus.
        os.execvp("dbus-run-session", ["dbus-run-session", "--", PY, *sys.argv])
    if os.environ.get("QA_A11Y_READY"):
        return
    subprocess.Popen(["/usr/libexec/at-spi-bus-launcher", "--launch-immediately"],
                     stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    for _ in range(50):
        r = subprocess.run(["gdbus", "call", "--session", "--dest", "org.a11y.Bus", "--object-path", "/org/a11y/bus",
                            "--method", "org.freedesktop.DBus.Properties.Set", "org.a11y.Status", "IsEnabled",
                            "<true>"], capture_output=True)
        if r.returncode == 0:
            break
        time.sleep(0.1)
    os.environ["QA_A11Y_READY"] = "1"


# ---------------------------------------------------------------- the app


FINDINGS_STORY = "findings-feed"
FINDINGS_SNAPSHOT = "ISONOMIC_UI_FINDINGS_SNAPSHOT"
ROUTER_STORY = "agent-router"
ROUTER_SNAPSHOT = "ISONOMIC_UI_ROUTER_SNAPSHOT"


class App:
    """One gallery process showing one story."""

    def __init__(self, slug: str, theme: str, width: int, out: Path, *,
                 interaction_sample: bool = False, findings_sample: bool = False):
        self.slug, self.theme, self.width, self.out = slug, theme, width, out
        self.stderr_path = out / "gallery.log"
        self.err = open(self.stderr_path, "ab")
        env = dict(os.environ, RUST_LOG=os.environ.get("RUST_LOG", "warn"), RUST_BACKTRACE="1")
        if interaction_sample and slug == ROUTER_STORY:
            env[ROUTER_SNAPSHOT] = "1"
        else:
            env.pop(ROUTER_SNAPSHOT, None)
        if findings_sample and slug == FINDINGS_STORY:
            env[FINDINGS_SNAPSHOT] = "1"
        else:
            env.pop(FINDINGS_SNAPSHOT, None)
        self.proc = subprocess.Popen([str(GALLERY), "--story", story_name(slug), "--theme", theme, "--width", str(width),
                                      "--height", str(HEIGHT)], stdin=subprocess.PIPE, stdout=subprocess.DEVNULL,
                                     stderr=self.err, env=env)
        self.wid = None
        self.scale, self.title_bar = 1.0, 0
        deadline = time.time() + 60
        while time.time() < deadline and self.proc.poll() is None:
            if NATIVE:
                r = subprocess.run([PY, "-I", str(PROBE), "window", str(self.proc.pid)], capture_output=True, text=True)
                try:
                    win = json.loads(r.stdout or "null")
                except json.JSONDecodeError:
                    win = None
                if win:
                    self.wid = str(win["id"])
                    break
            else:
                r = subprocess.run(["xdotool", "search", "--onlyvisible", "--pid", str(self.proc.pid)],
                                   capture_output=True, text=True)
                ids = r.stdout.split()
                if ids:
                    self.wid = ids[-1]
                    break
            time.sleep(0.2)
        self.settled_at_load = None
        if self.wid:
            info = self.window_info() or {}
            self.scale = float(info.get("scale") or 1.0)
        if self.wid and NATIVE:
            if MAC:
                self.title_bar = max(0, round((info.get("h", 0) - info.get("content_h", 0)) * self.scale))
            self.send(f"move {width - 4} {HEIGHT - 4}")
            t0 = time.time()
            ok = self.settle(timeout=6.0)
            self.settled_at_load = round(time.time() - t0, 2) if ok else None
        elif self.wid:
            subprocess.run(["xdotool", "windowmove", self.wid, "0", "0"], capture_output=True)
            subprocess.run(["xdotool", "windowactivate", "--sync", self.wid], capture_output=True, timeout=10)
            # Park the pointer in the window's bottom corner, away from the story.
            subprocess.run(["xdotool", "mousemove", "--window", self.wid, str(width - 4), str(HEIGHT - 4)],
                           capture_output=True)
            t0 = time.time()
            ok = self.settle(timeout=6.0)
            self.settled_at_load = round(time.time() - t0, 2) if ok else None

    def alive(self) -> bool:
        return self.proc.poll() is None

    def send(self, line: str):
        if not self.alive():
            return
        try:
            self.proc.stdin.write((line + "\n").encode())
            self.proc.stdin.flush()
        except BrokenPipeError:
            pass

    def ping(self, timeout=10.0) -> bool:
        path = self.out / ".ping"
        path.unlink(missing_ok=True)
        self.send(f"ping {path}")
        deadline = time.time() + timeout
        while time.time() < deadline:
            if path.exists():
                return True
            if not self.alive():
                return False
            time.sleep(0.03)
        return False

    settle_timeout = 4.0

    def settle(self, quiet=0.25, timeout=None):
        """Wait until two screenshots in a row match (animations at rest)."""
        self.ping()
        last = None
        deadline = time.time() + (timeout if timeout is not None else self.settle_timeout)
        while time.time() < deadline:
            img = self.grab()
            if img is not None and last is not None and not ImageChops.difference(img, last).getbbox():
                return True
            last = img
            time.sleep(quiet)
        return False

    def window_info(self) -> dict | None:
        """Window bounds, content size and scale factor, as the gallery sees them."""
        path = self.out / ".window.json"
        path.unlink(missing_ok=True)
        self.send(f"window {path}")
        for _ in range(100):
            if path.exists() and path.stat().st_size:
                try:
                    return json.loads(path.read_text())
                except json.JSONDecodeError:
                    pass
            time.sleep(0.05)
        return None

    def grab(self) -> Image.Image | None:
        if not self.wid or not self.alive():
            return None
        if MAC:
            # The window without its shadow, in device pixels, title bar cut off.
            tmp = self.out / ".grab.png"
            r = subprocess.run(["screencapture", "-x", "-o", "-l", self.wid, "-t", "png", str(tmp)],
                               capture_output=True)
            if r.returncode != 0 or not tmp.exists():
                return None
            img = Image.open(tmp).convert("RGB")
            return img.crop((0, self.title_bar, img.width, img.height)) if self.title_bar else img
        if WIN:
            # The client area only, in physical pixels.
            from PIL import ImageGrab
            sys.path.insert(0, str(PROBE.parent))
            import uia_probe
            uia_probe.dpi_aware()
            r = uia_probe.client_rect(int(self.wid))
            if r["w"] <= 0 or r["h"] <= 0:
                return None
            return ImageGrab.grab(bbox=(r["x"], r["y"], r["x"] + r["w"], r["y"] + r["h"]),
                                  all_screens=True).convert("RGB")
        r = subprocess.run(["import", "-window", self.wid, "png:-"], capture_output=True)
        if r.returncode != 0 or not r.stdout:
            return None
        from io import BytesIO
        return Image.open(BytesIO(r.stdout)).convert("RGB")

    def shot(self, name: str) -> Path | None:
        img = self.grab()
        if img is None:
            return None
        path = self.out / "shots" / f"{name}.png"
        path.parent.mkdir(parents=True, exist_ok=True)
        img.save(path)
        return path

    def set_theme(self, theme: str):
        self.theme = theme
        self.send(f"theme {theme}")
        self.settle()

    def set_width(self, width: int):
        self.width = width
        self.send(f"size {width} {HEIGHT}")
        self.settle()

    def tree(self) -> list[dict]:
        """The app's own accessibility tree (ids, roles, labels, focus)."""
        path = self.out / ".a11y.json"
        path.unlink(missing_ok=True)
        self.send(f"a11y {path}")
        for _ in range(100):
            if path.exists() and path.stat().st_size:
                try:
                    data = json.loads(path.read_text())
                    return flatten_tree(data)
                except json.JSONDecodeError:
                    pass
            time.sleep(0.05)
        return []

    def hit_target(self, x, y):
        """Hit-test logical input coordinates, returning device-pixel bounds."""
        if not MAC:
            x, y = round(x * self.scale), round(y * self.scale)
        try:
            result = subprocess.run([PY, "-I", str(HERE / "hit_target.py"), str(self.proc.pid), str(x), str(y)],
                                    capture_output=True, text=True, timeout=5, check=True)
            node = json.loads(result.stdout)
        except (OSError, subprocess.SubprocessError, json.JSONDecodeError):
            return None
        if MAC and node:
            for key in ("x", "y", "w", "h"):
                node[key] = round(node[key] * self.scale)
        return node

    def atspi(self) -> list[dict]:
        """The tree as the platform's accessibility API reports it, with boxes."""
        args = ["tree", str(self.proc.pid)] if NATIVE else ["tree"]
        try:
            r = subprocess.run([PY, "-I", str(PROBE), *args], capture_output=True, text=True, timeout=30)
        except subprocess.TimeoutExpired:
            print(f"{self.slug}: the accessibility probe timed out; reading the tree as empty", file=sys.stderr)
            return []
        try:
            data = json.loads(r.stdout)
        except json.JSONDecodeError:
            return []
        if not isinstance(data, list):
            return []
        # Boxes in device pixels, like the screenshots: the macOS API reports points.
        if MAC and self.scale != 1.0:
            for n in data:
                for k in ("x", "y", "w", "h"):
                    n[k] = round(n.get(k, 0) * self.scale)
        return data

    # -- input -----------------------------------------------------------
    def click_at(self, x: int, y: int):
        """(x, y) in logical pixels, as node_center gives them."""
        if not NATIVE and self.scale != 1.0:
            x, y = round(x * self.scale), round(y * self.scale)
        if NATIVE:
            self.send(f"move {x} {y}")
            self.send(f"click {x} {y}")
            return self.settle()
        subprocess.run(["xdotool", "mousemove", "--window", self.wid, str(x), str(y), "click", "1"])
        self.settle()

    def hover_at(self, x: int, y: int):
        if not NATIVE and self.scale != 1.0:
            x, y = round(x * self.scale), round(y * self.scale)
        if NATIVE:
            self.send(f"move {x} {y}")
            return self.settle()
        subprocess.run(["xdotool", "mousemove", "--window", self.wid, str(x), str(y)])
        self.settle()

    def cursor_at(self, x: int, y: int) -> str:
        """The pointer cursor shown at window point (x, y), in logical pixels, as a cursor_probe kind.

        On Linux the real pointer is moved there with xdotool; on macOS and
        Windows the probe moves it (CI machines only, QA_CURSOR_POINTER=1).
        """
        self.hover_at(x, y)
        args = ["read"]
        if MAC:
            info = self.window_info() or {}
            top = info.get("h", 0) - info.get("content_h", 0)
            args += ["--at", str(info.get("x", 0) + x), str(info.get("y", 0) + top + y)]
        elif WIN:
            sys.path.insert(0, str(PROBE.parent))
            import uia_probe
            uia_probe.dpi_aware()
            r = uia_probe.client_rect(int(self.wid))
            args += ["--at", str(r["x"] + x * self.scale), str(r["y"] + y * self.scale)]
        r = subprocess.run([PY, "-I", str(CURSOR_PROBE), *args], capture_output=True, text=True, timeout=30)
        try:
            reading = json.loads(r.stdout)
        except json.JSONDecodeError:
            return "unknown"
        return reading.get("cursor") or "unknown" if isinstance(reading, dict) else "unknown"

    def focus_window(self):
        if NATIVE:
            return
        subprocess.run(["xdotool", "windowfocus", "--sync", self.wid], capture_output=True)

    def key(self, *keys: str, settle=True):
        if NATIVE:
            for k in keys:
                self.send(f"key {gallery_key(k)}")
            if settle:
                self.settle()
            return
        self.focus_window()
        subprocess.run(["xdotool", "key", "--delay", "40", *keys])
        if settle:
            self.settle()

    def type(self, text: str):
        if NATIVE:
            self.send(f"type {text}")
            return self.settle()
        self.focus_window()
        subprocess.run(["xdotool", "type", "--delay", "20", text])
        self.settle()

    def frames(self, n=120) -> list[float]:
        path = self.out / ".frames.json"
        path.unlink(missing_ok=True)
        self.send(f"frames {path} {n}")
        for _ in range(400):
            if path.exists() and path.stat().st_size:
                try:
                    return json.loads(path.read_text())
                except json.JSONDecodeError:
                    pass
            time.sleep(0.05)
        return []

    def close(self):
        self.send("quit")
        try:
            self.proc.wait(5)
        except subprocess.TimeoutExpired:
            self.proc.kill()
            self.proc.wait(5)
        # Make sure the window is really gone before another one opens on top of it.
        for _ in range(0 if NATIVE else 50):
            if not self.wid or subprocess.run(["xdotool", "getwindowname", self.wid],
                                              capture_output=True).returncode != 0:
                break
            time.sleep(0.1)
        self.err.close()


# xdotool key names to the gallery's keystroke names.
GALLERY_KEYS = {"Down": "down", "Up": "up", "Left": "left", "Right": "right", "Return": "enter",
                "Enter": "enter", "space": "space", "Space": "space", "Escape": "escape", "Tab": "tab",
                "Home": "home", "End": "end", "shift+Tab": "shift-tab", "ISO_Left_Tab": "shift-tab",
                "BackSpace": "backspace", "Backspace": "backspace", "Delete": "delete", "PageUp": "pageup",
                "PageDown": "pagedown", "Prior": "pageup", "Next": "pagedown"}


def gallery_key(k: str) -> str:
    return GALLERY_KEYS.get(k, k.replace("+", "-").lower())


def flatten_tree(data) -> list[dict]:
    """Flatten the app's accessibility JSON into a list of nodes in tree order.

    The dump is {"root": key, "gpui_focus": ..., "frame": {...}, "nodes": {key: node}}
    where each node has element_id, aria {role, label, on_action, ...} and children keys.
    """
    if isinstance(data, list):
        data = data[0] if data else {}
    # JSON nulls read as absent, here and for each node's parts.
    data = data if isinstance(data, dict) else {}
    nodes = data.get("nodes") or {}
    focus = data.get("gpui_focus")
    out = []

    def walk(key, depth):
        n = nodes.get(key)
        if not isinstance(n, dict):
            return
        aria = n.get("aria") or {}
        out.append({"key": key, "element_id": n.get("element_id", ""), "role": aria.get("role", ""),
                    "label": aria.get("label") or aria.get("value") or "", "on_action": aria.get("on_action") or [],
                    "aria": aria, "view": n.get("view", ""), "depth": depth,
                    "focused": focus is not None and (focus == key or focus == n.get("element_id")
                                                      or (isinstance(focus, dict) and focus.get("node") == key))})
        for c in n.get("children", []) or []:
            walk(c, depth + 1)

    walk(data.get("root"), 0)
    if out:
        out[0]["frame"] = data.get("frame", {})
        out[0]["gpui_focus"] = focus
    return out


# ---------------------------------------------------------------- checks


def panic_lines(log_path: Path) -> list[str]:
    try:
        text = log_path.read_text(errors="replace")
    except FileNotFoundError:
        return []
    lines = []
    for line in text.splitlines():
        if any(re.search(p, line) for p in ENV_NOISE):
            continue
        if "panicked at" in line or " ERROR " in line or line.startswith("[ERROR") or "error" in line.lower():
            lines.append(line.strip())
    return lines[:20]


def background_of(img: Image.Image):
    return img.getpixel((img.width - 2, img.height - 2))


def content_box(img: Image.Image):
    bg = Image.new("RGB", img.size, background_of(img))
    diff = ImageChops.difference(img, bg).convert("L").point(lambda v: 255 if v > 12 else 0)
    return diff.getbbox()


def blank_ratio(img: Image.Image) -> float:
    bg = Image.new("RGB", img.size, background_of(img))
    diff = ImageChops.difference(img, bg).convert("L").point(lambda v: 255 if v > 12 else 0)
    return ImageStat.Stat(diff).mean[0] / 255.0


def luminance_bands(img: Image.Image, box):
    """Share of very light and very dark pixels inside the content box."""
    crop = img.crop(box).convert("L") if box else img.convert("L")
    hist = crop.histogram()
    total = max(1, sum(hist))
    return sum(hist[230:]) / total, sum(hist[:30]) / total


COLOR_LITERAL = re.compile(
    r"\b(hsla|rgba|rgb|hsl)\s*\(|gpui::(black|white)\(\)|\b(black|white)\(\)|\b0x[0-9a-fA-F]{6,8}\b")


def color_literals(path: Path) -> list[dict]:
    hits = []
    if not path.exists():
        return hits
    in_tests = False
    for n, line in enumerate(path.read_text().splitlines(), 1):
        if line.startswith("#[cfg(test)]"):
            in_tests = True
        if in_tests or line.strip().startswith("//"):
            continue
        if COLOR_LITERAL.search(line) and "transparent_black" not in line:
            hits.append({"line": n, "text": line.strip()})
    return hits


def overflow_nodes(nodes: list[dict], width: int) -> list[dict]:
    """On-screen elements that reach past the window's right edge or start left of it.

    Both the client width and the window-relative bounds are in device pixels.
    """
    out = []
    for n in nodes:
        if n.get("role") in ("application", "frame", "window") or n.get("w", 0) <= 0 or n.get("h", 0) <= 0:
            continue
        right = n["x"] + n["w"]
        if right > width + 1 or n["x"] < -1:
            out.append({"role": n.get("role"), "name": n.get("name"), "x": n["x"], "w": n["w"], "right": right})
    return out


def slugify(name: str) -> str:
    return re.sub(r"[^a-z0-9]+", "-", name.lower()).strip("-")


STORIES: dict[str, str] = {}


def stories() -> dict[str, str]:
    """Every story the gallery lists, as slug -> story name, in gallery order.

    Each story is placed by the file that declares it (see story_list.py).
    Screens are compositions, not components, so they are left out here.
    """
    if STORIES:
        return STORIES
    r = subprocess.run([str(GALLERY), "--list"], capture_output=True, text=True, timeout=120)
    rows = story_list.rows(r.stdout)
    names = [row[0] for row in rows]
    if not names:
        log("the QA gallery listed no stories:", r.stderr[-2000:])
        return STORIES
    extra = sorted(p.stem for p in STORIES_DIR.glob("*.rs") if p.stem != "mod")
    screens = [p for p in SCREENS_DIR.glob("*.rs") if p.stem != "mod"]
    STORIES.update(story_list.slugs(rows, extra, len(screens), slugify))
    twice = {n for n in names if names.count(n) > 1}
    if twice:
        log("warning: stories that share a name can only show the first:", ", ".join(sorted(twice)))
    return STORIES


def story_slugs() -> list[str]:
    return list(stories())


def story_name(slug: str) -> str:
    return slug if slug.startswith("__") else stories().get(slug, slug)


def component_file(slug: str) -> Path:
    if slug.startswith("base-"):
        return BASE_DIR / f"{slug[5:].replace('-', '_')}.rs"
    return COMPONENTS_DIR / f"{slug.replace('-', '_')}.rs"


def contact_sheet(shots: dict[str, Path], dest: Path):
    """Two rows (light, dark) by three widths, each cropped to the story's content."""
    tiles = []
    for theme in THEMES:
        for width in WIDTHS:
            p = shots.get(f"{theme}-{width}")
            if not p or not p.exists():
                continue
            img = Image.open(p).convert("RGB")
            box = content_box(img)
            if box:
                l, t, r, b = box
                keep_w = img.width if width == 360 else min(img.width, max(360, r + 24))
                img = img.crop((0, 0, keep_w, min(img.height, b + 24)))
            tile = dest.parent / f".tile-{theme}-{width}.png"
            img.save(tile)
            tiles.append((f"{theme} · {width}", tile))
    if not tiles:
        return None
    if not shutil.which("montage"):
        _pil_montage(tiles, dest)
        for _, tile in tiles:
            tile.unlink(missing_ok=True)
        return dest if dest.exists() else None
    args = ["montage"]
    for label, tile in tiles:
        args += ["-label", label, str(tile)]
    args += ["-tile", "3x2", "-geometry", "480x900>+12+12", "-pointsize", "14", "-background", "#f4f4f5",
             str(dest)]
    subprocess.run(args, capture_output=True)
    for _, tile in tiles:
        tile.unlink(missing_ok=True)
    return dest if dest.exists() else None


def _pil_montage(tiles: list[tuple[str, Path]], dest: Path):
    """The same 3x2 labelled grid as montage, for machines without it."""
    from PIL import ImageDraw  # noqa: PLC0415
    pad, label_h, cell_w, cell_h = 12, 20, 480, 900
    imgs = []
    for label, tile in tiles:
        img = Image.open(tile).convert("RGB")
        img.thumbnail((cell_w, cell_h))
        imgs.append((label, img))
    cols = 3
    rows = (len(imgs) + cols - 1) // cols
    col_w = [max((im.width for i, (_, im) in enumerate(imgs) if i % cols == c), default=0) for c in range(cols)]
    row_h = [max(im.height for i, (_, im) in enumerate(imgs) if i // cols == r) for r in range(rows)]
    sheet = Image.new("RGB", (sum(col_w) + pad * 2 * cols, sum(row_h) + (label_h + pad * 2) * rows), "#f4f4f5")
    draw = ImageDraw.Draw(sheet)
    for i, (label, im) in enumerate(imgs):
        c, r = i % cols, i // cols
        x = sum(col_w[:c]) + pad * (2 * c + 1)
        y = sum(row_h[:r]) + (label_h + pad * 2) * r + pad
        sheet.paste(im, (x + (col_w[c] - im.width) // 2, y))
        draw.text((x, y + im.height + 4), label.replace("\u00b7", "-"), fill="#18181b")
    sheet.save(dest)


def focus_box(nodes, focus):
    """Use platform focus to distinguish controls sharing a label."""
    if not focus:
        return None
    candidates = [n for n in nodes if n and n.get("role") not in ("frame", "window", "application")]
    active = [n for n in candidates if "focused" in (n.get("states") or [])]
    matches = [n for n in active or candidates if
               (focus.get("label") and n.get("name") == focus["label"]) or
               (focus.get("element_id") and n.get("id") == focus["element_id"])]
    if not matches and len(active) == 1 and not focus.get("label"):
        return active[0]
    return matches[0] if len(matches) == 1 else None


def focus_changed(before, after, box, previous=None):
    return focus_evidence(before, after, box, previous) == "outline"


def stationary_control(box, old_nodes, new_nodes):
    return bool(box and all(interaction.same_bounds(box, interaction.reacquire(nodes, box))
                            for nodes in (old_nodes, new_nodes)))


def departing_ring(before, after, previous, guard, left, top):
    """Account for guard changes only where a third stroke pixel returns to its backdrop."""
    x, y = previous["x"], previous["y"]
    r, b = x + previous["w"], y + previous["h"]
    if min(previous["w"], previous["h"]) < 8:
        return False
    old, new = before.load(), after.load()

    def distinct(a, b):
        return max(abs(u - v) for u, v in zip(a, b)) > interaction.NOTICEABLE

    sides = 0
    # Include the corners in the mask, but count only the straight spans
    # toward the same half-side coverage required for an incoming outline.
    for start, end, edge, step, vertical in (
            (x, r, y - 3, -1, False), (x, r, b + 2, 1, False),
            (y, b, x - 3, -1, True), (y, b, r + 2, 1, True)):
        covered = 0
        overlap = []
        for pos in range(start - 3, end + 3):
            px, py = (edge, pos) if vertical else (pos, edge)
            outer = (edge + step, pos) if vertical else (pos, edge + step)
            if not (0 <= outer[0] < before.width and 0 <= outer[1] < before.height):
                continue
            # A resting shadow can shade adjacent pixels slightly. The outer
            # sample must still be identical across frames.
            if old[outer] != new[outer] or any(abs(u - v) > 2 for u, v in zip(new[px, py], new[outer])):
                continue
            # At corners sample the control interior, clear of the perpendicular stroke.
            sample = min(max(pos, start), end - 1)
            inside = (edge - 6 * step, sample) if vertical else (sample, edge - 6 * step)
            if not distinct(old[px, py], new[px, py]) or not distinct(old[px, py], old[inside]):
                continue
            covered += start <= pos < end
            if 0 <= px - left < guard.width and 0 <= py - top < guard.height:
                overlap.append((px - left, py - top))
        if covered >= (end - start) * 0.5:
            sides += 1
            for point in overlap:
                guard.putpixel(point, 0)
    return sides >= 3 and not guard.getbbox()


def focus_evidence(before, after, box, previous=None, *, stationary=False):
    """A filled outline is only a candidate until focus and blur repeat."""
    if not interaction.in_frame(before, box) or not interaction.in_frame(after, box):
        return "outside frame"
    if before.size != after.size or min(box["w"], box["h"]) < 8:
        return "invalid geometry"
    # Include a guard beyond the outline. A stationary footer can have
    # scrolling content visible through or immediately around it.
    pad = 6
    a, b = (interaction.crop(img, box, 1, pad) for img in (before, after))
    diff = ImageChops.difference(a, b).convert("L").point(lambda v: 255 if v > interaction.NOTICEABLE else 0)
    left, top = max(0, box["x"] - pad), max(0, box["y"] - pad)
    if interaction.in_frame(before, previous) and not interaction.same_bounds(previous, box):
        x, y = previous["x"] - left, previous["y"] - top
        diff.paste(0, (x - 2, y - 2, x + previous["w"] + 2, y + previous["h"] + 2))
    x, y = box["x"] - left, box["y"] - top
    r, btm = x + box["w"], y + box["h"]
    bounds = diff.getbbox()
    if not bounds:
        return "no change"
    if bounds[0] < x - 4 or bounds[1] < y - 4 or bounds[2] > r + 4 or bounds[3] > btm + 4:
        if not stationary or not interaction.in_frame(before, previous) or interaction.same_bounds(previous, box):
            return "surroundings changed"
        # Leave the target and its contrast samples untouched.
        guard = diff.copy()
        guard.paste(0, (x - 4, y - 4, r + 4, btm + 4))
        if not departing_ring(before, after, previous, guard, left, top):
            return "surroundings changed"
    interior = (x + 3, y + 3, r - 3, btm - 3)
    inside = diff.crop(interior)
    filled = bool(inside.getbbox())
    if filled:
        # A few moving glyphs or unrelated pixels are not a surface fill.
        colors = Counter(pixel for pixel, changed in zip(b.crop(interior).getdata(), inside.getdata())
                         if changed)
        fill, count = colors.most_common(1)[0]
        if count < inside.width * inside.height * 0.5:
            return "irregular interior change"

    # Orient each edge outside-in. Sample beyond the four-pixel outline
    # allowance so exposed background cannot pass as a stroke.
    edges = (((x, y - 5, r, y + 4), None),
             ((x, btm - 4, r, btm + 5), Image.Transpose.FLIP_TOP_BOTTOM),
             ((x - 5, y, x + 4, btm), Image.Transpose.TRANSPOSE),
             ((r - 4, y, r + 5, btm), Image.Transpose.ROTATE_90))
    sides = Counter()
    for strip, transform in edges:
        if strip[0] < 0 or strip[1] < 0 or strip[2] > b.width or strip[3] > b.height:
            continue  # Outside the frame, crop would invent black pixels.

        def orient(image):
            band = image.crop(strip)
            return band.transpose(transform) if transform is not None else band

        mask = orient(diff)
        surface = orient(b)
        outer = surface.crop((0, 0, mask.width, 1))
        inner = surface.crop((0, 8, mask.width, 9))
        colors = set()
        for row in range(1, 8):
            line = (0, row, mask.width, row + 1)
            changed = mask.crop(line)
            if changed.histogram()[255] < mask.width * 0.5:
                continue
            pixels = surface.crop(line)
            contrast = ImageChops.darker(ImageChops.difference(pixels, inner).convert("L"),
                                         ImageChops.difference(pixels, outer).convert("L"))
            counts = Counter(color if filled else None for color, delta, moved in zip(
                pixels.getdata(), contrast.getdata(), changed.getdata())
                if moved and (not filled or color != fill) and delta > interaction.NOTICEABLE)
            colors.update(color for color, count in counts.items() if count >= mask.width * 0.5)
        sides.update(colors)
    if max(sides.values(), default=0) >= 3:
        return "filled outline" if filled else "outline"
    return "no distinct perimeter" if filled else "incomplete outline"


def focus_identity(node):
    return tuple(node.get(k) for k in ("key", "element_id", "role", "label")) if node else None


def focus_stop(node):
    # Copies can share a local element ID, and a rebuilt tree can reuse a key.
    # Labels can change while focus stays on the same control.
    if not node or node.get("key") in (None, "") or not node.get("element_id"):
        return None
    return node["key"], node["element_id"]


def focus_step(app, key):
    app.key(key, settle=False)
    return app.settle()


def check_revealed_focus(app, walk, candidates, ring, reasons):
    """Replay from the wrap point only after recording both traversal directions."""
    for index in candidates:
        reasons[index] = "replay interrupted before target"
    for i in range(max(candidates) + 1):
        if i and not focus_step(app, "Tab"):
            return
        current = focused(app)
        if focus_identity(current) != walk[i]:
            return
        if i not in candidates:
            continue
        box, original, filled = candidates[i]
        reasons[i] = "unstable target or replay timeout"

        def capture(identity, on_target, active=None):
            if active is None:
                active = focused(app)
            nodes = app.atspi()
            match = focus_box(nodes, active)
            target = interaction.reacquire(nodes, box)
            if (not match or focus_identity(active) != identity
                    or not interaction.same_bounds(box, target)
                    or (on_target and any(match.get(k) != target.get(k) for k in ("role", "name", "id")))
                    or interaction.same_bounds(match, box) != on_target
                    or not interaction.same_bounds(match, interaction.reacquire(nodes, match))):
                return None
            image = app.grab()
            if not interaction.in_frame(image, box) or not interaction.in_frame(image, match):
                return None
            return image, match, interaction.crop(image, box, 1, 6), nodes

        forward = capture(walk[i], True, current)
        if not forward:
            return
        if forward[2].size != original.size or ImageChops.difference(original, forward[2]).getbbox():
            reasons[i] = "forward pixels changed"
            continue
        blur = None
        for attempt in range(2):
            if not focus_step(app, "Tab"):
                return
            away = capture(walk[i + 1], False)
            if not away or not focus_step(app, "shift+Tab"):
                return
            back = capture(walk[i], True)
            if not back:
                return
            if back[2].size != original.size or ImageChops.difference(original, back[2]).getbbox():
                reasons[i] = "reverse pixels changed"
                break
            evidence = focus_evidence(away[0], back[0], box, away[1],
                                      stationary=stationary_control(away[1], away[3], back[3]))
            if evidence == "outline" and not filled and not attempt:
                ring[i] = True
                reasons[i] = "verified outline"
                break
            if evidence != "filled outline":
                reasons[i] = "blur comparison: " + evidence
                break
            if attempt:
                if (interaction.same_bounds(blur[1], away[1])
                        and all(blur[1].get(k) == away[1].get(k) for k in ("role", "name", "id"))
                        and blur[2].size == away[2].size
                        and not ImageChops.difference(blur[2], away[2]).getbbox()):
                    ring[i] = True
                    reasons[i] = "verified filled outline"
                else:
                    reasons[i] = "blur pixels or bounds changed"
            blur = away


def focus_pixels_moved(before, after, box):
    """Compare only the visible pixels of a stationary target."""
    return (interaction.in_frame(before, box) and interaction.in_frame(after, box)
            and interaction.screen_changed(
                interaction.crop(before, box, 1, pad=0),
                interaction.crop(after, box, 1, pad=0)))


def keyboard_walk(app: App) -> dict:
    """C6: walk the story with Tab and Shift+Tab from a fresh start."""
    tree = app.tree()
    stops = (tree[0].get("frame", {}) if tree else {}).get("tab_stop_count", 0) or 0
    previous, below = None, []
    seq, ring, labels = [], [], {}
    sequence_labels, motion = [], []
    walk, revealed, reasons = [], {}, []
    problems = []
    prev = app.grab()
    prior_nodes = app.atspi()
    for i in range(stops + 2):
        if i == 0:
            # Nothing has focus in a fresh window; start where an app's initial focus would.
            app.send("tabstart")
            settled = app.settle()
        else:
            settled = focus_step(app, "Tab")
        if not settled:
            problems.append(f"Tab traversal did not settle at step {i + 1}")
        f = focused(app)
        cur = app.grab()
        walk.append(focus_identity(f))
        stop = focus_stop(f)
        seq.append(stop)
        sequence_labels.append((f.get("label") or "") if f else "")
        if stop:
            labels.setdefault(stop, sequence_labels[-1])
        nodes = app.atspi()
        box = focus_box(nodes, f) if f else None
        if stop and box and cur is not None and box.get("y") is not None and box.get("h") is not None:
            if box["y"] >= cur.height or box["y"] + box["h"] <= 0:
                below.append(stop)
        # A scroll can replace blank pixels with the ordinary button. Only
        # compare a unique destination already at this position before Tab.
        prior = interaction.reacquire(prior_nodes, box) if box else None
        aligned = interaction.same_bounds(prior, box)
        evidence = "missing or moved target"
        if aligned:
            stationary = (i > 0 and seq[i - 1] is not None
                          and stationary_control(previous, prior_nodes, nodes)
                          and interaction.same_bounds(box, interaction.reacquire(nodes, box)))
            evidence = focus_evidence(prev, cur, box, previous, stationary=stationary)
        reasons.append(evidence)
        ring.append(evidence == "outline")
        if evidence == "filled outline" and 0 < i <= stops:
            reasons[i] = "filled outline awaiting stable replay"
            if interaction.same_bounds(box, interaction.reacquire(nodes, box)):
                revealed[i] = box, interaction.crop(cur, box, 1, 6), True
            else:
                reasons[i] = "ambiguous target"
        if (0 < i < stops and prior and not aligned and interaction.in_frame(cur, box)
                and interaction.same_bounds(box, interaction.reacquire(nodes, box))
                and prior.get("x") is not None and prior.get("y") is not None
                and prior.get("w") == box["w"] and prior.get("h") == box["h"]):
            revealed[i] = box, interaction.crop(cur, box, 1, 6), False
        # A composite can move between internal stops without a new outline.
        repeated = i and seq[i] and seq[i] == seq[i - 1]
        motion.append(repeated and aligned and focus_pixels_moved(prev, cur, box))
        prior_nodes = nodes
        prev, previous = cur, box
    back = None
    reverse_motion = False
    if len(seq) >= 2 and seq[-1] is not None:
        reversed_ok = focus_step(app, "shift+Tab")
        if not reversed_ok:
            problems.append("Shift+Tab did not settle")
        f = focused(app)
        back = focus_stop(f) if reversed_ok else None
        # A repeated composite needs its own evidence of reverse movement.
        if stops > 1 and back == seq[-1] == seq[-2]:
            reverse_frame = app.grab()
            reverse_nodes = app.atspi()
            reverse_box = focus_box(reverse_nodes, f)
            reverse_motion = (
                interaction.same_bounds(previous, reverse_box)
                and interaction.same_bounds(previous, interaction.reacquire(prior_nodes, reverse_box))
                and interaction.same_bounds(reverse_box, interaction.reacquire(reverse_nodes, reverse_box))
                and focus_pixels_moved(prev, reverse_frame, reverse_box)
            )
        # Only revisit a complete, unambiguous cycle with a known start.
        if (not problems and revealed and None not in seq and len(set(seq[:stops])) == stops
                and walk[-2:] == walk[:2] and focus_identity(f) == walk[0]):
            check_revealed_focus(app, walk, revealed, ring, reasons)
    if problems:
        # Preserve the observed sequence for diagnostics. A later arrival
        # cannot certify a cycle containing a transient frame.
        ring = [False] * len(seq)
        reasons = ["unsettled traversal"] * len(seq)
    app.key("Escape")
    reached = [x for x in dict.fromkeys(seq) if x]
    # The first stop is given focus without a key press, which does not count as
    # keyboard focus, so an element is only flagged if it never shows a change
    # on any press that lands on it.
    arrivals = [i for i in range(len(seq)) if seq[i] and (i == 0 or seq[i] != seq[i - 1])]
    # Any key press that lands on a stop counts, including a Tab that comes
    # back round to the only stop there is.
    shown = {seq[i] for i in range(1, len(seq)) if seq[i] and ring[i]}
    no_ring = list(dict.fromkeys(seq[i] for i in arrivals if not ring[i] and seq[i] not in shown))
    below = list(dict.fromkeys(below))
    # Only a single-stop story can wrap without leaving the first target.
    wraps = stops > 0 and seq[0] is not None and any(
        current == seq[0] and previous_stop is not None and (stops == 1 or previous_stop != current)
        for previous_stop, current in zip(seq, seq[1:])
    )
    nm = lambda stop: stop[1] if stop else None
    res = {"tab_stops": stops, "sequence": [nm(k) for k in seq], "reached": [nm(k) for k in reached],
           "no_visible_change": [nm(k) for k in no_ring], "shift_tab_back": nm(back), "wraps": wraps}
    # One control can hold several Tab stops (the parts of a date, the cells of
    # a grid), so a repeated element is not a trap in itself. Focus is stuck
    # when a press moves nothing on screen, or when one element holds it for
    # more presses than any such control has parts.
    stuck = None
    run = 1
    for i in range(1, len(seq)):
        run = run + 1 if seq[i] is not None and seq[i] == seq[i - 1] else 1
        if stops > 1 and seq[i] is not None and seq[i] == seq[i - 1] and (not motion[i] or run > 6):
            stuck = seq[i]
            break
    if stops and not reached:
        problems.append(f"Tab reaches none of the {stops} tab stops")
    elif stuck:
        problems.append(f"Tab stops moving at {nm(stuck)} (possible focus trap)")
    silent = sum(1 for k in seq[:stops] if k is None)
    if silent and reached:
        # Focus moved somewhere with no role: a screen reader announces nothing there.
        problems.append(f"{silent} Tab stop(s) are not in the accessibility tree")
    if no_ring:
        problems.append("no visible focus change on " + ", ".join(nm(k) for k in no_ring[:4]))
    if stops > 1 and seq[-1] and back == seq[-1] and not reverse_motion:
        problems.append("Shift+Tab does not move focus back")
    res["focus_evidence"] = reasons
    res["below_window"] = [nm(k) for k in below]
    res["reached_labels"] = [labels.get(k, "") for k in reached]
    res["sequence_labels"] = sequence_labels
    res["status"] = "warn" if problems else ("pass" if stops else "info")
    res["note"] = "; ".join(problems) or (("Tab reaches the one stop, focus is visible" if stops == 1 else
                                           f"Tab moves through all {stops} stops, focus is visible, Shift+Tab goes back")
                                          if stops else "no tab stops in this story")
    return res


def content_name(tree: list[dict], node: dict) -> str:
    """The text inside a control, which a screen reader reads as its name when it has no label.

    A list row or a tab with a text label inside it is named by that text.
    """
    start = next((i for i, n in enumerate(tree) if n is node), None)
    if start is None:
        return ""
    words = []
    for n in tree[start + 1:]:
        if n["depth"] <= node["depth"]:
            break
        if n.get("role") in ("Label", "StaticText", "Paragraph", "Heading") and n.get("label"):
            words.append(n["label"])
    return " ".join(words)


def a11y_check(tree: list[dict]) -> dict:
    """C9: every control has a role and a name."""
    clickable = [n for n in tree if "Click" in (n.get("on_action") or [])]
    unnamed = [n["element_id"] for n in clickable if not n.get("label") and not content_name(tree, n)]
    roleless = [n["element_id"] for n in clickable if n.get("role") in ("", "GenericContainer", "Group", "Unknown")]
    problems = []
    if unnamed:
        problems.append(f"{len(unnamed)} clickable element(s) without a name: " + ", ".join(unnamed[:5]))
    if roleless:
        problems.append(f"{len(roleless)} clickable element(s) without a control role: " + ", ".join(roleless[:5]))
    return {"status": "warn" if problems else "pass",
            "note": "; ".join(problems) or f"{len(clickable)} controls, all with a role and a name",
            "unnamed": unnamed, "roleless": roleless}


BASELINE: dict = {}


def frame_times(app: App) -> list[float]:
    app.send(f"size {app.width} 900")
    app.settle()
    times = app.frames(120)[2:]
    app.send(f"size {app.width} {HEIGHT}")
    app.settle()
    return times


def frame_baseline(out: Path) -> dict:
    """Redraw time of an empty window, so the component's own cost can be told apart."""
    if BASELINE:
        return BASELINE
    app = App("__empty__", "light", 960, out)
    times = frame_times(app)
    app.close()
    if times:
        BASELINE.update(avg=sum(times) / len(times), worst=max(times))
    return BASELINE


def frame_check(app: App, base: dict) -> dict:
    """C10: time 120 back-to-back redraws of the story at rest, 960 x 900, against an empty window."""
    times = frame_times(app)
    if not times or not base:
        return {"status": None, "note": "frame timing not available"}
    worst, avg = max(times), sum(times) / len(times)
    extra = avg - base["avg"]
    status = "warn" if (extra > 20 or worst > base["worst"] * 3 + 16) else "pass"
    return {"status": status, "worst_ms": round(worst, 1), "avg_ms": round(avg, 1), "extra_ms": round(extra, 1),
            "note": f"redraw {avg:.1f} ms on average ({extra:+.1f} ms over an empty window), worst {worst:.1f} ms; "
                    "dev build under software rendering, so compare against the empty window, not 16 ms"}


# ---------------------------------------------------------------- scripts


def load_script(slug: str) -> dict | None:
    p = SCRIPTS_DIR / f"{slug}.yaml"
    if not p.exists():
        return None
    return yaml.safe_load(p.read_text())


def find_node(app: App, sel: dict, tries: int = 3) -> dict | None:
    """Find an on-screen node by name, role and index over the platform's tree.

    The tree is read again a few times before giving up: a story still
    settling, or a platform read that failed half way, should not fail a step.
    """
    name = sel.get("name")
    role = sel.get("role")
    contains = sel.get("contains")
    if name is None and role is None and contains is None:
        return None
    ix = sel.get("index", 0)
    for attempt in range(max(1, tries)):
        if attempt:
            time.sleep(0.4)
            app.settle()
        nodes = app.atspi()
        matches = [n for n in nodes
                   if (name is None or n.get("name") == name)
                   and (contains is None
                        or contains.lower() in ((n.get("name") or "") + " " + (n.get("description") or "")).lower())
                   and (role is None or interaction.same_role(n.get("role"), role))
                   and (n.get("w") or 0) > 0]
        if len(matches) > ix:
            return matches[ix]
    return None


def target_point(app: App, arg) -> tuple[int, int] | None:
    """Where a pointer step aims, in logical pixels.

    `{"at": [x, y]}` is a window point. Otherwise a node selector (a name, or
    {name, role, contains, index}); `edge: left|right|top|bottom` aims 2 px
    inside that edge instead of the centre, for resize handles and dividers.
    """
    if isinstance(arg, dict) and "at" in arg:
        return int(arg["at"][0]), int(arg["at"][1])
    sel = arg if isinstance(arg, dict) else {"name": arg}
    n = find_node(app, {k: v for k, v in sel.items() if k != "edge"})
    if n is None:
        return None
    x, y = node_center(app, n)
    s = getattr(app, "scale", 1.0) or 1.0
    edge = sel.get("edge") if isinstance(sel, dict) else None
    if edge == "left":
        x = round(n["x"] / s) + 2
    elif edge == "right":
        x = round((n["x"] + n["w"]) / s) - 2
    elif edge == "top":
        y = round(n["y"] / s) + 2
    elif edge == "bottom":
        y = round((n["y"] + n["h"]) / s) - 2
    return x, y


def node_center(app: App, n: dict):
    """A node's centre in logical pixels (node boxes are in device pixels)."""
    s = getattr(app, "scale", 1.0) or 1.0
    return round((n["x"] + n["w"] / 2) / s), round((n["y"] + n["h"] / 2) / s)


def focused(app: App) -> dict | None:
    for n in app.tree():
        if n.get("focused"):
            return n
    return None


def run_step(app: App, step: dict, ctx: dict) -> tuple[bool, str]:
    """Play one step. Returns (passed, note)."""
    kind = next(iter(k for k in step if k not in ("name", "expect", "check", "shot", "note")), None)
    arg = step.get(kind) if kind else None
    before = app.grab()
    note = ""
    if kind in ("click", "hover", "press", "drag", "release"):
        pt = target_point(app, arg)
        if pt is None:
            return False, f"nothing on screen matches {arg}"
        ctx["at"] = pt
        app.last_point = pt
        if kind == "click":
            app.click_at(*pt)
        elif kind == "hover":
            app.hover_at(*pt)
        elif kind == "press":
            # Held until a release step: the pressed look, or a drag with `drag` steps in between.
            app.hover_at(*pt)
            app.send(f"down {pt[0]} {pt[1]}")
            app.settle()
        elif kind == "drag":
            # Moves with the left button held, after a press step.
            app.send(f"drag {pt[0]} {pt[1]}")
            app.settle()
        else:
            app.send(f"up {pt[0]} {pt[1]}")
            app.settle()
    elif kind == "tabstart":
        app.send("tabstart")
        app.settle()
    elif kind == "tab":
        for _ in range(int(arg)):
            app.key("Tab", settle=False)
        app.settle()
    elif kind == "key":
        app.key(*([arg] if isinstance(arg, str) else arg))
    elif kind == "type":
        app.type(str(arg))
    elif kind == "wait":
        time.sleep(float(arg))
        app.settle()
    elif kind == "theme":
        app.set_theme(arg)
    elif kind == "width":
        app.set_width(int(arg))
    elif kind is None:
        pass
    else:
        return False, f"unknown step kind {kind}"

    if step.get("shot"):
        ctx["shots"][step["shot"]] = app.shot(f"{ctx['prefix']}{step['shot']}")
    if not app.alive():
        return False, "the app exited (see gallery.log)"
    after = app.grab()
    checks = step.get("expect") or []
    if isinstance(checks, dict):
        checks = [checks]
    for c in checks:
        ok, why = check(app, c, before, after)
        if not ok:
            return False, why
        note = why or note
    return True, note


def check(app: App, c: dict, before, after) -> tuple[bool, str]:
    if "changed" in c:
        changed = before is not None and after is not None and ImageChops.difference(before, after).getbbox() is not None
        return (changed == bool(c["changed"])), ("" if changed == bool(c["changed"]) else
                                                 ("nothing on screen changed" if c["changed"] else "the screen changed"))
    if "present" in c:
        sel = c["present"] if isinstance(c["present"], dict) else {"contains": c["present"]}
        n = find_node(app, sel)
        if n is None and "contains" in sel:
            # Text that is drawn but not in the accessibility tree: read it off the screen.
            text = ocr(after)
            if sel["contains"].lower() in text.lower():
                return True, "found on screen by text recognition"
        return (n is not None), ("" if n is not None else f"expected {sel} on screen; not found")
    if "absent" in c:
        sel = c["absent"] if isinstance(c["absent"], dict) else {"contains": c["absent"]}
        n = find_node(app, sel, tries=1)
        if n is None and "contains" in sel and sel["contains"].lower() in ocr(after).lower():
            n = {"ocr": True}
        return (n is None), ("" if n is None else f"expected {sel} gone; still there")
    if "focused" in c:
        f = focused(app)
        want = c["focused"]
        got = json.dumps(f) if f else ""
        ok = f is not None and (want is True or str(want).lower() in str(f.get("element_id", "")).lower())
        return ok, ("" if ok else f"expected focus on {want}; focus is on {f.get('element_id') if f else 'nothing'}")
    if "text" in c:
        if "crop" in c:
            if after is None:
                return False, "no screenshot for text check"
            box = tuple(round(v * app.scale) for v in c["crop"])
            word = ImageOps.autocontrast(after.crop(box).convert("L"))
            # Enlarge small glyphs and leave a clear margin for segmentation.
            word = ImageOps.expand(word.resize((word.width * 2, word.height * 2)), 5, "white")
            readings = []
            for mode in (7, 8):  # Single line, then single word.
                text = ocr(word, psm=mode).strip()
                if text == c["text"]:
                    return True, ""
                readings.append(text)
            return False, f"expected {c['text']!r} in {box}, read {readings!r}"
        text = ocr(after)
        ok = ocr_has(text, c["text"])
        return ok, ("" if ok else f"expected the text {c['text']!r} on screen")
    if "no_text" in c:
        text = ocr(after)
        ok = c["no_text"].lower() not in text.lower()
        return ok, ("" if ok else f"did not expect the text {c['no_text']!r} on screen")
    if "alive" in c:
        return app.alive(), ""
    if "cursor" in c:
        # The cursor where the step's pointer is, against the cursor over an empty spot (the arrow).
        want = c["cursor"]
        pt = ctx_point(app)
        cur = app.cursor_at(*pt) if pt else "unknown"
        rest = getattr(app, "rest_cursor", "unknown")
        verdict = interaction.cursor_is(cur, rest, want)
        if verdict == "info":
            return True, f"cursor not readable here ({cur})"
        return verdict == "pass", ("" if verdict == "pass" else f"expected the {want} cursor; it shows {cur}")
    return False, f"unknown check {c}"


def ctx_point(app: App):
    return getattr(app, "last_point", None)


def ocr_has(text: str, want: str) -> bool:
    """Whether recognised text holds `want`. Text recognition often runs two
    words together at small sizes ("Donein 34s"), so spaces are not required."""
    squash = lambda s: "".join(s.lower().split())
    return want.lower() in text.lower() or squash(want) in squash(text)


def ocr(img, psm: int = 11) -> str:
    if img is None or not shutil.which("tesseract"):
        return ""
    tmp = Path(tempfile.gettempdir()) / "qa-ocr.png"
    big = img.resize((img.width * 2, img.height * 2))
    big.save(tmp)
    r = subprocess.run(["tesseract", str(tmp), "-", "--psm", str(psm)], capture_output=True, text=True)
    return r.stdout


# ---------------------------------------------------------------- one component


def render_matrix(app, themes, widths):
    """Measure each render and check layout in the first theme."""
    renders = {}
    missing = []
    overflow = {}
    bands = {}
    for theme in themes:
        app.set_theme(theme)
        for width in widths:
            app.set_width(width)
            key = f"{theme}-{width}"
            try:
                p = app.shot(key)
                img = Image.open(p).convert("RGB") if p else None
            except (OSError, ValueError, SyntaxError, Image.DecompressionBombError):
                img = None
            if img is None:
                if theme == themes[0]:
                    missing.append(width)
                continue
            renders[key] = p
            box = content_box(img)
            renders[key + ":blank"] = 0.0 if box is None else (box[2] - box[0]) * (box[3] - box[1])
            bands[key] = luminance_bands(img, box)
            if theme == themes[0]:
                # The requested width is logical. The capture and tree share device pixels.
                ov = overflow_nodes(app.atspi(), img.width)
                if ov:
                    overflow[width] = ov[:6]
    return renders, bands, overflow, missing


def render_check(renders, themes, widths, alive, panics):
    """C1 requires a decoded, nonblank capture for every requested pair."""
    if not alive or any("panicked" in p for p in panics):
        return {"status": "fail", "note": "panicked: " + "; ".join(panics[:3])}
    expected = [f"{theme}-{width}" for theme in themes for width in widths]
    missing = []
    blank = []
    for key in expected:
        area = renders.get(key + ":blank")
        if not renders.get(key) or area is None:
            missing.append(key)
        elif area < 400:
            blank.append(key)
    failures = []
    if missing:
        failures.append("missing or unreadable capture: " + ", ".join(missing))
    if blank:
        failures.append("blank render: " + ", ".join(blank))
    if failures:
        return {"status": "fail", "note": "; ".join(failures)}
    return {"status": "pass", "note": "renders: " + ", ".join(expected)}


def theme_check(bands, themes, widths, lits):
    """C3 checks colours and reports coverage of the requested captures."""
    expected = [f"{theme}-{width}" for theme in themes for width in widths]
    missing = [key for key in expected if key not in bands]
    dark_light = [k for k, (light, dark) in bands.items() if k.startswith("dark") and light > 0.35]
    light_dark = [k for k, (light, dark) in bands.items() if k.startswith("light") and dark > 0.35]
    notes = []
    if lits:
        notes.append(f"{len(lits)} colour literal(s) in the component file")
    if dark_light:
        notes.append("large light areas in the dark theme")
    if light_dark:
        notes.append("large dark areas in the light theme")
    if missing:
        notes.append("missing or unreadable capture: " + ", ".join(missing))
    return {"status": "warn" if notes else "pass",
            "note": "; ".join(notes) or "theme colours only; captures read: " + ", ".join(expected),
            "literals": lits}


def check_feed_state(tree, expected, message):
    actual = [n["label"] for n in tree if interaction.same_role(n["role"], "button")]
    if actual != expected:
        raise ValueError(f"expected buttons {expected!r}, got {actual!r}")
    statuses = [n["label"] for n in tree if interaction.same_role(n["role"], "status")]
    if statuses != [message]:
        raise ValueError(f"expected readout {message!r}, got {statuses!r}")


def check_feed_focus(tree, target, ready, node):
    owners = [n for n in tree if n["focused"]]
    matches = [n for n in tree if n["label"] == target and interaction.same_role(n["role"], "button")]
    if (not ready or not focus_stop(node) or len(matches) != 1 or owners != matches
            or focus_identity(node) != focus_identity(matches[0])):
        raise ValueError(f"expected unique focus on {target!r}, got {[n['label'] for n in owners]!r}")


def probe_findings(app: App, steps: list[dict]):
    """Exercise the fixed story separately from the live C6 and C12 walks."""
    workers = [
        "Controls, 7 of 20 done, 1 critical, 0 warnings",
        "Duplicates, 5 of 16 done, 0 critical, 1 warnings",
        "Dates, 3 of 12 done, 0 critical, 0 warnings",
        "Rates, 4 of 10 done, 0 critical, 0 warnings",
    ]
    # Expected Tab order is newest first, independent of the fixture's insertion order.
    findings = [
        ("warning", "Same invoice paid twice", "Duplicates", "ap-2026-03.csv:88", "5s"),
        ("critical", "Payment split to stay under a limit", "Controls", "ap-2026-03.csv:311", "8s"),
        ("note", "Old rate used for one conversion", "Rates", "fx-rates.csv:3", "50s"),
    ]
    labels = [f"{level}: {title}, by {who} in {place}, {age}" for level, title, who, place, age in findings]
    buttons = [worker + ". Show only theirs" for worker in workers] + labels
    readout = "Nothing opened yet"

    def activate(index, before, after, message):
        target = before[index]
        ready, node = interaction.walk_to_stop(app, focused, index)
        check_feed_focus(app.tree(), target, ready, node)
        app.key("Return")
        check_feed_state(app.tree(), after, message)
        steps.append({"n": len(steps) + 1, "check": "C4", "name": target, "pass": True, "note": message})

    check_feed_state(app.tree(), buttons, readout)
    for i, worker in enumerate(workers):
        filtered = buttons[:len(workers)] + ["Show all findings"]
        filtered[i] = worker + ", showing only theirs"
        filtered.extend(label for label, row in zip(labels, findings) if row[2] == worker.split(",")[0])
        activate(i, buttons, filtered, readout)
        activate(len(workers), filtered, buttons, readout)
    for i, row in enumerate(findings, len(workers)):
        title = row[1]
        activate(i, buttons, buttons, f"Opened: {title}")


def check_findings(out: Path, result: dict):
    steps = result["steps"]
    sample = None
    try:
        sample = App(FINDINGS_STORY, "light", 960, out, findings_sample=True)
        if not sample.wid:
            raise RuntimeError("no sample window appeared")
        probe_findings(sample, steps)
        result["checks"]["C4"] = {"status": "pass", "note": "4 worker filters and 3 distinct findings verified"}
    except Exception as err:
        note = f"Findings sample step {len(steps) + 1}: {err}"
        steps.append({"n": len(steps) + 1, "check": "C4", "name": "Findings sample", "pass": False, "note": note})
        result["checks"]["C4"] = {"status": "fail", "note": note}
    finally:
        if sample is not None:
            sample.close()


def run_component(slug: str, out_root: Path, only_step: int | None, themes, widths) -> dict:
    out = out_root / slug
    if out.exists() and only_step is None:
        shutil.rmtree(out)
    (out / "shots").mkdir(parents=True, exist_ok=True)
    result = {"slug": slug, "started": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()), "checks": {},
              "shots": {}, "steps": [], "notes": []}
    comp = component_file(slug)

    app = App(slug, themes[0], widths[0], out)
    if not app.wid:
        result["checks"]["C1"] = {"status": "fail", "note": "no window appeared within 60 s"}
        result["panic"] = panic_lines(app.stderr_path)
        app.close()
        return finish(result, out)

    renders, bands, overflow, missing = render_matrix(app, themes, widths)
    result["shots"] = {k: str(v.relative_to(out_root)) for k, v in renders.items() if isinstance(v, Path)}

    # Accessibility snapshot at the default width.
    app.set_width(960)
    tree = app.tree()
    atspi = app.atspi()
    (out / "a11y.json").write_text(json.dumps({"app": tree, "atspi": atspi}, indent=1))
    result["a11y"] = a11y_summary(tree, atspi)

    # C1 renders
    panics = panic_lines(app.stderr_path)
    result["checks"]["C1"] = render_check(renders, themes, widths, app.alive(), panics)
    if panics:
        result["log"] = panics

    # C2 layout (automatic part: nothing past the window edge)
    if overflow:
        worst = min(overflow)
        result["checks"]["C2"] = {"status": "warn", "note": f"content reaches past the window edge at {worst} px",
                                  "detail": overflow}
    elif missing:
        result["checks"]["C2"] = {"status": "warn", "note": "no capture for layout at "
                                  + ", ".join(f"{w} px" for w in missing)}
    else:
        result["checks"]["C2"] = {"status": "pass", "note": "nothing reaches past the window edge"}

    # C3 theme
    result["checks"]["C3"] = theme_check(bands, themes, widths, color_literals(comp))

    # C8: does the story come to rest after it loads?
    if app.settled_at_load is not None:
        result["checks"]["C8"] = {"status": "pass", "note": f"comes to rest {app.settled_at_load:.1f} s after loading"}
    else:
        result["checks"]["C8"] = {"status": "info", "note": "still moving 6 s after loading"}

    # C9 and C6 at 960 in the light theme
    app.set_theme("light")
    result["checks"]["C9"] = a11y_check(tree)
    result["checks"]["C10"] = frame_check(app, frame_baseline(out.parent))

    def open_sample():
        return App(slug, "light", 960, out, interaction_sample=True)

    # Keep ordinary captures animated. C6 and every C12 window need the same requests.
    if slug == ROUTER_STORY:
        app.close()
        app = open_sample()
    kb = keyboard_walk(app)
    result["keyboard"] = kb
    result["checks"]["C6"] = {"status": kb["status"], "note": kb["note"]}
    app.close()

    # C12 interaction states: hover, pressed, cursor, focus, disabled and keyboard, in a fresh window.
    try:
        c12 = interaction.run(open_sample, focused, kb, out, 960, HEIGHT)
        result["interaction"] = c12
        result["checks"]["C12"] = {"status": c12["status"], "note": c12["note"],
                                   "facets": {f: v["status"] for f, v in c12["facets"].items()}}
    except Exception as err:  # noqa: BLE001 (keep the other checks' results)
        # Where it broke, so a driver error can be told from a story's.
        where = traceback.extract_tb(err.__traceback__)[-1]
        result["checks"]["C12"] = {"status": "fail", "note": f"driver error: {type(err).__name__}: {err} "
                                   f"({Path(where.filename).name}:{where.lineno})",
                                   "traceback": traceback.format_exc()}
    if slug == FINDINGS_STORY:
        check_findings(out, result)
    app = App(slug, "light", 960, out)

    # Script steps (C4 and on)
    script = load_script(slug)
    if script:
        play_script(app, script, result, out, only_step)
    app.close()

    sheet = contact_sheet({k: v for k, v in renders.items() if isinstance(v, Path)}, out / "contact.png")
    if sheet:
        result["contact"] = str(sheet.relative_to(out_root))
    return finish(result, out)


def play_script(app: App, script: dict, result: dict, out: Path, only_step: int | None):
    steps = script.get("steps", [])
    ctx = {"shots": {}, "prefix": "step-"}
    if "settle" in script:
        # Stories with a clock that never stops would otherwise wait the full timeout on every step.
        app.settle_timeout = float(script["settle"])
    app.set_theme(script.get("theme", "light"))
    app.set_width(int(script.get("width", 960)))
    # Start with the pointer away from the story, so the first hover is a real move.
    app.hover_at(int(script.get("width", 960)) - 4, HEIGHT - 4)
    if any("cursor" in str(st.get("expect", "")) for st in steps):
        # The cursor over an empty spot is the arrow; cursor checks are judged against it.
        app.rest_cursor = app.cursor_at(int(script.get("width", 960)) - 4, HEIGHT - 4)
    for n, step in enumerate(steps, 1):
        if only_step is not None and n > only_step:
            break
        ok, note = run_step(app, step, ctx)
        rec = {"n": n, "name": step.get("name", ""), "check": step.get("check", "C4"), "pass": ok, "note": note}
        if only_step is None or n == only_step:
            result["steps"].append(rec)
        if not app.alive():
            result["steps"].append({"n": n, "name": "app exited", "check": "C1", "pass": False,
                                    "note": "; ".join(panic_lines(app.stderr_path)[:3])})
            break
    for k, v in ctx["shots"].items():
        if v:
            result["shots"]["step:" + k] = str(v.relative_to(out.parent))
    by = {}
    for s in result["steps"]:
        by.setdefault(s["check"], []).append(s)
    order = {None: 0, "info": 0, "pass": 1, "warn": 2, "fail": 3}
    for c, items in by.items():
        failed = [s for s in items if not s["pass"]]
        status = "fail" if failed else "pass"
        note = ("; ".join(f"step {s['n']} {s['name']}: {s['note']}" for s in failed)
                or f"{len(items)} scripted step(s) pass")
        prev = result["checks"].get(c)
        if prev:
            # Keep what the automatic check found next to what the script found.
            status = max(status, prev.get("status"), key=lambda v: order.get(v, 0))
            note = "; ".join(x for x in [prev.get("note", ""), note] if x)
        result["checks"][c] = {**(prev or {}), "status": status, "note": note}


def a11y_summary(tree: list[dict], atspi: list[dict]) -> dict:
    actionable = [n for n in tree if set(n.get("on_action") or []) - {"Focus"}]
    unnamed = [n for n in actionable if not n.get("label") and not content_name(tree, n)]
    return {"nodes": len(tree), "actionable": len(actionable), "unnamed_actionable": len(unnamed),
            "unnamed": [n.get("element_id") or n.get("id") for n in unnamed][:20],
            "atspi_nodes": len(atspi)}


def finish(result: dict, out: Path) -> dict:
    result["finished"] = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    (out / "results.json").write_text(json.dumps(result, indent=1))
    return result


# ---------------------------------------------------------------- entry


def main():
    ap = argparse.ArgumentParser(prog="qa-runner")
    sub = ap.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("run")
    r.add_argument("slugs", nargs="*")
    r.add_argument("--all", action="store_true")
    r.add_argument("--step", type=int)
    r.add_argument("--out", default=str(QA / "out"))
    r.add_argument("--themes", default=",".join(THEMES))
    r.add_argument("--widths", default=",".join(map(str, WIDTHS)))
    sub.add_parser("list")
    args = ap.parse_args()

    ensure_display()
    if args.cmd == "list":
        print("\n".join(story_slugs()))
        return 0

    ensure_a11y()
    slugs = story_slugs() if args.all else args.slugs
    if not slugs:
        ap.error("name a story or pass --all")
    unknown = [s for s in slugs if s not in stories()]
    if unknown:
        ap.error("no such story: " + ", ".join(unknown) + " (see `list`)")
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    summary = []
    for slug in slugs:
        log(f"== {slug}")
        t0 = time.time()
        try:
            res = run_component(slug, out, args.step, args.themes.split(","), [int(w) for w in args.widths.split(",")])
        except Exception as err:  # noqa: BLE001 (one broken story must not stop the rest)
            log(f"   driver error: {type(err).__name__}: {err}")
            res = {"checks": {"driver": {"status": "fail", "detail": f"{type(err).__name__}: {err}"}}}
        line = " ".join(f"{c}:{v['status']}" for c, v in sorted(res["checks"].items()))
        log(f"   {line}  ({time.time() - t0:.0f}s)")
        summary.append({"slug": slug, "checks": {c: v["status"] for c, v in res["checks"].items()}})
    (out / "summary.json").write_text(json.dumps(summary, indent=1))
    failed = any(v == "fail" for s in summary for v in s["checks"].values())
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
