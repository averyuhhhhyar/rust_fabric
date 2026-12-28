"""Compare two complete WorldEdit traces including chat, suggestions and world state."""

import argparse
import json
from collections import Counter
from pathlib import Path

from matrix import plan as matrix_plan
from run import CLIENTS, HERE, REFERENCE, digest
from upstream import distribution

# net.minecraft.network.chat.TextColor permits the same color as a name or RGB.
COLORS = {
    "black": "000000",
    "dark_blue": "0000aa",
    "dark_green": "00aa00",
    "dark_aqua": "00aaaa",
    "dark_red": "aa0000",
    "dark_purple": "aa00aa",
    "gold": "ffaa00",
    "gray": "aaaaaa",
    "dark_gray": "555555",
    "blue": "5555ff",
    "green": "55ff55",
    "aqua": "55ffff",
    "red": "ff5555",
    "light_purple": "ff55ff",
    "yellow": "ffff55",
    "white": "ffffff",
}


def validate_replacements(row):
    """Brigadier offsets index Java UTF-16 units, including lone surrogates."""

    def units(text):
        return text.encode("utf-16-le", errors="surrogatepass")

    original = units(row["input"])

    def bounds(item):
        start, end = item["from"], item["to"]
        if (
            type(start) is not int
            or type(end) is not int
            or not 0 <= start <= end <= len(original) // 2
        ):
            raise ValueError("Invalid suggestion range")
        return 2 * start, 2 * end

    left, right = bounds(row["replacement"])
    for item in row["suggestions"]:
        start, end = bounds(item)
        if start < left or end > right:
            raise ValueError("Suggestion outside the aggregate replacement range")
        if original[:start] + units(item["text"]) + original[end:] != units(
            item["applied"]
        ):
            raise ValueError("Suggestion does not produce the recorded replacement")


def editor(plan):
    if "source_revision" in plan or plan.get("jar") == REFERENCE:
        return "worldedit"
    return "rustedit"


def versions(plan, env):
    expected = editor(plan)
    actual = env["versions"]
    if (
        set(actual) & {"rustedit", "worldedit"} != {expected}
        or actual[expected] != plan["version"]
    ):
        raise ValueError(f"Expected only {expected} at the recorded version")
    return {k: v for k, v in actual.items() if k != expected}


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
    versions(plan, env)
    if (
        env["record"] != "environment"
        or env["schema"] != 1
        or plan["schema"] != 1
        or env["host"] != plan["host"]
        or end["record"] != "complete"
        or end["steps"] != len(observations)
        or end["timeouts"]
        or any(row["outcome"] == "timeout" for row in observations)
    ):
        raise ValueError(f"{folder} has an incomplete or incompatible trace")
    capture = plan.get("selection_packets", False)
    if (capture and plan["host"] != "dedicated") or any(
        isinstance(row.get("updates"), list) != (capture and row["record"] != "suggest")
        for row in observations
    ):
        raise ValueError(f"{folder} has inconsistent block packet capture")
    if plan["host"] in CLIENTS and (
        not plan.get("client_options")
        or any("serverMessages" not in row for row in observations)
    ):
        raise ValueError(f"{folder} lacks independent client and server observations")
    for row in observations:
        if "replacement" in row:
            validate_replacements(row)
    return plan, env, observations


def compatible(stock, candidate, roundtrip=False, *, source_build=None):
    plan, env, _ = stock
    other, actual, _ = candidate
    if source_build is not None:
        receipt = distribution.verify(source_build)
        if (
            plan.get("source_revision") != receipt["revision"]
            or plan["jar"] != receipt["jar"]
            or plan["version"] != receipt["version"]
        ):
            raise ValueError("Use the recorded source build as the first run")
    elif "source_revision" in plan or plan["jar"] != REFERENCE:
        raise ValueError("Use the pinned original WorldEdit release as the first run")

    if editor(other) != "rustedit":
        raise ValueError("Supply the source build as the first run")

    def inputs(plan, env):
        settings = {
            k: v
            for k, v in plan.items()
            if k not in {"jar", "version", "source_revision"}
        }
        if roundtrip:
            if (
                settings["script"] != digest(HERE / "interop.txt")
                or not settings["schematic"]
            ):
                raise ValueError("--roundtrip needs an imported file and interop.txt")
            del settings["schematic"]
        server = {k: v for k, v in env.items() if k != "versions"}
        return {**settings, **server, **versions(plan, env)}

    left = inputs(plan, env)
    right = inputs(other, actual)
    keys = sorted(k for k in left.keys() | right if left.get(k) != right.get(k))
    if keys:
        raise ValueError("Run inputs differ in " + ", ".join(keys))


def canonical(value):
    if isinstance(value, list):
        return [canonical(item) for item in value]
    if isinstance(value, dict):
        result = {key: canonical(child) for key, child in value.items()}
        color = result.get("color")
        if isinstance(color, str):
            result["color"] = COLORS.get(color, color.removeprefix("#").lower())
        return result
    return value


def styles(spans):
    """Component boundaries can differ while rendering identical styled text."""
    result = []
    for span in spans:
        style = canonical({k: v for k, v in span.items() if k != "text"})
        if result and result[-1][0] == style:
            result[-1][1] += span["text"]
        elif span["text"]:
            result.append([style, span["text"]])
    return result


