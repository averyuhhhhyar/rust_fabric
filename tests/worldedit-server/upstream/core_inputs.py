"""Fingerprint the actual pinned test classes, resources and runtime dependencies."""

import json
import os
from pathlib import Path

from run import digest

from upstream.results import DISABLED, EXPECTED, IDENTITIES, identities
from upstream.source import REVISION


def input_key(module):
    return module.removeprefix("worldedit-") + "Inputs"


def baseline(folder):
    """Require all original test tasks, including the separate platform check."""
    report = json.loads((folder / "tests.json").read_text())
    if (
        report["source"] != REVISION
        or "jar" in report
        or report["gradle_exit_code"] != 0
        or set(report["modules"]) != set(EXPECTED)
        or report["platform_transform"]["result"] != "passed"
    ):
        raise ValueError("Expected a complete pinned WorldEdit source baseline")
    for module, result in report["modules"].items():
        if (
            result["origin"] != "source"
            or result["issues"]
            or not result["classes"]
            or identities(result["declarations"], result["cases"]) != IDENTITIES[module]
            or any(
                row["result"]
                != ("skipped" if (row["class"], row["name"]) == DISABLED else "passed")
                for row in result["cases"]
            )
        ):
            raise ValueError(f"Invalid source baseline for {module}")
        if input_key(module) not in report:
            raise ValueError(f"Rerun upstream.py from source to record {module} inputs")
    return report


def directory_manifest(root):
    entries = {}
    for path in sorted(root.rglob("*")):
        if path.is_symlink():
            raise ValueError("Unexpected link in WorldEdit test inputs")
        if path.is_file():
            entries[path.relative_to(root).as_posix()] = digest(path)
    if not entries:
        raise ValueError(f"No WorldEdit test files under {root}")
    return entries


def inputs(source, folder, module="worldedit-core", artifact=None, *, selected=None):
    """Keep only original test fixtures, Loom's game and external dependencies."""
    build = source / module / "build"
    tests = build / "classes/java/test"
    resources = build / "resources/test"
    # Gradle lists a nonexistent output for modules without test resources.
    absent = module != "worldedit-core" and not resources.exists()
    paths = []
    for entry in (folder / "runtime.txt").read_text().split(os.pathsep):
        path = Path(entry)
        if not path.is_absolute():
            raise ValueError("Expected absolute test classpath entries")
        # Candidate JVMs need only the original tests and their test engines.
        # Do not require the reference implementation dependencies to be installed.
        if (
            selected is not None
            and path not in (tests, resources)
            and path.name not in selected
        ):
            continue
        paths.append(path.resolve(strict=not (absent and path == resources)))
    if tests not in paths or resources not in paths:
        raise ValueError("Test runtime points to a different WorldEdit checkout")
    if artifact is not None:
        if paths[:3] != [tests, resources, artifact.resolve(strict=True)]:
            raise ValueError("Expected original test output before the replay JAR")
        paths = paths[3:]
    minecraft = source / ".gradle/loom-cache/minecraftMaven/net/minecraft"
    dependencies = [
        path
        for path in paths
        if not path.is_relative_to(source)
        or (module == "worldedit-fabric" and path.is_relative_to(minecraft))
    ]
    if artifact is not None and (dependencies != paths or artifact.resolve() in paths):
        raise ValueError("Unexpected project output or duplicate replay JAR")
    if not dependencies or any(
        p.suffix != ".jar" or not p.is_file() for p in dependencies
    ):
        raise ValueError("Expected external JAR dependencies on the test classpath")
    return tests, None if absent else resources, dependencies


def fingerprint(tests, resources, dependencies):
    # Classpath order is meaningful, even when the JARs themselves are unchanged.
    return {
        "testBytecode": directory_manifest(tests),
        "testResources": directory_manifest(resources) if resources else {},
        "dependencies": [[p.name, digest(p)] for p in dependencies],
    }


def verify(paths, pristine):
    if fingerprint(*paths) != pristine:
        raise ValueError(
            "WorldEdit test bytecode, resources or runtime dependencies changed"
        )
