"""Class-isolated diagnostics for WorldEdit's unmodified upstream core tests."""

import argparse
import hashlib
import json
import os
import subprocess
import zipfile
from collections import Counter
from pathlib import Path

from run import CACHE, HERE, add_cli_option, digest, stage, tool_home
from upstream import distribution
from upstream.core_inputs import inputs, verify
from upstream.game import game_classpath
from upstream.results import DISABLED, IDENTITIES, identities, origins
from upstream.source import REVISION, checkout

# Unique IDs and display names from the pinned release in the pinned source launcher.
EXPECTED_TESTS = "2099e72e77ec36bf6da6a62a4b190c72c4a02f70e026992ee02089439978975b"


# Ordered names and SHA-256s of the 18 test modules and one javac annotation JAR in the pinned source run.
TEST_MODULES = "c0d55a369a0393acdec118e3b6b276e957ea645b6f320f82cf8822f8b24ff3b0"
TEST_FAMILIES = (
    "junit-",
    "jqwik-",
    "mockito-",
    "apiguardian-",
    "opentest4j-",
    "byte-buddy-",
    "objenesis-",
    "error_prone_annotations-",
)


def candidate_inputs(source, folder, pristine, cache):
    engines = [
        row for row in pristine["dependencies"] if row[0].startswith(TEST_FAMILIES)
    ]
    expected = json.dumps(engines, separators=(",", ":")).encode()
    if hashlib.sha256(expected).hexdigest() != TEST_MODULES:
        raise ValueError("Unexpected upstream test engine inventory")
    tests, resources, modules = inputs(
        source, folder, selected={name for name, _ in engines}
    )
    game = game_classpath(cache)
    runtime = engines + [[jar.name, digest(jar)] for jar in game]
    if len({name for name, _ in runtime}) != len(runtime):
        raise ValueError("Duplicate candidate runtime module")
    return (tests, resources, [*modules, *game]), {**pristine, "dependencies": runtime}


def require_isolated_manifest(jar):
    # The JVM follows manifest Class-Path entries even when -cp is explicit.
    with zipfile.ZipFile(jar) as archive:
        manifests = [
            p for p in archive.namelist() if p.upper() == "META-INF/MANIFEST.MF"
        ]
        if len(manifests) > 1 or (
            manifests
            and any(
                line.lower().startswith(b"class-path:")
                for line in archive.read(manifests[0]).splitlines()
            )
        ):
            raise ValueError("Unexpected candidate manifest classpath")


def source_inventory(baseline):
    source = json.loads((baseline / "tests.json").read_text())
    core = source["modules"]["worldedit-core"]
    if (
        source["source"] != REVISION
        or source["gradle_exit_code"] != 0
        or core["origin"] != "source"
        or core["issues"]
        or identities(core["declarations"], core["cases"])
        != IDENTITIES["worldedit-core"]
    ):
        raise ValueError(
            "Use a complete source run from upstream.py at the pinned revision"
        )
    expected = Counter()
    for row in core["cases"]:
        name = row["class"]
        disabled = (name, row["name"]) == DISABLED
        if row["result"] != ("skipped" if disabled else "passed"):
            raise ValueError(f"Invalid source baseline for {name}")
        # Nested tests run with the containing class. The abstract PositionListTest
        # has concrete static subclasses, so select those individually.
        outer = name.split("$", 1)[0]
        expected[name if outer.endswith(".PositionListTest") else outer] += 1
    if "coreInputs" not in source:
        raise ValueError("Rerun upstream.py to record the original core test inputs")
    return expected, source["coreInputs"]


def classpath(paths):
    return os.pathsep.join(map(str, paths))


def compile_launcher(java, output, dependencies):
    launcher = output / "launcher"
    subprocess.run(
        [
            java / "bin/javac",
            "-proc:none",
            "-Xlint:all",
            "-Werror",
            "-cp",
            classpath(dependencies),
            "-d",
            launcher,
            HERE / "upstream/CoreLauncher.java",
            HERE / "upstream/Surface.java",
        ],
        check=True,
    )
    return launcher


def summarize(expected, reports):
    if sorted(row["suite"] for row in reports) != sorted(expected):
        raise ValueError("Missing, duplicate or unexpected suite reports")
    issues = []
    states = Counter()
    ids = set()
    inventory = []
    for row in reports:
        name = row["suite"]
        cases = row["cases"]
        if (
            row["failures"]
            or row["found"] != expected[name]
            or len(cases) != expected[name]
        ):
            issues.append(f"Failed or incomplete suite {name}")
        for case in cases:
            key = case["id"]
            if key in ids:
                raise ValueError(f"Duplicate test identifier {key}")
            ids.add(key)
            inventory.append((name, key, case["name"]))
            states[case["state"]] += 1
            disabled = (name, case["name"]) == DISABLED
            if case["state"] != ("SKIPPED" if disabled else "SUCCESSFUL"):
                issues.append(f"Unexpected status for {key}")
    canonical = json.dumps(sorted(inventory), separators=(",", ":"))
    identity = hashlib.sha256(canonical.encode("ascii")).hexdigest()
    if identity != EXPECTED_TESTS:
        issues.append("Core test IDs or names differ from the pinned release")
    return {
        "counts": dict(states),
        "issues": issues,
        "identity": identity,
        "suites": reports,
    }


