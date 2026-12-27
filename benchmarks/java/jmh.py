#!/usr/bin/env python3
"""Compile isolated JMH benchmarks with a managed annotation processor and JDK."""
import argparse
import json
import math
import os
from pathlib import Path
import platform
import re
from statistics import median
import sys
import zipfile

from report import display, estimate
from run import HERE, LOCK, cpu_name, input_digest, locked_paths, managed_bin, output, timed

REGISTRY = "rustfabric.bench.RegistryBench"
SIZES = ("2048", "32768")
ACCESS = ("linear", "uniform", "hot", "missing", "mixed")
METHODS = ("identity", "hash", "referenceInt", "referenceLong", "objectInt", "eclipse", "registry")


def parse():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--offline", action="store_true")
    parser.add_argument("--profile", choices=["timing", "gc", "footprint"], default="timing")
    parser.add_argument("--forks", type=int, default=5)
    parser.add_argument("--iterations", type=int, default=5)
    parser.add_argument("--warmups", type=int, default=4)
    parser.add_argument("--ms", type=int, default=300)
    parser.add_argument("--size", choices=SIZES)
    parser.add_argument("--access", choices=ACCESS)
    parser.add_argument("--methods", default=".*", help="JMH method-name regular expression")
    args = parser.parse_args()
    if any(n < 1 for n in (args.iterations, args.forks, args.ms, args.warmups)):
        parser.error("Positive durations, iterations, warmups and independent forks required")
    try:
        pattern = re.compile(args.methods)
    except re.error as error:
        parser.error(f"Invalid method pattern: {error}")
    args.methods = [method for method in METHODS if pattern.fullmatch(method)]
    if not args.methods:
        parser.error("Method pattern selected no benchmarks")
    return args


def trial(metric, count, iterations):
    rows = metric["rawData"]
    if len(rows) != count or any(len(row) != iterations for row in rows):
        raise ValueError("JMH returned incomplete forks")
    if any(type(value) not in (float, int) or not math.isfinite(value) or value < 0
           for row in rows for value in row):
        raise ValueError("Invalid JMH measurement")
    return estimate([median(row) for row in rows])


def report(results, out, args):
    rows = []
    expected = {(f"{REGISTRY}.{method}", size, access)
                for method in args.methods
                for size in ([args.size] if args.size else SIZES)
                for access in ([args.access] if args.access else ACCESS)}
    seen = set()
    for result in results:
        params = result["params"]
        key = (result["benchmark"], params["size"], params["access"])
        if (key in seen or key not in expected
                or result["forks"] != args.forks or result["measurementIterations"] != args.iterations
                or result["mode"] != "avgt" or result["threads"] != 1
                or result["warmupIterations"] != args.warmups):
            raise ValueError("Duplicate or unexpected JMH configuration")
        seen.add(key)
        metric = result["primaryMetric"]
        if metric["scoreUnit"] != "ns/op":
            raise ValueError("Expected average time per lookup")
        alloc = result["secondaryMetrics"].get("gc.alloc.rate.norm")
        if args.profile == "gc" and (not alloc or alloc["scoreUnit"] != "B/op"):
            raise ValueError("Missing normalized allocation data")
        rows.append({
            "method": result["benchmark"].rsplit(".", 1)[-1],
            "params": result["params"],
            "latency": trial(metric, args.forks, args.iterations),
            "allocation": trial(alloc, args.forks, args.iterations) if alloc else None,
        })
    if seen != expected:
        raise ValueError(f"Incomplete JMH parameter grid: missing {sorted(expected - seen)}")
    (out / "summary.json").write_text(json.dumps(rows, indent=2) + "\n")
    with (out / "summary.md").open("w") as md:
        print(f"# Registry lookups\n\nIndependent JVM forks per method in {args.profile} mode — {args.forks}.", file=md)
        print("\nEach fork contributes one median. Intervals use independent forks only. "
              "Measure collections separately from mod startup and game-thread work.\n", file=md)
        print("| Size | Access | Method | ns/lookup | B/lookup |", file=md)
        print("| ---: | --- | --- | ---: | ---: |", file=md)
        for row in rows:
            params = row["params"]
            print("|", params["size"], "|", params["access"], "|", row["method"], "|",
                  display(row["latency"], True), "|", display(row["allocation"], True), "|", file=md)