def fields(row):
    messages = row["messages"]
    server = {}
    if "serverMessages" in row:
        server["serverMessages"] = [
            [m["text"], m["overlay"], styles(m["spans"])] for m in row["serverMessages"]
        ]
    return {
        **server,
        "updates": row.get("updates"),
        "outcome": row["outcome"],
        "messages": [[m["text"], m["overlay"]] for m in messages],
        "style": [styles(m["spans"]) for m in messages],
        "suggestions": row["suggestions"],
        "replacement": row.get("replacement"),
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


def probe_coverage(report, file, script):
    data = json.loads(file.read_text())
    checksum = digest(script)
    suite = next(
        (k for k, v in data["suites"].items() if v["script"] == checksum),
        None,
    )
    if suite is None:
        raise ValueError("The given coverage manifest describes another script")
    # A manifest with a deleted case can still have the right script digest.
    # Reconstruct every path, switch, value, setup step and permission list.
    expected, scripts = matrix_plan(
        (file.parent / "catalog.json").read_bytes(), scope=data.get("scope", "full")
    )
    if data != expected or script.read_bytes() != scripts[suite]:
        raise ValueError("Generated probes differ from the installed command catalog")
    steps = {}
    groups = {}
    for line, text in enumerate(script.read_text().splitlines(), 1):
        if text.startswith("["):
            command = text.removeprefix(f"[{suite} ").removesuffix("]")
            groups[command] = set()
        elif text.strip() and not text.startswith("#"):
            steps[line] = len(steps) + 1
            groups[command].add(steps[line])
    if report["steps"] != len(steps):
        raise ValueError("The report does not cover the complete script")
    failures = {row["step"] for row in report["mismatches"]}
    cases = data["suites"][suite]["cases"]
    probe_steps = {steps[case["line"]] for case in cases}
    for case in cases:
        step = steps[case["line"]]
        setup = groups[case["command"]] - probe_steps
        case.update(
            step=step,
            matches=step not in failures,
            setup_matches=setup.isdisjoint(failures),
        )
    coverage = {
        "suite": suite,
        "deprecated": data["deprecated"],
        "handlers": len(groups),
        "matching_handlers": sum(
            group.isdisjoint(failures) for group in groups.values()
        ),
        "count": len(cases),
        "matching": sum(case["matches"] for case in cases),
        "matching_with_setup": sum(
            case["matches"] and case["setup_matches"] for case in cases
        ),
        "cases": cases,
    }
    if "scope" in data:
        coverage.update(scope=data["scope"], omitted=data["omitted"], full=data["full"])
    return coverage


def print_summary(report, limit):
    print(f"{report['matching']}/{report['steps']} observations match exactly")
    if report.get("artifacts"):
        print("Schematic outputs differ", report["artifacts"])
    if probes := report.get("probes"):
        if "scope" in probes:
            total = probes["full"]["flags" if probes["suite"] == "flag" else "paths"]
            print(f"{probes['scope']} covers {probes['count']}/{total} catalog probes")
        print(
            f"{probes['matching']}/{probes['count']} {probes['suite']} probes match, excluding setup"
        )
        print(
            f"{probes['matching_with_setup']}/{probes['count']} probes and "
            f"{probes['matching_handlers']}/{probes['handlers']} handlers match including setup"
        )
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
    parser.add_argument(
        "--source-build",
        type=Path,
        metavar="DIR",
        help="Validate the first run against this trusted local source build",
    )
    parser.add_argument("--json", type=Path, help="Write all field differences")
    parser.add_argument(
        "--rustedit",
        type=Path,
        metavar="CATALOG",
        help="Also check against RustEdit's expected presentation using the WorldEdit catalog",
    )
    parser.add_argument(
        "--coverage",
        type=Path,
        help="Use the generated coverage.json to separate probes from setup",
    )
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
        compatible(stock, candidate, args.roundtrip, source_build=args.source_build)
        report = compare(stock[2], candidate[2])
        if args.rustedit:
            from editor_theme import themed

            catalog = args.rustedit.read_bytes()
            if (
                args.coverage
                and catalog != (args.coverage.parent / "catalog.json").read_bytes()
            ):
                raise ValueError(
                    "Presentation and coverage require the same command catalog"
                )
            report["rustedit"] = themed(
                stock[2], candidate[2], catalog, candidate[0]["version"], compare
            )
        if args.source_build:
            report["source_revision"] = stock[0]["source_revision"]
            report["reference_jar"] = stock[0]["jar"]
            report["candidate_jar"] = candidate[0]["jar"]
        if args.coverage:
            targets = [report]
            if args.rustedit:
                targets.append(report["rustedit"])
            for result in targets:
                result["probes"] = probe_coverage(
                    result, args.coverage, args.stock / "commands.txt"
                )
        files = {
            name: sorted(p.name for p in folder.glob("*.schem"))
            for name, folder in (("stock", args.stock), ("candidate", args.candidate))
        }
        if files["stock"] != files["candidate"]:
            report["artifacts"] = files
    except (OSError, ValueError, KeyError) as e:
        parser.error(str(e))
    print_summary(report, args.limit)
    if args.rustedit:
        print("After applying the expected RustEdit presentation to command messages")
        print_summary(report["rustedit"], args.limit)
    if args.json:
        args.json.write_text(json.dumps(report, indent=2) + "\n")
    if report.get("rustedit", report)["mismatches"] or report.get("artifacts"):
        raise SystemExit(1)


if __name__ == "__main__":
    main()