def execute(args):
    source = checkout(args.source, args.offline)
    expected, pristine = source_inventory(args.baseline)
    folder = args.baseline / "worldedit-core/test"
    if args.jar:
        paths, observed = candidate_inputs(
            source, folder, pristine, args.shared_server_cache
        )
    else:
        paths, observed = inputs(source, folder), pristine
    verify(paths, observed)
    tests, resources, dependencies = paths
    output = args.out.resolve()
    output.mkdir(parents=True, exist_ok=False)
    java = tool_home("java", args.offline, args.cli)
    launcher = compile_launcher(java, output, dependencies)
    artifact, checksum, version = stage(args, output)
    if args.jar:
        require_isolated_manifest(artifact)
        # javac needs @InlineMe when reading the game Gson class files with
        # -Xlint:all. The annotation JAR is not part of the game runtime.
        dependencies = [
            p for p in dependencies if not p.name.startswith("error_prone_annotations-")
        ]
    source_receipt = (
        digest(args.source_build / distribution.RECEIPT) if args.source_build else None
    )
    runtime = [launcher, tests, resources, artifact, *dependencies]
    prefix = "dev.rustfabric.worldedit.replay."
    with (output / "surface.json").open("w") as stream:
        subprocess.run(
            [
                java / "bin/java",
                "-cp",
                classpath([launcher, *dependencies]),
                prefix + "Surface",
                artifact,
            ],
            cwd=output,
            stdout=stream,
            check=True,
            timeout=90,
        )
    with (output / "run.log").open("w") as stream:
        subprocess.run(
            [
                java / "bin/java",
                "-ea",
                "-Xmx768m",
                "-Xcheck:jni",
                "--enable-native-access=ALL-UNNAMED",
                "-Xlog:class+load=info:file=classes-%p.log:level,tags",
                f"-Drustfabric.cache={output}/natives",
                "-cp",
                classpath(runtime),
                prefix + "CoreLauncher",
                *sorted(expected),
            ],
            cwd=output,
            stdin=subprocess.DEVNULL,
            stdout=stream,
            stderr=subprocess.STDOUT,
            check=True,
            timeout=300,
        )
    verify(paths, observed)
    if digest(artifact, "sha512") != checksum:
        raise ValueError("Test inputs changed during replay")
    reports = list(map(json.loads, (output / "suites.jsonl").read_text().splitlines()))
    summary = summarize(expected, reports)
    classes = origins(output, artifact, [launcher, tests], candidate=bool(args.jar))
    if not classes:
        summary["issues"].append("No implementation classes observed")
    summary.update(
        source=REVISION,
        jar=checksum,
        version=version,
        classes=classes,
        **pristine,
        surface=digest(output / "surface.json"),
    )
    if args.jar:
        # Keep the source manifest for cross-run comparison. This list describes
        # the actual, narrower candidate classpath used above.
        summary["candidate_runtime"] = [
            row
            for row in observed["dependencies"]
            if not row[0].startswith("error_prone_annotations-")
        ]
    if source_receipt:
        summary["source_receipt"] = source_receipt
    (output / "tests.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(
        "Core observations", summary["counts"], "implementation classes", len(classes)
    )
    if summary["issues"]:
        raise SystemExit(f"Incomplete core replay. See {output / 'tests.json'}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    add_cli_option(parser)
    parser.add_argument("--source", type=Path, default=CACHE / REVISION)
    parser.add_argument(
        "--baseline", type=Path, required=True, help="Output of upstream.py source run"
    )
    parser.add_argument("--out", type=Path, required=True)
    choice = parser.add_mutually_exclusive_group(required=True)
    choice.add_argument("--stock", nargs="?", const="download", metavar="REFERENCE_JAR")
    choice.add_argument(
        "--source-build",
        type=Path,
        help="Local distribution from upstream.py --build-reference",
    )
    choice.add_argument("--jar", type=Path, help="Unmodified candidate Fabric JAR")
    parser.add_argument("--offline", action="store_true")
    parser.add_argument(
        "--shared-server-cache",
        type=Path,
        help="Use a prepared private server cache for candidate game libraries",
    )
    execute(parser.parse_args())


if __name__ == "__main__":
    main()