def instrumentation(out):
    # A manifest-only agent invokes the pinned JOL premain on this JVM's
    # classpath. No dynamic attach, downloaded agent or privileged API.
    path = out / "jol-premain.jar"
    entry = zipfile.ZipInfo("META-INF/MANIFEST.MF")
    with zipfile.ZipFile(path, "w") as z:
        z.writestr(entry, b"Manifest-Version: 1.0\r\n"
                           b"Premain-Class: org.openjdk.jol.vm.InstrumentationSupport\r\n\r\n")
    return [f"-javaagent:{path}", "-Djol.skipDynamicAttach=true", "-Djol.skipHotspotSAAttach=true"]


def memory_report(out):
    rows = []
    log = (out / "run.log").read_text()
    if "Unable to get Instrumentation" in log:
        raise ValueError("JOL agent unavailable")
    for line in log.splitlines():
        if line.startswith("FOOTPRINT "):
            _, size, name, objects, total = line.split()
            rows.append({"entries": int(size), "name": name, "objects": int(objects), "bytes": int(total)})
    keys = {row["entries"]: row["bytes"] for row in rows if row["name"] == "keys"}
    names = {"keys", "identity", "hash", "referenceInt", "referenceLong", "objectInt",
             "eclipse", "remap", "registry"}
    expected = {(size, name) for size in (2048, 32768) for name in names}
    if len(rows) != len(expected) or {(r["entries"], r["name"]) for r in rows} != expected:
        raise ValueError("Missing JOL results")
    for row in rows:
        row["bytes_excluding_keys"] = row["bytes"] - keys[row["entries"]]
    (out / "footprint.json").write_text(json.dumps(rows, indent=2) + "\n")


def main():
    args = parse()
    out = args.out.resolve()
    out.mkdir(parents=True)
    classes = out / "classes"
    classes.mkdir()
    java_home = managed_bin(args.offline)
    java = str(java_home / "java")
    pinned = locked_paths("jmh-registry", args.offline)
    deps = os.pathsep.join(map(str, pinned))
    src = HERE / "jmh" / "RegistryBench.java"
    build = [str(java_home / "javac"), "-Xlint:all", "-Werror", "-proc:full",
             "-cp", deps, "-processorpath", deps, "-d", str(classes), str(src)]
    meta = {
        "schema": 1, "args": sys.argv[1:], "mode": args.profile,
        "commit": output(["git", "rev-parse", "HEAD"]),
        "dirty": bool(output(["git", "status", "--porcelain"])),
        "cpu": cpu_name(), "arch": platform.machine(), "os": platform.platform(),
        "java": output([java, "--version"]), "python": platform.python_version(),
        "inputs": {str(p): input_digest(p) for p in [src, LOCK, *pinned]},
        "compile": build,
    }
    meta["compile_s"] = timed(build, out / "build.log")
    meta["classes_sha256"] = input_digest(classes)
    cmd = [java, "-cp", str(classes) + os.pathsep + deps]
    if args.profile == "footprint":
        cmd.extend([*instrumentation(out), REGISTRY])
    else:
        cmd.extend(["org.openjdk.jmh.Main", "-jvm", java, "-f", str(args.forks),
                    "-wi", str(args.warmups), "-i", str(args.iterations), "-t", "1",
                    "-w", f"{args.ms}ms", "-r", f"{args.ms}ms", "-foe", "true",
                    "-rf", "json", "-rff", str(out / "jmh.json")])
        if args.profile == "gc":
            cmd.extend(["-prof", "gc"])
        if args.size:
            cmd.extend(["-p", f"size={args.size}"])
        if args.access:
            cmd.extend(["-p", f"access={args.access}"])
        cmd.append(REGISTRY.replace(".", r"\.") + r"\.(" + "|".join(args.methods) + ")$")
    meta["command"] = cmd
    meta["elapsed_s"] = timed(cmd, out / "run.log")
    (out / "run.json").write_text(json.dumps(meta, indent=2) + "\n")
    if args.profile == "footprint":
        memory_report(out)
    else:
        report(json.loads((out / "jmh.json").read_text()), out, args)
    print(out)


if __name__ == "__main__":
    main()
