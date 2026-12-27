#!/usr/bin/env python3
"""Compile isolated JMH benchmarks with a managed annotation processor and JDK."""
import argparse
import json
import math
import os
import platform
import re
import sys
import zipfile
from pathlib import Path
from statistics import median

from report import display, estimate
from run import (
    HERE,
    LOCK,
    ROOT,
    cpu_name,
    input_digest,
    locked_paths,
    managed_bin,
    output,
    timed,
)

REGISTRY = "rustfabric.bench.RegistryBench"
SIZES = ("2048", "32768")
ACCESS = ("linear", "uniform", "hot", "missing", "mixed")
METHODS = ("identity", "hash", "referenceInt", "referenceLong", "objectInt", "eclipse", "registry")


SCOPES = "rustfabric.bench.ScopeBench"
SCOPE_SIZES = ("1", "17", "4096", "65536")
SHAPES = ("volume", "points", "edits")


def scope_source(template, server):
    # Keep the complete production class. Internal selection directives
    # remain ordinary Java comments, so all view methods are compiled.
    start = "    private static final class TransferScope implements AutoCloseable {"
    end = "\n    }\n    // @end"
    if server.count(start) != 1 or template.count("@TRANSFER_SCOPE@") != 1:
        raise ValueError("Missing or ambiguous TransferScope")
    begin = server.index(start)
    stop = server.index(end, begin) + len("\n    }")
    return template.replace("@TRANSFER_SCOPE@", server[begin:stop])


