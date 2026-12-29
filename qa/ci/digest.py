"""Print one compact line per story with the facts a behaviour verdict needs.

    digest.py <run dir>

Each line is `QA-DIGEST <json>`: the enabled parts with their hover and press
status, the Tab stops, the stops with no visible focus, and each check's
status with the notes of its failed steps.
"""
import json
import sys
from pathlib import Path

for f in sorted(Path(sys.argv[1]).glob("*/results.json")):
    d = json.loads(f.read_text())
    parts = [p for p in (d.get("interaction") or {}).get("parts", []) if not p.get("disabled")]
    kb = d.get("keyboard") or {}
    failed = [s for s in d.get("steps") or [] if s.get("pass") is False]
    checks = {
        c: {
            "status": v.get("status"),
            "failed": [f"{s.get('name', '')}: {s.get('note', '')}" for s in failed if s.get("check") == c][:6],
        }
        for c, v in (d.get("checks") or {}).items()
    }
    print("QA-DIGEST " + json.dumps({
        "slug": f.parent.name,
        "parts": [{k: (p.get("facets", {}).get(k) or {}).get("status") for k in ("hover", "pressed")} for p in parts],
        "tab_stops": kb.get("tab_stops"),
        "no_visible_change": len(kb.get("no_visible_change") or []),
        "checks": checks,
    }, separators=(",", ":")))
