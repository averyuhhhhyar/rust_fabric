#!/usr/bin/env python3
"""Build an isolated Java benchmark and run independent, reproducible forks."""
import argparse
import hashlib
import json
import os
import platform
import re
import subprocess
import sys
import time
from contextlib import nullcontext
from pathlib import Path

import profiler
import report

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
SOURCE = HERE / "src" / "rustfabric" / "bench"
LOCK = HERE / "dependencies.json"
# The child JVMs must see only explicit options, including for diagnostics.
IMPLICIT_OPTIONS = {"JDK_JAVA_OPTIONS", "JDK_JAVAC_OPTIONS", "JAVA_TOOL_OPTIONS",
                    "_JAVA_OPTIONS", "CLASSPATH"}


def parse():
    options = argparse.ArgumentParser(description=__doc__)
    options.add_argument("--out", type=Path, required=True, help="A fresh results directory")
    options.add_argument("--main", default="rustfabric.bench.Control")
    options.add_argument("--group", help="Provision a group from dependencies.json")
    options.add_argument("--library", type=Path, help="Set bench.library to a prebuilt host library")
    options.add_argument("--balanced", action="store_true",
                         help="Require balanced variant positions across forks")
    options.add_argument("--classpath", action="append", default=[], type=Path,
                         help="Add one directory or JAR, may be repeated")
    options.add_argument("--source", action="append", default=[], type=Path,
                         help="Compile an additional Java source file, may be repeated")
    options.add_argument("--forks", type=int, default=6)
    options.add_argument("--warmup", type=float, default=2.0, help="Seconds per variant")
    options.add_argument("--seconds", type=float, default=2.0, help="Seconds per variant")
    options.add_argument("--capacity", type=int, default=65536, help="Reservoir size per variant")
    options.add_argument("--offline", action="store_true", help="Require cached tools")
    options.add_argument("--profile", choices=profiler.MODES,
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


def clean_env():
    return {k: v for k, v in os.environ.items() if k.upper() not in IMPLICIT_OPTIONS}


def output(command):
    return subprocess.check_output(command, cwd=ROOT, text=True, env=clean_env()).strip()


def managed_bin(offline):
    cmd = ["cargo", "fabric", "doctor", "--print", "java-home"]
    if offline:
        cmd.append("--offline")
    return Path(output(cmd)) / "bin"


def locked_paths(group, offline):
    cmd = ["cargo", "fabric", "doctor", "--classpath", str(LOCK), "--group", group]
    if offline:
        cmd.append("--offline")
    return [Path(p) for p in output(cmd).split(os.pathsep)]


def diagnostics(mode, out, offline, meta):
    if mode in profiler.ASYNC:
        [jar] = locked_paths("async-profiler", offline)
        return profiler.native_agent(out, LOCK, jar, meta)
    return nullcontext()


def profile(mode, out, index, agent=None):
    prefix = out / f"fork-{index}"
    if mode in profiler.ASYNC:
        return [profiler.agent_option(mode, agent, prefix)]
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
        result = subprocess.run(command, stdout=stream, stderr=subprocess.STDOUT, check=False,
                                env=clean_env())
    if result.returncode:
        raise SystemExit(f"Process failed ({result.returncode}), see {log}")
    return (time.monotonic_ns() - start) / 1e9


def sha256(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def input_digest(path):
    """Include paths as well as content so relocating a class changes its identity."""
    if path.is_file():
        return sha256(path)
    if not path.is_dir():
        raise ValueError(f"Missing classpath input {path}")
    digest = hashlib.sha256()
    for item in sorted(path.rglob("*")):
        if item.is_symlink() and item.is_dir():
            raise ValueError(f"Symlinked classpath directory {item}")
        if item.is_dir():
            continue
        if not item.is_file():
            raise ValueError(f"Unsupported classpath input {item}")
        name = item.relative_to(path).as_posix().encode("utf-8")
        digest.update(len(name).to_bytes(8, "big"))
        digest.update(name)
        digest.update(bytes.fromhex(sha256(item)))
    return digest.hexdigest()


def cpu_name():
    path = Path("/proc/cpuinfo")
    if path.is_file():
        for line in path.read_text().splitlines():
            if line.startswith("model name"):
                return line.partition(":")[2].strip()
    return platform.processor()


CHECKS = {
    "commands": ("Commands", "commands", None),
    "buffers": ("Buffers", "memory", 96),
    "queues": ("Queues", "queues", 41),
    "adapters": ("AdapterGeneration", "bytecode", 12),
}


def command_roots(source):
    """Read only literal arrays from the pinned, rustfmt-formatted WorldEdit root table."""
    marker = "pub(super) const COMMANDS: &[Spec] = &["
    _, found, tail = source.partition(marker)
    table, end, _ = tail.partition("\n];")
    if not found or not end or marker in tail:
        raise ValueError("Expected one complete WorldEdit command table")
    roots = []
    # Require one top-level command! or group! for each entry. Child specs
    # occur outside this table. Fail on an unfamiliar form instead of skipping it.
    for entry in re.split(r"(?m)^    (?=\S)", table):
        if not entry.strip() or entry.strip() == "),":
            continue
        match = re.match(r"(?:command|group)!\(\s*(\[[^\]]+\]),", entry)
        if not match or entry.count("!(") != 1:
            raise ValueError("Unexpected WorldEdit command declaration")
        names = json.loads(match[1])
        if not names or not all(isinstance(name, str) and name for name in names):
            raise ValueError("Missing WorldEdit literal")
        roots.extend(names)
    # The framework publishes its BTreeMap in key order.
    return sorted(roots)


def verify():
    """Run one fixed correctness suite without instrumentation or measurement."""
    parser = argparse.ArgumentParser(prog="run.py verify", description=verify.__doc__)
    parser.add_argument("suite", choices=CHECKS)
    parser.add_argument("--offline", action="store_true")
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--library", type=Path, help="Host interop-fixture image for commands")
    parser.add_argument("--catalog", type=Path, help="One command literal per line instead of the WorldEdit table")
    args = parser.parse_args(sys.argv[2:])
    if args.suite == "commands":
        if args.library is None:
            parser.error("commands requires --library")
    elif args.library or args.catalog:
        parser.error("--library and --catalog are only supported for commands")
    name, group, count = CHECKS[args.suite]
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    classes = out / "classes"
    classes.mkdir()
    flags, extra = [], []
    if args.suite == "commands":
        import kernels

        library = args.library.resolve(strict=True)
        kernels.native(library)
        source = args.catalog or ROOT / "examples/worldedit/src/command/catalog.rs"
        source = source.resolve(strict=True)
        raw = source.read_bytes()
        text = raw.decode("utf-8")
        roots = text.splitlines() if args.catalog else command_roots(text)
        if (not roots or len(roots) != len(set(roots)) or {"as", "/added"}.intersection(roots)
                or any(not root or not root.isprintable() or " " in root for root in roots)):
            raise ValueError("Invalid or duplicate command literal")
        catalog = out / "literals.txt"
        catalog.write_text("\n".join(roots) + "\n", encoding="utf-8")
        count = len(roots)
        extra = [library, library.with_suffix(".txt"), source, catalog]
        flags = ["--enable-native-access=ALL-UNNAMED", "-Xcheck:jni",
                 f"-Dbench.library={library}", f"-Dbench.verifyCatalog={catalog}"]
    jdk = managed_bin(args.offline)
    jars = locked_paths(group, args.offline)
    if any(os.pathsep in str(p) for p in [classes, *jars]):
        raise ValueError("Classpath entry contains a platform separator")
    cp = os.pathsep.join(map(str, [classes, *jars]))
    sources = [SOURCE / "Meter.java", SOURCE / (name + ".java")]
    files = [*sources, LOCK, *jars, *extra]
    inputs = {str(p): input_digest(p) for p in files}
    if args.suite == "commands" and inputs[str(source)] != hashlib.sha256(raw).hexdigest():
        raise ValueError("Command catalog changed during extraction")
    limits = ["-XX:ActiveProcessorCount=2", "-Xmx128m", f"-Djava.io.tmpdir={out}"]
    build = [str(jdk / "javac"), *("-J" + flag for flag in limits), "-proc:none",
             "-Xlint:all", "-Werror", "-cp", cp, "-d", str(classes), *map(str, sources)]
    # Any accidental call to Meter must fail before starting a timer.
    command = [str(jdk / "java"), *limits, *flags, "-Xverify:all", "-ea", "-Dbench.warmup=0",
               "-Dbench.seconds=0", "-Dio.netty.leakDetection.level=paranoid",
               "-cp", cp, "rustfabric.bench." + name, "verify"]

    def execute(cmd, log):
        with (out / log).open("x") as stream:
            subprocess.run(cmd, env=clean_env(), stdout=stream, stderr=subprocess.STDOUT,
                           check=True, timeout=90)

    execute(build, "compile.log")
    if not (classes / "rustfabric" / "bench" / (name + ".class")).is_file():
        raise ValueError(f"Missing compiled entry point for {name}")
    bytecode = input_digest(classes)
    execute(command, "verify.log")
    lines = (out / "verify.log").read_text().splitlines()
    markers = [line for line in lines if line.startswith(("RF_CHECK ", "RF_BENCH "))]
    if args.suite == "commands" and lines != markers:
        raise ValueError(f"Unexpected checked JNI output in {out}")
    if markers != [f"RF_CHECK {name} {count}"] or any("LEAK:" in line for line in lines):
        raise ValueError(f"Incomplete or unexpected verification output in {out}")
    if bytecode != input_digest(classes) or inputs != {str(p): input_digest(p) for p in files}:
        raise ValueError("Verification inputs changed")
    result = {"suite": args.suite, "checks": count, "compile": build, "verify": command,
              "inputs": inputs, "classes_sha256": bytecode}
    (out / "verified.json").write_text(json.dumps(result, indent=2) + "\n")
    print(out / "verified.json")


def main():
    if sys.argv[1:2] == ["verify"]:
        verify()
        return
    args = parse()
    bin_dir = managed_bin(args.offline)
    java = str(bin_dir / "java")
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    classes = out / "classes"
    classes.mkdir()
    sources = [SOURCE / "Meter.java", SOURCE / "Control.java", *args.source]
    pinned = locked_paths(args.group, args.offline) if args.group else []
    classpath = [p.resolve(strict=True) for p in [*pinned, *args.classpath]]
    if any(os.pathsep in str(p) for p in [classes, *classpath]):
        raise SystemExit("A classpath entry contains the platform path separator")
    cp = os.pathsep.join(map(str, [classes, *classpath]))
    inputs = [*sources, *classpath]
    if args.group:
        inputs.append(LOCK)
    # Game JOML contains type annotations on Java 1.2 class files. Ignore
    # that input diagnostic only for this lock group. Keep source lint fatal.
    lint = "-Xlint:all,-classfile" if args.group == "math" else "-Xlint:all"
    compile_cmd = [str(bin_dir / "javac"), lint, "-Werror", "-proc:none",
                   "-d", str(classes), "-cp", cp, *(str(s) for s in sources)]
    if args.library:
        library = args.library.resolve(strict=True)
        if not library.is_file():
            raise SystemExit("--library must point to a native library file")
        inputs.append(library)
        args.jvm_arg.append(f"-Dbench.library={library}")
    meta = {
        "schema": 1, "mode": args.profile, "args": sys.argv[1:],
        "commit": output(["git", "rev-parse", "HEAD"]),
        "dirty": bool(output(["git", "status", "--porcelain"])),
        "cpu": cpu_name(), "arch": platform.machine(), "os": platform.platform(),
        "java": output([java, "--version"]), "python": platform.python_version(),
        "sources_and_jars": {str(p): input_digest(p) for p in inputs},
        "sanitized": sorted(k for k in os.environ if k.upper() in IMPLICIT_OPTIONS),
        "compile": compile_cmd, "forks": [],
    }
    if args.library:
        meta["native_bytes"] = library.stat().st_size
    meta["compile_s"] = timed(compile_cmd, out / "compile.log")
    meta["class_bytes"] = sum(p.stat().st_size for p in classes.rglob("*.class"))
    meta["classes_sha256"] = input_digest(classes)
    with diagnostics(args.profile, out, args.offline, meta) as agent:
        for index in range(args.forks):
            cmd = [java, "--enable-native-access=ALL-UNNAMED", *args.jvm_arg,
                   *profile(args.profile, out, index, agent), f"-Dbench.fork={index}",
                   f"-Dbench.warmup={args.warmup}", f"-Dbench.seconds={args.seconds}",
                   f"-Dbench.capacity={args.capacity}", f"-Dbench.results={out}/fork-{index}.jsonl",
                   "-cp", cp, args.main, *args.args]
            print(f"Running {args.main} {args.profile} fork {index + 1}/{args.forks}", flush=True)
            elapsed = timed(cmd, out / f"fork-{index}.log")
            meta["forks"].append({"command": cmd, "elapsed_s": elapsed})
            (out / "run.json").write_text(json.dumps(meta, indent=2) + "\n")
            if agent or args.profile == "jfr":
                profiler.validate_jfr(args.profile, out / f"fork-{index}", bin_dir / "jfr", output)
    report.write(out, args.forks, args.profile, args.balanced)
    print(out / "summary.md")


if __name__ == "__main__":
    main()
