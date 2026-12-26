#!/usr/bin/env python3
"""Run the generated display snapshot helper in short-lived class loaders."""
import argparse
import json
from pathlib import Path

import release
import run

COLUMNS = ["cycle", "uncleared", "loaded", "unloaded", "heap", "nonheap", "direct",
           "collections", "collection_ms", "output_bytes", "rss_bytes", "peak_rss_bytes"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--offline", action="store_true")
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--jar", type=Path, required=True)
    parser.add_argument("--cycles", type=int, default=8)
    parser.add_argument("--width", type=int, default=8)
    args = parser.parse_args()
    if not 1 <= args.width <= 256 or not 1 <= args.cycles <= 256:
        parser.error("Use 1 to 256 loaders per cycle and 1 to 256 cycles")
    package = release.check(args.jar)
    calls = package["selection"]["calls"]
    fields = set(key for key in calls if key.startswith("field."))
    if fields != {"field.name", "field.count"} or "snapshot.Inventory" not in calls:
        raise ValueError("Build the selected display-only usage fixture")
    out = args.out.resolve()
    out.mkdir(parents=True)
    classes = out / "classes"
    classes.mkdir()
    jdk = run.managed_bin(args.offline)
    java = str(jdk / "java")
    source = run.SOURCE / "Lifetime.java"
    mocks = run.ROOT / "tests" / "fixtures" / "usage" / "java"
    compile_cmd = [str(jdk / "javac"), "-Xlint:all", "-Werror", "-proc:none", "-cp", str(classes),
                   "-d", str(classes), str(source), str(mocks / "dev/rustfabric/usage/InventoryChecks.java"),
                   *map(str, sorted((mocks / "net/minecraft").rglob("*.java")))]
    meta = {
        "command": compile_cmd, "java": run.output([java, "--version"]),
        "source": run.sha256(source), "mocks": run.input_digest(mocks), "package": package,
    }
    meta["compile_s"] = run.timed(compile_cmd, out / "compile.log")
    meta["classes"] = run.input_digest(classes)
    command = [java, "-Xmx96m", *run.profile("gc", out, 0), *run.profile("nmt", out, 0),
               "-cp", str(classes), "rustfabric.bench.Lifetime",
               str(args.jar.resolve()), str(args.cycles), str(args.width)]
    meta["launch"] = command
    log = out / "lifetime.log"
    meta["elapsed_s"] = run.timed(command, log)
    rows = []
    for line in log.read_text().splitlines():
        if line.startswith("RETAIN "):
            rows.append(dict(zip(COLUMNS, map(int, line.split()[1:]), strict=True)))
    if [row["cycle"] for row in rows] != list(range(args.cycles)) or any(row["uncleared"] for row in rows):
        raise ValueError("Lifetime run incomplete or references remain")
    if release.check(args.jar) != package:
        raise ValueError("Input artifact changed during the run")
    (out / "run.json").write_text(json.dumps(meta | {"samples": rows}, indent=2) + "\n")


if __name__ == "__main__":
    main()
