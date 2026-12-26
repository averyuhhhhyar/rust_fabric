#!/usr/bin/env python3
"""Run the packaged read path and its old loop in isolated Fabric GameTest JVMs."""
import argparse
import json
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import time
import zipfile

import profiler
import release
import report
from run import HERE, ROOT, SOURCE, clean_env, cpu_name, diagnostics, managed_bin, output, profile, sha256


def parse():
    options = argparse.ArgumentParser(description=__doc__)
    options.add_argument("--jar", type=Path, required=True, help="Packaged commands fixture")
    options.add_argument("--out", type=Path, required=True, help="New result directory")
    options.add_argument("--previous", type=Path, help="Earlier commands-fixture JAR for paired control")
    options.add_argument("--focused", action="store_true", help="Four palette controls and a single-cell volume")
    options.add_argument("--offline", action="store_true")
    options.add_argument("--forks", type=int, default=6)
    options.add_argument("--warmup", type=float, default=.5)
    options.add_argument("--seconds", type=float, default=.75)
    options.add_argument("--profile", choices=profiler.MODES,
                         default="timing")
    args = options.parse_args()
    if not 0 < args.warmup <= 4 or not 0 < args.seconds <= 4:
        options.error("Warmup and timing must be positive and at most four seconds each")
    divisor = 3 if args.previous else 6
    if not 1 <= args.forks <= 100 or (args.profile == "timing" and args.forks % divisor):
        options.error(f"Supply 1 to 100 forks and a multiple of {divisor} for timing comparisons")
    return args


def fixture(jar):
    with zipfile.ZipFile(jar) as z:
        if json.loads(z.read("fabric.mod.json"))["id"] != "rust-fabric-commands":
            raise ValueError("Supply a commands-fixture JAR")
        [commands] = [name for name in z.namelist() if name.endswith("/ServerCommands.class")]
        namespace = commands.rsplit("/", 1)[0]
        reader = z.getinfo(namespace + "/SectionRead.class")
        return namespace.replace("/", "."), z.getinfo(commands).file_size + reader.file_size


def stage(out):
    """Mirror the normal Loom project and add only development JVM arguments."""
    harness = out / "harness"
    source = harness / "java" / "rustfabric" / "bench"
    source.mkdir(parents=True)
    tests = HERE / "gametest"
    files = [SOURCE / "Meter.java", tests / "SectionReads.java", tests / "PackagedReads.java",
             tests / "ItemLookups.java"]
    for file in files:
        shutil.copyfile(file, source / file.name)
    (harness / "resources").mkdir()
    (harness / "resources" / "fabric.mod.json").write_text(json.dumps({
        "schemaVersion": 1, "id": "rustfabric-section-test", "version": "1.0.0",
        "entrypoints": {"fabric-gametest": ["rustfabric.bench.SectionReads"]},
    }))
    for name in ("versions/26.4.1.properties", "java/build.gradle", "java/settings.gradle",
                 "java/gradle.properties"):
        target = out / name
        target.parent.mkdir(exist_ok=True)
        shutil.copyfile(ROOT / name, target)
        files.append(ROOT / name)
    with (out / "java/build.gradle").open("a") as build:
        build.write("""
def measuredArgs = new groovy.json.JsonSlurper().parseText(providers.gradleProperty('benchJvm').get())
tasks.named('fabricServer') { jvmArgs.addAll(measuredArgs) }
""")
    return files


def main():
    args = parse()
    jar = args.jar.resolve(strict=True)
    namespace, bytecode = fixture(jar)
    packages = {"current": release.check(jar)}
    jdk = managed_bin(args.offline).parent
    cmd = ["cargo", "fabric", "doctor", "--print", "gradle-home"]
    gradle = Path(output(cmd + (["--offline"] if args.offline else [])))
    [agent] = (gradle / "lib/agents").glob("gradle-instrumentation-agent-*.jar")
    [cli] = (gradle / "lib").glob("gradle-gradle-cli-main-*.jar")
    out = args.out.resolve()
    out.mkdir(parents=True)
    files = stage(out)
    controls = ["-Dbench.focused=true"] if args.focused else []
    if args.previous:
        previous = args.previous.resolve(strict=True)
        before_namespace, _ = fixture(previous)
        packages["previous"] = release.check(previous)
        release.require_same_native(packages["current"], packages["previous"])
        if before_namespace != namespace:
            raise ValueError("The two fixtures use different Java packages")
        controls.append(f"-Dbench.previous={previous}")
        files.append(previous)
    java = str(jdk / "bin/java")
    launcher = [java, "--enable-native-access=ALL-UNNAMED", "-Xms64m", "-Xmx64m",
                f"-javaagent:{agent}", "-jar", str(cli), "--console=plain", "--no-daemon"]
    if args.offline:
        launcher.append("--offline")
    launcher.extend(["fabricServer", f"-PmodJar={jar}", "-PgameTest",
                     f"-PtestSources={out / 'harness'}"])
    meta = {
        "schema": 1, "args": sys.argv[1:], "mode": args.profile,
        "cpu": cpu_name(), "os": platform.platform(), "arch": platform.machine(),
        "java": output([java, "--version"]), "python": platform.python_version(),
        "commit": output(["git", "rev-parse", "HEAD"]),
        "dirty": bool(output(["git", "status", "--porcelain"])),
        "inputs": {str(p): sha256(p) for p in [*files, jar, Path(__file__)]},
        "packages": packages,
        "adapter_bytes": bytecode, "jar_bytes": jar.stat().st_size, "forks": [],
    }
    with diagnostics(args.profile, out, args.offline, meta) as native_agent:
        for i in range(args.forks):
            world = out / f"world-{i}"
            world.mkdir()
            (world / "server.properties").write_text("level-seed=260401\n")
            params = [*controls, *profile(args.profile, out, i, native_agent), f"-Dbench.fork={i}", f"-Dbench.prefix={namespace}",
                      f"-Dbench.warmup={args.warmup}", f"-Dbench.seconds={args.seconds}",
                      f"-Dbench.results={out / f'fork-{i}.jsonl'}"]
            command = [*launcher, f"-PgameDir={world}", f"-PbenchJvm={json.dumps(params)}"]
            log = out / f"fork-{i}.log"
            print(f"Running Fabric section trial {i + 1}/{args.forks}", flush=True)
            start = time.monotonic()
            with log.open("w") as stream:
                result = subprocess.run(command, cwd=out / "java", env=clean_env() | {"JAVA_HOME": str(jdk)},
                                        stdout=stream, stderr=subprocess.STDOUT, check=False)
            if result.returncode:
                raise SystemExit(f"GameTest failed, see {log}")
            meta["forks"].append({"command": command, "elapsed_s": time.monotonic() - start})
            (out / "run.json").write_text(json.dumps(meta, indent=2) + "\n")
            if native_agent or args.profile == "jfr":
                profiler.validate_jfr(args.profile, out / f"fork-{i}", jdk / "bin/jfr", output)
    for label, package in packages.items():
        path = jar if label == "current" else previous
        if release.check(path) != package:
            raise ValueError(f"{path} changed while the server was running")
    report.write(out, args.forks, args.profile, balanced=args.profile == "timing")
    print(out / "summary.md")


if __name__ == "__main__":
    main()
