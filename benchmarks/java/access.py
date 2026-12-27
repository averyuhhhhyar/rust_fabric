#!/usr/bin/env python3
"""Resolve the generated hooks-fixture JVM methods and measure Java access strategies."""
import argparse
import json
from pathlib import Path
import subprocess
import sys

import release
import run

TARGETS = {
    "get_x": ("get", "(Ljava/lang/Object;)I"),
    "set_x": ("set", "(Ljava/lang/Object;I)V"),
    "get_x_double": ("call", "(Ljava/lang/Object;)D"),
}


def handles(receipt):
    selected = {}
    for hook in receipt["hooks"]:
        name = hook["function"]
        if name not in TARGETS or hook["action"] != "reflect":
            continue
        key, descriptor = TARGETS[name]
        method = hook["jvm"]
        if descriptor != method["descriptor"] or key in selected:
            raise ValueError(f"Unexpected JVM signature for {name}")
        if selected.setdefault("owner", method["owner"]) != method["owner"]:
            raise ValueError("Mismatched generated bridge classes")
        selected[key] = method["method"]
    if selected.keys() != {"owner", "get", "set", "call"}:
        raise ValueError("Build the hooks-fixture release JAR with getter, setter and virtual method")
    return selected


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--jar", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--library", type=Path, help="Include the interop-fixture JNI controls")
    parser.add_argument("--offline", action="store_true")
    parser.add_argument("--forks", type=int, default=6)
    parser.add_argument("--warmup", type=float, default=.5)
    parser.add_argument("--seconds", type=float, default=.75)
    parser.add_argument("--profile", default="timing")
    args = parser.parse_args()
    if args.profile == "timing" and args.forks % 6:
        parser.error("Use a multiple of six JVM forks to balance every variant")
    jar = args.jar.resolve(strict=True)
    package = release.check(jar)
    methods = handles(json.loads(jar.with_suffix(".bindings.json").read_text()))
    command = [
        sys.executable, str(run.HERE / "run.py"), "--source", str(run.SOURCE / "Access.java"),
        "--main", "rustfabric.bench.Access", "--classpath", str(jar),
        "--out", str(args.out), "--forks", str(args.forks), "--profile", args.profile,
        "--warmup", str(args.warmup), "--seconds", str(args.seconds),
        *[f"--jvm-arg=-Dbench.{name}={key}" for name, key in methods.items()],
    ]
    if args.library:
        command.extend(["--library", str(args.library)])
    if args.offline:
        command.append("--offline")
    if args.profile == "timing":
        command.append("--balanced")
    elif args.profile == "gc":
        command.append("--jvm-arg=-Xcheck:jni")
    subprocess.run(command, check=True)
    if release.check(jar) != package:
        raise ValueError(f"{jar} changed during this run")
    (args.out / "release.json").write_text(json.dumps(package | {"methods": methods}, indent=2) + "\n")


if __name__ == "__main__":
    main()
