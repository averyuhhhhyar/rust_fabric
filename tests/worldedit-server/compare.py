"""Compare two complete WorldEdit traces including chat, suggestions and world state."""

import argparse
import json
from collections import Counter
from pathlib import Path

from run import HERE, REFERENCE, digest


def load(folder):
    complete = json.loads((folder / "complete.json").read_text())
    if complete["files"] != {
        file.name: digest(file) for file in folder.glob("*.schem")
    }:
        raise ValueError(f"{folder} has missing or modified schematics")
    for name, file in [("trace", "trace.jsonl"), ("plan", "plan.json")]:
        if digest(folder / file) != complete[name]:
            raise ValueError(f"{folder} has a modified {file}")
    plan = json.loads((folder / "plan.json").read_text())
    if digest(folder / "commands.txt") != plan["script"]:
        raise ValueError(f"{folder} has a modified script")
    rows = list(map(json.loads, (folder / "trace.jsonl").read_text().splitlines()))
    if len(rows) < 3:
        raise ValueError(f"{folder} has no observations")
    env, *observations, end = rows
    if (
        env["record"] != "environment"
        or env["schema"] != 1
        or plan["schema"] != 1
        or env["host"] != plan["host"]
        or env["versions"]["worldedit"] != plan["version"]
        or end["record"] != "complete"
        or end["steps"] != len(observations)
    ):
        raise ValueError(f"{folder} has an incomplete or incompatible trace")
    return plan, env, observations


def compatible(stock, candidate, roundtrip=False):
    plan, env, _ = stock
    other, actual, _ = candidate
    if plan["jar"] != REFERENCE:
        raise ValueError("Use the pinned original WorldEdit release as the first run")

    def inputs(plan, env):
        settings = {k: v for k, v in plan.items() if k not in {"jar", "version"}}
        if roundtrip:
            if (
                settings["script"] != digest(HERE / "interop.txt")
                or not settings["schematic"]
            ):
                raise ValueError("--roundtrip needs an imported file and interop.txt")
            del settings["schematic"]
        server = {k: v for k, v in env.items() if k != "versions"}
        versions = {k: v for k, v in env["versions"].items() if k != "worldedit"}
        return {**settings, **server, **versions}

    left = inputs(plan, env)
    right = inputs(other, actual)
    keys = sorted(k for k in left.keys() | right if left.get(k) != right.get(k))
    if keys:
        raise ValueError("Run inputs differ in " + ", ".join(keys))


def styles(spans):
    """Component boundaries can differ while rendering identical styled text."""
    result = []
    for span in spans:
        style = {k: v for k, v in span.items() if k != "text"}
        if result and result[-1][0] == style:
            result[-1][1] += span["text"]
        elif span["text"]:
            result.append([style, span["text"]])
    return result


def fields(row):
    messages = row["messages"]
    return {
        "messages": [[m["text"], m["overlay"]] for m in messages],
        "style": [styles(m["spans"]) for m in messages],
        "suggestions": row["suggestions"],
        "position": row["position"],
        "items": row["items"],
        **{k: v for k, v in row["volume"].items() if k != "sample"},
    }


def compare(stock, candidate):
    mismatches = []
    counts = Counter()
    groups = Counter()
    failed = Counter()
    for step, (left, right) in enumerate(zip(stock, candidate, strict=True), start=1):
        identity = {k: left[k] for k in ("step", "record", "group", "actor", "input")}
        if step != identity["step"] or any(right[k] != v for k, v in identity.items()):
            raise ValueError(f"Unexpected script order at step {step}")
        groups[left["group"]] += 1
        wanted = fields(left)
        got = fields(right)
        differences = {
            k: {"stock": wanted[k], "candidate": got[k]}
            for k in wanted
            if got[k] != wanted[k]
        }
        if "messages" in differences:
            differences.pop("style", None)  # Report style alone only for matching text.
        if differences:
            counts.update(differences.keys())
            failed[left["group"]] += 1
            mismatches.append({**identity, "differences": differences})
    return {
        "steps": len(stock),
        "matching": len(stock) - len(mismatches),
        "groups": {
            k: {"steps": v, "matching": v - failed[k]} for k, v in groups.items()
        },
        "counts": dict(counts),
        "mismatches": mismatches,
    }


def print_summary(report, limit):
    print(f"{report['matching']}/{report['steps']} observations match exactly")
    if report.get("artifacts"):
        print("Schematic outputs differ", report["artifacts"])
    for group, count in report["groups"].items():
        print(f"  {group}: {count['matching']}/{count['steps']}")
    for mismatch in report["mismatches"][:limit]:
        print(f"#{mismatch['step']} {mismatch['actor']} {mismatch['input']}")
        for name, d in mismatch["differences"].items():
            print(f"  {name}: {str(d['stock'])[:150]} -> {str(d['candidate'])[:150]}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stock", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--json", type=Path, help="Write all field differences")
    parser.add_argument(
        "--limit", type=int, default=8, help="Print this many differences"
    )
    parser.add_argument(
        "--roundtrip",
        action="store_true",
        help="Compare interop.txt results for different imported schematics",
    )
    args = parser.parse_args()
    try:
        stock = load(args.stock)
        candidate = load(args.candidate)
        compatible(stock, candidate, args.roundtrip)
        report = compare(stock[2], candidate[2])
        files = {
            name: sorted(p.name for p in folder.glob("*.schem"))
            for name, folder in (("stock", args.stock), ("candidate", args.candidate))
        }
        if files["stock"] != files["candidate"]:
            report["artifacts"] = files
    except (OSError, ValueError, KeyError) as e:
        parser.error(str(e))
    print_summary(report, args.limit)
    if args.json:
        args.json.write_text(json.dumps(report, indent=2) + "\n")
    if report["mismatches"] or report.get("artifacts"):
        raise SystemExit(1)


if __name__ == "__main__":
    main()
