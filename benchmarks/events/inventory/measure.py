"""Measure the actual packaged inventory adapters without launching Minecraft."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
from zipfile import ZipFile


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
FIXTURES = ROOT / "tests" / "fixtures"


def sources():
    yield from sorted((HERE / "java").rglob("*.java"))
    fabric = FIXTURES / "interop/java/net/fabricmc/fabric/api"
    yield fabric / "event/Event.java"
    yield fabric / "client/event/lifecycle/v1/ClientTickEvents.java"
    tick = FIXTURES / "ticks/java/net/minecraft"
    for name in ("client/Minecraft.java", "client/gui/Gui.java", "client/gui/screens/Screen.java",
                 "client/gui/screens/inventory/InventoryScreen.java", "client/multiplayer/ClientLevel.java",
                 "client/player/LocalPlayer.java", "core/BlockPos.java", "world/level/ChunkPos.java",
                 "resources/ResourceKey.java", "world/level/Level.java"):
        yield tick / name
    for path in sorted((FIXTURES / "usage/java/net/minecraft").rglob("*.java")):
        if path.name != "LocalPlayer.java":
            yield path


def inspect(path):
    digest = sha256(path.read_bytes()).hexdigest()
    report = json.loads(path.with_suffix(".bindings.json").read_text())
    if report["jar_sha256"] != digest:
        raise ValueError(f"Mismatched binding report for {path}")
    if report["selection"]["mode"] != "selected" or report["build"]["debuginfo"]:
        raise ValueError(f"Expected a selected release build for {path}")
    with ZipFile(path) as jar:
        sizes = {entry.filename: entry.file_size for entry in jar.infolist()}
    return {
        "sha256": digest,
        "jar_bytes": path.stat().st_size,
        "class_bytes": sum(size for name, size in sizes.items() if name.endswith(".class")),
        "native_bytes": {name: size for name, size in sizes.items() if name.startswith("natives/")},
        "selected": report["selection"],
        "filters": report.get("filters", {}),
        "build": report["build"],
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("unfiltered", type=Path)
    parser.add_argument("filtered", type=Path)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--smoke", action="store_true", help="Single correctness fork with JNI checks")
    args = parser.parse_args()
    metadata = {"unfiltered": inspect(args.unfiltered), "filtered": inspect(args.filtered)}
    old, new = metadata.values()
    if old["filters"] or set(new["filters"]) != {"38"}:
        parser.error("Expected an unfiltered JAR followed by the inventory event builder JAR")
    if old["build"] != new["build"] or old["selected"]["api"] != new["selected"]["api"]:
        parser.error("Build flags or framework API differ")
    runner = ROOT / "benchmarks/java/run.py"
    options = [sys.executable, str(runner), "--offline", "--out", str(args.out.resolve()),
               "--main", "rustfabric.bench.InventoryBench"]
    for path in sources():
        options.extend(["--source", str(path)])
    if args.smoke:
        options.extend(["--forks", "1", "--warmup", "0.02", "--seconds", "0.02",
                        "--jvm-arg=-Xcheck:jni"])
    else:
        options.extend(["--forks", "6", "--warmup", "1.5", "--seconds", "2"])
    jars = [args.unfiltered.resolve(), args.filtered.resolve()]
    subprocess.run([*options, "--", *map(str, jars)], cwd=ROOT, check=True)
    for index in range(1 if args.smoke else 6):
        log = (args.out / f"fork-{index}.log").read_text()
        expected = ["Player inventory:", "Slot 1: Pick ⛏ 🟨 x3"] * 6
        observed = [line for line in log.splitlines() if line.startswith(("Player inventory:", "Slot "))]
        if observed != expected or "WARNING" in log or "Exception in thread" in log:
            raise RuntimeError(f"Unexpected output in fork {index}")
    for name, path in zip(metadata, jars, strict=True):
        if metadata[name] != inspect(path):
            raise RuntimeError(f"Input changed during the run: {path}")
    (args.out / "jars.json").write_text(json.dumps(metadata, indent=2) + "\n")


if __name__ == "__main__":
    main()
