#!/usr/bin/env python3
"""Builds the comparison tables of RESULTS.md from harness result files.

    tables.py TERN.json WEFT_ANIMATED.json WEFT_STARTUP.json

Every number is a median the harness wrote into a `summary` of one of the three JSON files; the
noisy-run counts come from the `.md` beside each (same stem). Nothing is computed from other
numbers except the ratio columns, which say so.
"""
import json
import re
import sys
from pathlib import Path

tern_path, anim_path, start_path = map(Path, sys.argv[1:4])
tern = json.loads(tern_path.read_text())["summary"]
weft = json.loads(anim_path.read_text())["summary"]
weft["startup"] = json.loads(start_path.read_text())["summary"]["startup"]

NAMES = {"weft": "Weft", "stencil": "StencilKit", "electron": "Electron", "gpui": "GPUI", "rune": "Rune"}
ORDER = ["weft", "stencil", "electron", "gpui", "rune"]


def noisy(md_path: Path) -> dict:
    """{(case, framework label): (valid, runs, noisy)} from a harness .md."""
    out, case = {}, None
    for line in md_path.with_suffix(".md").read_text().splitlines():
        if line.startswith("## "):
            case = line[3:].strip()
        elif line.startswith("| ") and case and not line.startswith(("| framework", "| ---")):
            cells = [c.strip() for c in line.strip("|").split("|")]
            m = re.fullmatch(r"(\d+) / (\d+)", cells[-2])
            if m:
                out[(case, cells[0])] = (int(m[1]), int(m[2]), int(cells[-1]))
    return out


flags = {
    "weft": {**noisy(anim_path), **noisy(start_path)},
    "tern": noisy(tern_path),
}


def get(summary, case, fw, key):
    return summary.get(case, {}).get(fw, {}).get(key, {}).get("median")


def num(x, digits=0):
    if x is None:
        return "–"
    if digits == 0 and abs(x) < 10:
        digits = 1
    if digits == 0 and abs(x) < 100:
        digits = 1
    return f"{x:,.{digits}f}"


def noise(fw, case):
    src = flags["weft"] if fw == "weft" else flags["tern"]
    v = src.get((case, "weft" if fw == "weft" else NAMES[fw]))
    return "–" if v is None else f"{v[2]} of {v[1]}"


rows = []
for case in ["startup", "list", "list-idiomatic", "text", "grid", "anim"]:
    mem_key = "idle_pss_mib" if case == "startup" else "peak_pss_mib"
    mem_label = "idle memory (MiB)" if case == "startup" else "peak memory (MiB)"
    head = ["framework", "launch → first frame (ms)", mem_label]
    if case != "startup":
        head += ["fps", "CPU / frame (ms)"]
    else:
        head += ["idle CPU (% of a core)"]
    head += ["noisy runs"]
    rows.append(f"#### `{case}`\n")
    rows.append("| " + " | ".join(head) + " |")
    rows.append("| --- | " + " | ".join(["---:"] * (len(head) - 1)) + " |")
    for fw in ORDER:
        s = weft if fw == "weft" else tern
        if fw != "weft" and get(s, case, fw, "launch_ms") is None:
            continue
        cells = [NAMES[fw], num(get(s, case, fw, "launch_ms")), num(get(s, case, fw, mem_key))]
        if case != "startup":
            cells += [num(get(s, case, fw, "fps")), num(get(s, case, fw, "cpu_ms_per_frame"), 2)]
        else:
            cells += [num(get(s, case, fw, "idle_cpu_pct"), 2)]
        cells += [noise(fw, case)]
        rows.append("| " + " | ".join(cells) + " |")
    rows.append("")

# Ratio of Weft's CPU per frame to each framework's, the one comparison that does not depend on pacing.
rows.append("#### Weft's CPU per frame against each framework's (× higher; both machines' numbers as measured)\n")
rows.append("| case | " + " | ".join(NAMES[f] for f in ORDER[1:]) + " |")
rows.append("| --- | " + " | ".join(["---:"] * (len(ORDER) - 1)) + " |")
for case in ["list", "list-idiomatic", "text", "grid", "anim"]:
    w = get(weft, case, "weft", "cpu_ms_per_frame")
    cells = []
    for fw in ORDER[1:]:
        t = get(tern, case, fw, "cpu_ms_per_frame")
        cells.append("–" if not (w and t) else f"{w / t:.1f}×")
    rows.append(f"| `{case}` | " + " | ".join(cells) + " |")
print("\n".join(rows))