def parse():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--offline", action="store_true")
    parser.add_argument("--scopes", action="store_true", help="Offline server FFM view binding")
    parser.add_argument("--profile", choices=["timing", "gc", "footprint", "verify", "jit"], default="timing")
    parser.add_argument("--forks", type=int, default=5)
    parser.add_argument("--iterations", type=int, default=5)
    parser.add_argument("--warmups", type=int, default=4)
    parser.add_argument("--ms", type=int, default=300)
    parser.add_argument("--size")
    parser.add_argument("--access")
    parser.add_argument("--methods", default=".*", help="JMH method-name regular expression")
    args = parser.parse_args()
    if any(n < 1 for n in (args.iterations, args.forks, args.ms, args.warmups)):
        parser.error("Positive durations, iterations, warmups and independent forks required")
    try:
        pattern = re.compile(args.methods)
    except re.error as error:
        parser.error(f"Invalid method pattern: {error}")
    if args.scopes:
        args.offline = True
        if args.profile == "footprint":
            parser.error("Footprint applies to registry only")
        if args.profile == "verify" and (args.access or args.size or args.methods != ".*"):
            parser.error("Verification always covers all scope cases")
    elif args.profile in ("verify", "jit"):
        parser.error("Use --scopes with this profile")
    if args.size is not None and args.size not in (SCOPE_SIZES if args.scopes else SIZES):
        parser.error("Invalid size for selected suite")
    if args.access is not None and args.access not in (SHAPES if args.scopes else ACCESS):
        parser.error("Invalid access pattern for selected suite")
    methods = ("prebound", "scoped") if args.scopes else METHODS
    args.methods = [method for method in methods if pattern.fullmatch(method)]
    if args.profile == "jit" and (args.forks != 1 or not args.size or not args.access or len(args.methods) != 1):
        parser.error("JIT log requires one fork, size, access pattern and method")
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
    suite, sizes, access_modes = (SCOPES, SCOPE_SIZES, SHAPES) if args.scopes else (REGISTRY, SIZES, ACCESS)
    expected = {(f"{suite}.{method}", size, access)
                for method in args.methods
                for size in ([args.size] if args.size else sizes)
                for access in ([args.access] if args.access else access_modes)}
    seen = set()
    for result in results:
        params = result["params"]
        key = (result["benchmark"], params["size"], params["access"])
        if (key in seen or key not in expected or set(params) != {"size", "access"}
                or result["forks"] != args.forks or result["measurementIterations"] != args.iterations
                or result["mode"] != "avgt" or result["threads"] != 1
                or result["warmupIterations"] != args.warmups):
            raise ValueError("Duplicate or unexpected JMH configuration")
        if args.scopes:
            flags = result.get("jvmArgs", [])
            if ("--enable-native-access=ALL-UNNAMED" not in flags
                    or ("-XX:+PrintCompilation" in flags) != (args.profile == "jit")):
                raise ValueError("Unexpected scope fork flags")
        seen.add(key)
        metric = result["primaryMetric"]
        if metric["scoreUnit"] != "ns/op":
            raise ValueError("Expected average time per operation")
        alloc = result["secondaryMetrics"].get("gc.alloc.rate.norm")
        if args.profile != "gc" and alloc is not None:
            raise ValueError("Unexpected allocation profiler")
        if args.profile == "gc" and (not alloc or alloc["scoreUnit"] != "B/op"):
            raise ValueError("Missing normalized allocation data")
        rows.append({
            "method": result["benchmark"].rsplit(".", 1)[-1],
            "params": result["params"],
            "latency": trial(metric, args.forks, args.iterations),
            "allocation": trial(alloc, args.forks, args.iterations) if alloc else None,
        })
    if args.profile == "jit":
        log = (out / "run.log").read_text()
        if f"ScopeBench::{args.methods[0]}" not in log:
            raise ValueError("Missing requested scope compilation")
    if seen != expected:
        raise ValueError(f"Incomplete JMH parameter grid: missing {sorted(expected - seen)}")
    (out / "summary.json").write_text(json.dumps(rows, indent=2) + "\n")
    with (out / "summary.md").open("w") as md:
        title, unit = ("Server FFM views", "window") if args.scopes else ("Registry lookups", "lookup")
        print(f"# {title}\n\nIndependent JVM forks per method in {args.profile} mode — {args.forks}.", file=md)
        print("\nEach fork contributes one median. Intervals use independent forks only. "
              "Diagnostic profiles are ineligible for clean timings.\n", file=md)
        print(f"| Size | Access | Method | ns/{unit} | B/{unit} |", file=md)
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
    pinned = locked_paths("jmh" if args.scopes else "jmh-registry", args.offline)
    deps = os.pathsep.join(map(str, pinned))
    src = HERE / "jmh" / "RegistryBench.java"
    inputs = [Path(__file__).resolve(), HERE / "run.py", HERE / "report.py", LOCK, *pinned]
    if args.scopes:
        template = HERE / "jmh" / "ScopeBench.java.in"
        server = ROOT / "java/bridge/ServerBlocks.java.in"
        src = out / "ScopeBench.java"
        src.write_text(scope_source(template.read_text(), server.read_text()))
        inputs.extend([template, server])
    build = [str(java_home / "javac"), "-Xlint:all", "-Werror", "-proc:full",
             "-cp", deps, "-processorpath", deps, "-d", str(classes), str(src)]
    meta = {
        "schema": 1, "args": sys.argv[1:], "mode": args.profile,
        "commit": output(["git", "rev-parse", "HEAD"]),
        "dirty": bool(output(["git", "status", "--porcelain"])),
        "cpu": cpu_name(), "arch": platform.machine(), "os": platform.platform(),
        "java": output([java, "--version"]), "python": platform.python_version(),
        "inputs": {str(p): input_digest(p) for p in [src, *inputs]},
        "compile": build,
    }
    meta["compile_s"] = timed(build, out / "build.log")
    meta["classes_sha256"] = input_digest(classes)
    cmd = [java, "-cp", str(classes) + os.pathsep + deps]
    if args.profile == "verify":
        cmd.extend(["--enable-native-access=ALL-UNNAMED", SCOPES])
    elif args.profile == "footprint":
        cmd.extend([*instrumentation(out), REGISTRY])
    else:
        cmd.extend(["org.openjdk.jmh.Main", "-jvm", java, "-f", str(args.forks),
                    "-wi", str(args.warmups), "-i", str(args.iterations), "-t", "1",
                    "-w", f"{args.ms}ms", "-r", f"{args.ms}ms", "-foe", "true",
                    "-rf", "json", "-rff", str(out / "jmh.json")])
        if args.scopes:
            flags = "--enable-native-access=ALL-UNNAMED"
            if args.profile == "jit":
                flags += " -XX:+PrintCompilation"
            cmd.extend(["-jvmArgsAppend", flags])
        if args.profile == "gc":
            cmd.extend(["-prof", "gc"])
        if args.size:
            cmd.extend(["-p", f"size={args.size}"])
        if args.access:
            cmd.extend(["-p", f"access={args.access}"])
        suite = SCOPES if args.scopes else REGISTRY
        cmd.append(suite.replace(".", r"\.") + r"\.(" + "|".join(args.methods) + ")$")
    meta["command"] = cmd
    meta["elapsed_s"] = timed(cmd, out / "run.log")
    (out / "run.json").write_text(json.dumps(meta, indent=2) + "\n")
    if args.profile == "verify":
        seen = (out / "run.log").read_text().splitlines()
        if seen != [f"Verified {shape} {size}" for size in SCOPE_SIZES for shape in SHAPES]:
            raise ValueError("Unexpected scope verification grid")
    elif args.profile == "footprint":
        memory_report(out)
    else:
        report(json.loads((out / "jmh.json").read_text()), out, args)
    print(out)


if __name__ == "__main__":
    main()
