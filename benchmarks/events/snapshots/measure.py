"""Measure two checked release JARs with the same already-running Tokio task."""
import argparse
import json
from pathlib import Path
import subprocess
import sys
from zipfile import ZipFile


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
FIXTURES = ROOT / "tests" / "fixtures"
JAVA = ROOT / "benchmarks" / "java"
sys.path.insert(0, str(JAVA))
import release
import run


def sources():
    yield HERE / "AdmissionBench.java"
    yield HERE.parent / "inventory/java/net/fabricmc/api/ClientModInitializer.java"
    yield FIXTURES / "samples/standalone/Projected.java"
    api = FIXTURES / "interop/java/net/fabricmc/fabric/api"
    yield api / "event/Event.java"
    yield api / "client/event/lifecycle/v1/ClientTickEvents.java"
    yield from sorted((FIXTURES / "samples/java/net").rglob("*.java"))
    game = FIXTURES / "usage/java/net/minecraft"
    for entry in [
        "core/DefaultedRegistry.java", "core/registries/BuiltInRegistries.java",
        "resources/Identifier.java", "network/chat/Component.java",
        "world/item/Item.java", "world/level/block/Block.java",
    ]:
        yield game / entry


def inspect(path, gated):
    receipt = release.check(path)
    if len(receipt["natives"]) != 1 or receipt["selection"]["mode"] != "selected":
        raise ValueError(f"{path} needs a selected, single-platform release")
    filters = receipt["filters"]
    if set(filters) != {"38"} or len(filters["38"]) != 1:
        raise ValueError(f"Expected one end-tick guard in {path}")
    guard = filters["38"][0]
    key = "filter.38.player." + ("pending_1" if gated else "snapshot_1")
    if guard["key"] != key or guard.get("admission", False) != gated:
        raise ValueError(f"Unexpected admission policy in {path}")
    with ZipFile(path) as jar:
        mod = json.loads(jar.read("fabric.mod.json"))
        if mod.get("id") != "samples" or mod.get("entrypoints") != {
                "client": ["dev.rustfabric.samples.SamplesClient"]}:
            raise ValueError(f"Expected samples-fixture client in {path}")
        classes = [member for member in jar.infolist() if member.filename.endswith(".class")]
        native = [member for member in jar.infolist() if member.filename.startswith("natives/")]
    return {
        **receipt,
        "mod": mod,
        "jar_bytes": path.stat().st_size,
        "class_bytes": sum(entry.file_size for entry in classes),
        "native_bytes": sum(entry.file_size for entry in native),
    }


def pair(jars):
    baseline, candidate = [inspect(path, index == 1) for index, path in enumerate(jars)]
    for field in ("mod", "build", "compilation"):
        if baseline[field] != candidate[field]:
            raise ValueError(f"Inconsistent release options in {field}")
    left, right = baseline["selection"], candidate["selection"]
    first, second = (item["filters"]["38"][0] for item in (baseline, candidate))

    def payload(guard):
        return {k: v for k, v in guard.items() if k not in ("key", "admission")}

    if payload(first) != payload(second):
        raise ValueError("Mismatched guards or snapshot payloads")

    def normalize(calls):
        return {c for c in calls if not c.startswith("filter.")}

    if left["api"] != right["api"] or normalize(left["calls"]) != normalize(right["calls"]):
        raise ValueError("Mismatched selected API or field usage")
    return {"rust": baseline, "early": candidate}


def check_only(out, jars):
    # Correctness runs never warm up, sample timings or publish a speed comparison.
    tools = run.managed_bin(True)
    out.mkdir(parents=True, exist_ok=False)
    classes = out / "classes"
    classes.mkdir()
    subprocess.run([tools / "javac", "-proc:none", "-Xlint:all", "-Werror",
                    "-classpath", classes, "-d", classes,
                    run.SOURCE / "Meter.java", run.SOURCE / "Control.java", *sources()],
                   cwd=ROOT, env=run.clean_env(), check=True)
    with (out / "fork-0.log").open("w") as log:
        subprocess.run([tools / "java", "--enable-native-access=ALL-UNNAMED",
                        "-Xcheck:jni", "-Dadmission.check=true", f"-Drustfabric.cache={out / 'native'}",
                        "-cp", classes,
                        "rustfabric.bench.AdmissionBench", *jars],
                       cwd=ROOT, env=run.clean_env(), check=True,
                       stdout=log, stderr=subprocess.STDOUT)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--smoke", action="store_true", help="One correctness fork with JNI checks")
    parser.add_argument("--baseline", required=True, type=Path, help="Release JAR with Rust-only admission")
    parser.add_argument("--candidate", required=True, type=Path, help="Release JAR with early admission")
    args = parser.parse_args()
    jars = [path.resolve(strict=True) for path in (args.baseline, args.candidate)]
    metadata = pair(jars)
    command = [sys.executable, str(JAVA / "run.py"), "--offline", "--out", str(args.out.resolve()),
               "--main", "rustfabric.bench.AdmissionBench"]
    for path in sources():
        command.extend(["--source", str(path)])
    forks = 1 if args.smoke else 8
    command.extend(["--forks", str(forks)])
    if args.smoke:
        check_only(args.out.resolve(), jars)
    else:
        command.extend(["--balanced", "--warmup", "1", "--seconds", "1.5",
                        f"--jvm-arg=-Drustfabric.cache={args.out.resolve() / 'native'}"])
        subprocess.run([*command, "--", *map(str, jars)], cwd=ROOT, check=True)
    for index in range(forks):
        log = (args.out / f"fork-{index}.log").read_text()
        if args.smoke and log.count("ADMISSION_CHECK matches=") != 5:
            raise RuntimeError("Missing correctness input")
        if log.count("ADMISSION_BOTH_STOPPED") != 1 or "WARNING" in log or "Exception in thread" in log:
            raise RuntimeError(f"Failed worker lifecycle check in fork {index}")
    if metadata != pair(jars):
        raise RuntimeError("Input JARs changed while the comparison was running")
    (args.out / "jars.json").write_text(json.dumps(metadata, indent=2) + "\n")


if __name__ == "__main__":
    main()
