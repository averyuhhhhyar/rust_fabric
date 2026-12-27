#!/usr/bin/env python3
"""Build and run isolated Java memory-model probes with the managed JDK."""
import argparse
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
import time

from run import HERE, LOCK, clean_env, cpu_name, input_digest, locked_paths, managed_bin, output, timed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument("--mode", choices=["sanity", "quick", "default"], default="quick")
    parser.add_argument("--offline", action="store_true")
    args = parser.parse_args()
    folder = args.out.resolve()
    folder.mkdir(parents=True)
    classes = folder / "classes"
    classes.mkdir()
    sources = sorted((HERE / "stress").glob("*.java"))
    java_home = managed_bin(args.offline)
    jars = locked_paths("jcstress", args.offline)
    cp = os.pathsep.join(map(str, jars))
    build = [str(java_home / "javac"), "-proc:full", "-Xlint:all", "-Werror",
             "-cp", cp, "-processorpath", cp, "-d", str(classes), *map(str, sources)]
    java = str(java_home / "java")
    command = [java, "--enable-native-access=ALL-UNNAMED", "-cp", str(classes) + os.pathsep + cp,
               "org.openjdk.jcstress.Main", "-m", args.mode,
               "-af", "NONE", "-c", "2", "-r", "report", "-t", r"rustfabric\.stress\..*", "-v"]
    if args.mode == "sanity":
        # Exercise the annotation processor and all actors in a single VM configuration.
        command += ["-sc", "false", "-f", "1", "-iters", "1", "-time", "100",
                    "-jvmArgs", "--enable-native-access=ALL-UNNAMED"]
    meta = {
        "schema": 1, "args": sys.argv[1:], "mode": args.mode, "commit": output(["git", "rev-parse", "HEAD"]),
        "dirty": bool(output(["git", "status", "--porcelain"])),
        "cpu": cpu_name(), "arch": platform.machine(), "os": platform.platform(),
        "java": output([java, "--version"]), "python": platform.python_version(),
        "inputs": {str(p): input_digest(p) for p in [LOCK, *sources, *jars]},
        "compile": build, "command": command,
    }
    meta["compile_s"] = timed(build, folder / "build.log")
    generated = (classes / "META-INF" / "TestList").read_text()
    if not sources or any("rustfabric.stress." + path.stem not in generated for path in sources):
        raise SystemExit("Missing a generated jcstress test")
    log = folder / "run.log"
    start = time.monotonic()
    with log.open("w") as stream:
        result = subprocess.run(command, env=clean_env(), cwd=folder,
                                stdout=stream, stderr=subprocess.STDOUT, check=False)
    meta["exit_code"] = result.returncode
    meta["elapsed_s"] = time.monotonic() - start
    (folder / "run.json").write_text(json.dumps(meta, indent=2) + "\n")
    report = folder / "report"
    if result.returncode or any(not (report / f"rustfabric.stress.{src.stem}.html").is_file()
                                for src in sources):
        raise SystemExit(f"Incomplete or failed stress run, inspect {log}")
    print(report / "index.html")


if __name__ == "__main__":
    main()
