"""Compare observed upstream core test IDs, including gaps after discovery errors."""

import argparse
import json
from collections import Counter
from pathlib import Path

from caller_replay import read_artifact, verify_manifest
from core_replay import source_inventory, summarize
from run import CACHE
from upstream.core_inputs import directory_manifest, inputs
from upstream.results import origins
from upstream.source import REVISION


def replay(folder, expected, pristine, tests, *, stock):
    jar, checksum, _ = read_artifact(folder, pristine, stock)
    verify_manifest(jar, stock=stock)
    reports = list(map(json.loads, (folder / "suites.jsonl").read_text().splitlines()))
    observed = summarize(expected, reports)
    launcher = folder / "launcher"
    observed["classes"] = origins(folder, jar, [launcher, tests])
    if not observed["classes"]:
        observed["issues"].append("No implementation classes observed")
    recorded = json.loads((folder / "tests.json").read_text())
    if any(recorded[key] != value for key, value in observed.items()):
        raise ValueError(f"Replay no longer matches its evidence at {folder}")
    return observed, checksum, directory_manifest(launcher)


def compare_cases(reference, candidate):
    # summarize has already rejected duplicate unique IDs on either side.
    def by_id(suites):
        return {
            (suite["suite"], case["id"]): case
            for suite in suites
            for case in suite["cases"]
        }

    left = by_id(reference)
    right = by_id(candidate)
    rows = []
    counts = Counter()
    for key in sorted(left.keys() | right.keys()):
        expected, actual = left.get(key), right.get(key)
        if not expected:
            status = "unexpected"
        elif not actual:
            status = "missing"
        elif expected["name"] != actual["name"]:
            status = "renamed"
        elif expected["state"] != actual["state"]:
            status = "changed"
        else:
            status = "matched"
        counts[status] += 1
        rows.append(
            {
                "suite": key[0],
                "id": key[1],
                "status": status,
                "expected": expected and expected["state"],
                "observed": actual and actual["state"],
                "name": expected and expected["name"],
                "observedName": actual and actual["name"],
            }
        )
    return dict(counts), rows


def compare(baseline, source, stock, candidate):
    expected, pristine = source_inventory(baseline)
    tests, _, _ = inputs(source.resolve(), baseline / "worldedit-core/test")
    left, reference, launcher = replay(stock, expected, pristine, tests, stock=True)
    right, artifact, other = replay(candidate, expected, pristine, tests, stock=False)
    if launcher != other:
        raise ValueError("Different core launcher classes")
    if reference == artifact:
        raise ValueError("The candidate must differ from the pinned release")
    counts, cases = compare_cases(left["suites"], right["suites"])
    return {
        "source": REVISION,
        "reference": reference,
        "candidate": artifact,
        "counts": counts,
        "issues": right["issues"],
        "cases": cases,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=Path, default=CACHE / REVISION)
    parser.add_argument("--baseline", type=Path, required=True, help="Source run")
    parser.add_argument("--stock", type=Path, required=True, help="Pinned core replay")
    parser.add_argument(
        "--candidate", type=Path, required=True, help="Candidate core replay"
    )
    parser.add_argument("--out", type=Path, required=True, help="New JSON file")
    args = parser.parse_args()
    result = compare(args.baseline, args.source, args.stock, args.candidate)
    with args.out.open("x") as stream:
        stream.write(json.dumps(result, indent=2) + "\n")
    print("Core test identities", result["counts"])
    if result["issues"] or set(result["counts"]) != {"matched"}:
        raise SystemExit(f"Incomplete or different core replay. See {args.out}")


if __name__ == "__main__":
    main()
