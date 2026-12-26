#!/usr/bin/env python3
"""Check and time section-state transforms on managed Java and Rust."""
import argparse
import json
from pathlib import Path
import subprocess
import sys

import release
import run

SIZES = [16, 17, 32, 48, 64]
RATES = [0, 1, 50, 100]
CASES = [f"{size}/{rate}" for size in SIZES for rate in RATES]
VECTOR_MODULE = "--add-modules=jdk.incubator.vector"


def native(library):
    meta = library.with_suffix(".txt")
    parts = meta.read_text().split()
    if (len(parts) != 8 or parts[0] != "rf5" or parts[3] != "interop-fixture"
            or parts[5] != release.host() or parts[-1] != run.sha256(library)):
        raise ValueError("Supply the matching host cargo fabric native interop-fixture and .txt receipt")
    return {"library": parts[-1], "receipt": run.sha256(meta)}


def prepare_vector(jdk, out):
    classes = out / "vector"
    classes.mkdir()
    source = run.SOURCE / "KernelVectors.java"
    log = out / "vector-compile.log"
    compile_args = [str(jdk / "javac"), "-J-Duser.language=en", "-proc:none", "-Xlint:all",
                    VECTOR_MODULE, "-d", str(classes), "-cp", str(classes), str(source)]
    seconds = run.timed(compile_args, log)
    lines = log.read_text().splitlines()
    # javac diagnoses opt-in incubator modules even with no source warnings.
    known = ["warning: [incubating] using incubating module(s): jdk.incubator.vector", "1 warning"]
    if lines and lines != known:
        raise ValueError(f"Unexpected javac diagnostics, see {log}")
    meta = {"command": compile_args, "compile_s": seconds, "source_sha256": run.sha256(source)}
    (out / "vector.json").write_text(json.dumps(meta, indent=2) + "\n")
    return classes


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--library", type=Path, required=True)
    parser.add_argument("--offline", action="store_true")
    parser.add_argument("--vector", action="store_true", help="Diagnostic-only JDK incubator module")
    parser.add_argument("--cases", nargs="+", choices=CASES, default=CASES)
    parser.add_argument("--profile", default="timing")
    parser.add_argument("--forks", type=int, default=12)
    parser.add_argument("--warmup", type=float, default=.5)
    parser.add_argument("--seconds", type=float, default=.75)
    args = parser.parse_args()
    divisor = 12 if args.vector else 6
    if args.profile == "timing" and args.forks % divisor:
        parser.error(f"Use a multiple of {divisor} JVM forks for a balanced cross-platform run")
    before = native(args.library)
    args.out.mkdir(parents=True)
    command = [
        sys.executable, str(run.HERE / "run.py"), "--main", "rustfabric.bench.Kernels",
        "--out", str(args.out / "results"), "--forks", str(args.forks),
        "--profile", args.profile, "--library", str(args.library),
        "--source", str(run.SOURCE / "Kernels.java"),
        "--warmup", str(args.warmup), "--seconds", str(args.seconds),
    ]
    if args.vector:
        classes = prepare_vector(run.managed_bin(args.offline), args.out)
        command.extend(["--classpath", str(classes), "--jvm-arg=" + VECTOR_MODULE,
                        "--jvm-arg=-Dbench.vector=true"])
    if args.offline:
        command.append("--offline")
    if args.profile == "timing":
        command.append("--balanced")
    subprocess.run([*command, "--", *args.cases], check=True)
    if native(args.library) != before:
        raise ValueError("Native fixture changed during measurement")
    (args.out / "native.json").write_text(json.dumps(before, indent=2) + "\n")


if __name__ == "__main__":
    main()
