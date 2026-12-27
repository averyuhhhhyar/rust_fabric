"""Compare observed upstream core test IDs, including gaps after discovery errors."""

import argparse
import json
from collections import Counter
from pathlib import Path

from caller_replay import read_artifact, verify_manifest
from core_replay import source_inventory, summarize
from run import CACHE, REFERENCE, digest
from upstream import distribution
from upstream.core_inputs import directory_manifest, inputs
from upstream.game import game_classpath
from upstream.results import origins
from upstream.source import REVISION


def verify_source_role(recorded, build):
    if build is None:
        if "source_receipt" in recorded:
            raise ValueError(
                "Use a source-built replay only as the explicit source reference"
            )
        return
    original = distribution.verify(build)
    if (
        recorded.get("source_receipt") != digest(build / distribution.RECEIPT)
        or recorded["jar"] != original["jar"]
        or recorded["version"] != original["version"]
        or recorded["issues"]
    ):
        raise ValueError("Expected a passing core replay of this source build")


def replay(folder, expected, pristine, tests, *, stock, build=None, game=None):
    jar, checksum, _ = read_artifact(
        folder, pristine, stock, game=game, source=build is not None
    )
    verify_manifest(jar, stock=stock)
    reports = list(map(json.loads, (folder / "suites.jsonl").read_text().splitlines()))
    observed = summarize(expected, reports)
    launcher = folder / "launcher"
    observed["classes"] = origins(
        folder, jar, [launcher, tests], candidate=not stock and build is None
    )
    if not observed["classes"]:
        observed["issues"].append("No implementation classes observed")
    recorded = json.loads((folder / "tests.json").read_text())
    verify_source_role(recorded, build)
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


def compare(
    baseline, source, control, candidate, *, source_build=None, shared_server_cache=None
):
    expected, pristine = source_inventory(baseline)
    tests, _, _ = inputs(source.resolve(), baseline / "worldedit-core/test")
    left, reference, launcher = replay(
        control,
        expected,
        pristine,
        tests,
        stock=source_build is None,
        build=source_build,
    )
    # A source build can also be compared to the pinned Java distribution.
    # Only a mod candidate ran with the isolated server runtime.
    release = digest(candidate / "worldedit.jar", "sha512") == REFERENCE
    game = None
    if not release:
        game = [
            [path.name, digest(path)] for path in game_classpath(shared_server_cache)
        ]
    right, artifact, other = replay(
        candidate, expected, pristine, tests, stock=release, game=game
    )
    if launcher != other:
        raise ValueError("Different core launcher classes")
    if reference == artifact:
        raise ValueError("The candidate must differ from the reference")
    counts, cases = compare_cases(left["suites"], right["suites"])
    return {
        "source": REVISION,
        "referenceKind": "source" if source_build else "release",
        "reference": reference,
        "candidateKind": "release" if artifact == REFERENCE else "candidate",
        "candidate": artifact,
        "counts": counts,
        "issues": right["issues"],
        "cases": cases,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=Path, default=CACHE / REVISION)
    parser.add_argument("--baseline", type=Path, required=True, help="Source run")
    control = parser.add_mutually_exclusive_group(required=True)
    control.add_argument("--stock", type=Path, help="Pinned release core replay")
    control.add_argument(
        "--source-replay", type=Path, help="Core replay of the local Java distribution"
    )
    parser.add_argument(
        "--source-build",
        type=Path,
        help="Local distribution from upstream.py --build-reference",
    )
    parser.add_argument(
        "--candidate", type=Path, required=True, help="Candidate core replay"
    )
    parser.add_argument("--out", type=Path, required=True, help="New JSON file")
    parser.add_argument(
        "--shared-server-cache",
        type=Path,
        help="Use the same verified server libraries as the candidate replay",
    )
    args = parser.parse_args()
    if bool(args.source_replay) != bool(args.source_build):
        parser.error("--source-replay and --source-build must be supplied together")
    result = compare(
        args.baseline,
        args.source,
        args.stock or args.source_replay,
        args.candidate,
        source_build=args.source_build,
        shared_server_cache=args.shared_server_cache,
    )
    with args.out.open("x") as stream:
        stream.write(json.dumps(result, indent=2) + "\n")
    print("Core test identities", result["counts"])
    if result["issues"] or set(result["counts"]) != {"matched"}:
        raise SystemExit(f"Incomplete or different core replay. See {args.out}")


if __name__ == "__main__":
    main()
