#!/usr/bin/env python3
"""Compare complete identity-only inventory snapshots from matched mod releases."""
import argparse
import json
from pathlib import Path
import subprocess
import sys
import zipfile

import release
import run


def require_identity(package):
    calls = package["selection"]["calls"]
    filters = [entry for group in package["filters"].values() for entry in group]
    if len(filters) != 1:
        raise ValueError("Expected a single inventory filter")
    entry = filters[0]
    snapshot = entry.get("snapshot") or {}
    selected = {name for name, enabled in snapshot.items() if enabled}
    if (selected != {"inventory"} or snapshot["inventory"] is not True
            or set(calls) != {"field.item", entry["key"]}):
        raise ValueError("Select only field.item on a samples-fixture inventory")


def packages(jars):
    current = [release.check(jar) for jar in jars]
    release.require_same_native(*current)
    require_identity(current[0])
    tables = []
    for jar in jars:
        with zipfile.ZipFile(jar) as z:
            name = "dev/rustfabric/samples/NativeBridge$ItemTable.class"
            tables.append(z.read(name))
    if tables[0] == tables[1]:
        raise ValueError("The two generated lookup implementations are identical")
    return current


def sources():
    mocks = run.ROOT / "tests" / "fixtures" / "usage" / "java" / "net" / "minecraft"
    return [
        run.SOURCE / "ItemSnapshots.java",
        mocks / "core" / "DefaultedRegistry.java",
        mocks / "resources" / "Identifier.java",
        mocks / "world" / "entity" / "player" / "Inventory.java",
        *sorted((run.HERE / "identity").rglob("*.java")),
    ]


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--before", type=Path, required=True)
    p.add_argument("--after", type=Path, required=True)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--items", type=int, default=1686)
    p.add_argument("--offline", action="store_true")
    p.add_argument("--forks", type=int, default=6)
    p.add_argument("--warmup", type=float, default=.4)
    p.add_argument("--seconds", type=float, default=.6)
    p.add_argument("--profile", default="timing")
    args = p.parse_args()
    if args.profile == "timing" and args.forks % 2:
        p.error("Use an even JVM fork count to counterbalance two variants")
    if not 32 <= args.items <= 1_048_576:
        p.error("Use a registry size between 32 and 1,048,576 entries")
    jars = [path.resolve(strict=True) for path in (args.before, args.after)]
    expected = packages(jars)
    cmd = [
        sys.executable, str(run.HERE / "run.py"), "--group", "registry",
        "--main", "rustfabric.bench.ItemSnapshots", "--jvm-arg=-Xmx512m",
        f"--jvm-arg=-Dbench.items={args.items}", "--out", str(args.out),
        "--forks", str(args.forks), "--profile", args.profile,
        "--warmup", str(args.warmup), "--seconds", str(args.seconds),
    ]
    for source in sources():
        cmd.extend(["--source", str(source)])
    if args.offline:
        cmd.append("--offline")
    if args.profile == "timing":
        cmd.append("--balanced")
    subprocess.run([*cmd, "--", *map(str, jars)], check=True)
    if packages(jars) != expected:
        raise ValueError("A measured package changed while running")
    (args.out / "releases.json").write_text(json.dumps(expected, indent=2) + "\n")


if __name__ == "__main__":
    main()
