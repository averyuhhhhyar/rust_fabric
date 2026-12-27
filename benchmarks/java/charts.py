#!/usr/bin/env python3
"""Plot Meter JSON as standalone SVGs. No external plotting packages required."""
import argparse
import json
import math
from collections import defaultdict
from html import escape
from pathlib import Path


def cell(x, y, text, limit=None, style=""):
    # Some renderers ignore textLength. Allow two monospace cells for
    # wide labels even there. Never abbreviate a numeric result.
    text = str(text)
    if limit and not text.isascii():
        limit //= 2
    if limit and len(text) > limit:
        split = limit // 2
        text = text[:split] + "…" + text[split + 1 - limit:]
    units = len(text) + sum(not c.isascii() and c != "…" for c in text)
    return (f'<text x="{x}" y="{y}" class="{style}" textLength="{9 * units}" '
            f'lengthAdjust="spacingAndGlyphs">{escape(text)}</text>')


def compact(value, signed=False):
    # Limit the width without rounding a tiny nonzero change to 0.00%.
    if abs(value) >= 1e7 or 0 < abs(value) < .005:
        return f"{value:+.3g}" if signed else f"{value:.3g}"
    return f"{value:+.2f}" if signed else f"{value:,.2f}"


def bar_width(value, largest):
    # Dividing first also keeps subnormal medians on a finite scale.
    return 450 * (value / largest) if largest else 0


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
        f'<svg xmlns="http://www.w3.org/2000/svg" role="img" width="1370" height="{size}" viewBox="0 0 1370 {size}">',
        '<title>Latency per operation by workload</title>',
        '<style>text{font:14px system-ui;fill:#172a3a}text[textLength]{font-family:monospace}.head{font-weight:700}</style>',
        f'<rect width="1370" height="{size}" fill="white"/>',
        '<text x="20" y="28" class="head">Median nanoseconds per operation</text>',
        '<text x="20" y="52">Each workload has its own scale. Whiskers show the 95% bootstrap interval when available.</text>',
        '<text x="760" y="80" class="head">ns/op</text>',
        '<text x="875" y="80" class="head">Paired change [95%]</text>',
        '<text x="1230" y="80" class="head">B/op</text>',
    ]
    y = 100
    for case, rows in groups:
        y += 16
        lines.append(cell(20, y, case, 130, "head"))
        largest = max(bounds(row)[2] for row in rows)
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
                delta = compact(paired, signed=True) + "%"
                if "bootstrap95" in change:
                    delta += f" [{low:+.3g}, {high:+.3g}]"
                    if high < 0:
                        color = "#236988"
                    elif low > 0:
                        color = "#b55315"
            memory = compact(interval(allocated, 0)[1]) if allocated else "—"
            lines.extend([
                '<g>',
                f'<title>{escape(variant)} — {value:.4g} ns/op</title>',
                cell(30, y, variant, 26),
                f'<rect x="280" y="{y-13}" width="{bar_width(value, largest):.2f}" height="18" fill="{color}"/>',
                cell(760, y, f"{value:,.3g}"),
                cell(875, y, delta),
                cell(1230, y, memory),
            ])
            if hi > lo:
                left, right = 280 + bar_width(lo, largest), 280 + bar_width(hi, largest)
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
