#!/usr/bin/env python3
"""Plot Meter JSON as standalone SVGs. No external plotting packages required."""
import argparse
from collections import defaultdict
from html import escape
import json
import math
from pathlib import Path


def label(value, max_chars):
    value = str(value)
    return escape(value if len(value) <= max_chars else value[:max_chars - 1] + "…")


def interval(stat, minimum):
    """Validate the reported interval, including the units of its lower bound."""
    middle = stat["median"]
    lo, hi = stat.get("bootstrap95", [middle, middle])
    if any(not math.isfinite(x) for x in [lo, middle, hi]) or not minimum <= lo <= middle <= hi:
        raise ValueError("Invalid measurement interval")
    return lo, middle, hi


def bounds(row):
    return interval(row["metrics"]["ns_op"]["value"], 0)


def render(groups):
    size = 106 + sum(48 + 30 * len(rows) for _, rows in groups)
    lines = [
        f'<svg xmlns="http://www.w3.org/2000/svg" role="img" viewBox="0 0 1240 {size}">',
        '<title>Latency per operation by workload</title>',
        '<style>text{font:14px system-ui;fill:#172a3a}.head{font-weight:700}</style>',
        f'<rect width="1240" height="{size}" fill="white"/>',
        '<text x="20" y="28" class="head">Median nanoseconds per operation</text>',
        '<text x="20" y="52">Each workload has its own scale. Whiskers show the 95% bootstrap interval when available.</text>',
        '<text x="760" y="80" class="head">ns/op</text>',
        '<text x="875" y="80" class="head">Paired change [95%]</text>',
        '<text x="1100" y="80" class="head">B/op</text>',
    ]
    y = 100
    for case, rows in groups:
        y += 16
        lines.append(f'<text x="20" y="{y}" class="head">{label(case, 94)}</text>')
        largest = max(bounds(row)[2] for row in rows)
        scale = 450 / largest if largest > 0 else 1
        for row in rows:
            y += 30
            variant = row["variant"]
            lo, value, hi = bounds(row)
            change = row["metrics"]["ns_op"].get("change_pct")
            allocated = row["metrics"]["bytes_op"]["value"]
            color, delta = "#65798a", "—"
            if variant == row["baseline"]:
                color, delta = "#394655", "Control"
            elif change:
                low, paired, high = interval(change, -100)
                delta = f"{paired:+.2f}%"
                if "bootstrap95" in change:
                    delta += f" [{low:+.3g}, {high:+.3g}]"
                    if high < 0:
                        color = "#236988"
                    elif low > 0:
                        color = "#b55315"
            memory = f'{interval(allocated, 0)[1]:,.2f}' if allocated else "—"
            lines.extend([
                '<g>',
                f'<title>{escape(variant)} — {value:.4g} ns/op</title>',
                f'<text x="30" y="{y}">{label(variant, 28)}</text>',
                f'<rect x="280" y="{y-13}" width="{value*scale:.2f}" height="18" fill="{color}"/>',
                f'<text x="760" y="{y}">{value:,.3g}</text>',
                f'<text x="875" y="{y}">{delta}</text>',
                f'<text x="1100" y="{y}">{memory}</text>',
            ])
            if hi > lo:
                left, right = 280 + lo * scale, 280 + hi * scale
                lines.append(f'<path d="M{left:.2f} {y-4}H{right:.2f}M{left:.2f} {y-9}v10'
                             f'M{right:.2f} {y-9}v10" stroke="#10202d" fill="none" stroke-width="2"/>')
            lines.append("</g>")
        y += 32
    lines.append("</svg>")
    return "\n".join(lines) + "\n"


def write(folder, destination=None):
    groups = defaultdict(list)
    for row in json.loads((folder / "summary.json").read_text()):
        groups[row["case"]].append(row)
    if not groups:
        raise ValueError("No measured cases")
    if destination is not None:
        destination.mkdir(parents=True)
    cases = list(groups.items())
    for page, start in enumerate(range(0, len(cases), 5), 1):
        path = (destination or folder) / f"latency-{page:03}.svg"
        path.write_text(render(cases[start:start + 5]), encoding="utf-8")
        yield path


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path, help="Meter results containing summary.json")
    parser.add_argument("--out", type=Path, help="Fresh chart folder for archived measurements")
    args = parser.parse_args()
    for page in write(args.folder, args.out):
        print(page)
