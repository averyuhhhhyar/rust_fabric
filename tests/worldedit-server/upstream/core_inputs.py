"""Fingerprint the actual pinned test classes, resources and runtime dependencies."""

import os
from pathlib import Path

from run import digest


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


def inputs(source, folder):
    """Drop the original main classes but retain test output and external dependencies."""
    paths = [
        Path(entry).resolve(strict=True)
        for entry in (folder / "runtime.txt").read_text().split(os.pathsep)
    ]
    tests = source / "worldedit-core/build/classes/java/test"
    resources = source / "worldedit-core/build/resources/test"
    if tests not in paths or resources not in paths:
        raise ValueError("Test runtime points to a different WorldEdit checkout")
    dependencies = [path for path in paths if not path.is_relative_to(source)]
    if not dependencies or any(
        p.suffix != ".jar" or not p.is_file() for p in dependencies
    ):
        raise ValueError("Expected external JAR dependencies on the test classpath")
    return tests, resources, dependencies


def fingerprint(tests, resources, dependencies):
    # Classpath order is meaningful, even when the JARs themselves are unchanged.
    return {
        "testBytecode": directory_manifest(tests),
        "testResources": directory_manifest(resources),
        "dependencies": [[p.name, digest(p)] for p in dependencies],
    }


def verify(paths, pristine):
    if fingerprint(*paths) != pristine:
        raise ValueError(
            "WorldEdit test bytecode, resources or runtime dependencies changed"
        )
