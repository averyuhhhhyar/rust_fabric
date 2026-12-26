#!/usr/bin/env python3
"""Build an isolated Java benchmark and run independent, reproducible forks."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
import time

import report

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
SOURCE = HERE / "src" / "rustfabric" / "bench"


def parse():
    options = argparse.ArgumentParser(description=__doc__)
    options.add_argument("--out", type=Path, required=True, help="A fresh results directory")
    options.add_argument("--main", default="rustfabric.bench.Control")
    options.add_argument("--classpath", action="append", default=[], type=Path,
                         help="Add one directory or JAR, may be repeated")
    options.add_argument("--source", action="append", default=[], type=Path,
                         help="Compile an additional Java source file, may be repeated")
    options.add_argument("--forks", type=int, default=5)
    options.add_argument("--warmup", type=float, default=2.0, help="Seconds per variant")
    options.add_argument("--seconds", type=float, default=2.0, help="Seconds per variant")
    options.add_argument("--capacity", type=int, default=65536, help="Reservoir size per variant")
    options.add_argument("--offline", action="store_true", help="Require cached tools")
    options.add_argument("--profile", choices=["timing", "jit", "gc", "jfr", "nmt"],
                         default="timing")
    options.add_argument("--jvm-arg", action="append", default=[],
                         help="Extra VM option such as --jvm-arg=-Dname=value")
    options.add_argument("args", nargs=argparse.REMAINDER, help="Arguments after -- for the Java main")
    args = options.parse_args()
    if not 1 <= args.forks <= 1000 or not 0 < args.warmup <= 3600 or not 0 < args.seconds <= 3600:
        options.error("Supply 1 to 1000 forks and positive durations of at most an hour")
    if not 1 <= args.capacity <= 1_000_000:
        options.error("Sample reservoir must contain 1 to 1000000 entries")
    if args.args[:1] == ["--"]:
        args.args.pop(0)
    return args


def output(command):
    return subprocess.check_output(command, cwd=ROOT, text=True).strip()


def managed_bin(offline):
    cmd = ["cargo", "fabric", "doctor", "--print", "java-home"]
    if offline:
        cmd.append("--offline")
    return Path(output(cmd)) / "bin"


def profile(mode, out, index):
    prefix = out / f"fork-{index}"
    return {
        "timing": [],
        "jit": ["-XX:+UnlockDiagnosticVMOptions", "-XX:+LogCompilation",
                f"-XX:LogFile={prefix}.xml", "-XX:+PrintInlining"],
        "gc": [f"-Xlog:gc*,safepoint:file={prefix}.gc.log:uptimemillis,level,tags"],
        "jfr": [f"-XX:StartFlightRecording=filename={prefix}.jfr,settings=profile,dumponexit=true"],
        "nmt": ["-XX:NativeMemoryTracking=summary", "-XX:+UnlockDiagnosticVMOptions",
                "-XX:+PrintNMTStatistics"],
    }[mode]


def timed(command, log):
    start = time.monotonic_ns()
    with log.open("w") as stream:
        result = subprocess.run(command, stdout=stream, stderr=subprocess.STDOUT, check=False)
    if result.returncode:
        raise SystemExit(f"Process failed ({result.returncode}), see {log}")
    return (time.monotonic_ns() - start) / 1e9


def sha256(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def cpu_name():
    path = Path("/proc/cpuinfo")
    if path.is_file():
        for line in path.read_text().splitlines():
            if line.startswith("model name"):
                return line.partition(":")[2].strip()
    return platform.processor()


def main():
    args = parse()
    bin_dir = managed_bin(args.offline)
    java = str(bin_dir / "java")
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    classes = out / "classes"
    classes.mkdir()
    sources = [SOURCE / "Meter.java", SOURCE / "Control.java", *args.source]
    cp = os.pathsep.join(str(p.resolve(strict=True)) for p in [classes, *args.classpath])
    compile_cmd = [str(bin_dir / "javac"), "-Xlint:all", "-Werror", "-proc:none",
                   "-d", str(classes), "-cp", cp, *(str(s) for s in sources)]
    meta = {
        "schema": 1, "mode": args.profile, "args": sys.argv[1:],
        "commit": output(["git", "rev-parse", "HEAD"]),
        "dirty": bool(output(["git", "status", "--porcelain"])),
        "cpu": cpu_name(), "arch": platform.machine(), "os": platform.platform(),
        "java": output([java, "--version"]), "python": platform.python_version(),
        "sources_and_jars": {str(p): sha256(p) for p in [*sources, *args.classpath] if p.is_file()},
        "compile": compile_cmd, "forks": [],
    }
    meta["compile_s"] = timed(compile_cmd, out / "compile.log")
    meta["class_bytes"] = sum(p.stat().st_size for p in classes.rglob("*.class"))
    for index in range(args.forks):
        cmd = [java, "--enable-native-access=ALL-UNNAMED", *args.jvm_arg,
               *profile(args.profile, out, index), f"-Dbench.fork={index}",
               f"-Dbench.warmup={args.warmup}", f"-Dbench.seconds={args.seconds}",
               f"-Dbench.capacity={args.capacity}", f"-Dbench.results={out}/fork-{index}.jsonl",
               "-cp", cp, args.main, *args.args]
        print(f"Running {args.main} {args.profile} fork {index + 1}/{args.forks}", flush=True)
        elapsed = timed(cmd, out / f"fork-{index}.log")
        meta["forks"].append({"command": cmd, "elapsed_s": elapsed})
        (out / "run.json").write_text(json.dumps(meta, indent=2) + "\n")
    report.write(out, args.forks, args.profile)
    print(out / "summary.md")


if __name__ == "__main__":
    main()
