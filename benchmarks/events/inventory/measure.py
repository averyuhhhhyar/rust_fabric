"""Measure the actual packaged inventory adapters without launching Minecraft."""
import argparse
import json
from pathlib import Path
import subprocess
import sys
from zipfile import ZipFile


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
FIXTURES = ROOT / "tests" / "fixtures"
sys.path.insert(0, str(ROOT / "benchmarks" / "java"))
import release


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


def inspect(path, native_cpu):
    report = release.check(path, native_cpu=native_cpu)
    if report["selection"]["mode"] != "selected" or len(report["natives"]) != 1:
        raise ValueError(f"Expected one selected host library for {path}")
    with ZipFile(path) as jar:
        sizes = {entry.filename: entry.file_size for entry in jar.infolist()}
    return {
        "sha256": report["jar_sha256"],
        "receipt_sha256": report["receipt_sha256"],
        "compilation": report["compilation"],
        "native_sha256": report["natives"],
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
    parser.add_argument("--native", action="store_true", help="Require two host-specific CPU builds")
    args = parser.parse_args()
    metadata = {
        "unfiltered": inspect(args.unfiltered, args.native),
        "filtered": inspect(args.filtered, args.native),
    }
    old, new = metadata.values()
    expected = "filter.38.player.screen_InventoryScreen.when.enter.snapshot_1"
    filters = new["filters"]
    if (old["filters"] or set(filters) != {"38"}
            or [guard["key"] for guard in filters["38"]] != [expected]):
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
        options.extend(["--balanced", "--forks", "6", "--warmup", "1.5", "--seconds", "2"])
    jars = [args.unfiltered.resolve(), args.filtered.resolve()]
    subprocess.run([*options, "--", *map(str, jars)], cwd=ROOT, check=True)
    for index in range(1 if args.smoke else 6):
        log = (args.out / f"fork-{index}.log").read_text()
        expected = ["Player inventory:", "Slot 1: Pick ⛏ 🟨 x3"] * 6
        observed = [line for line in log.splitlines() if line.startswith(("Player inventory:", "Slot "))]
        if observed != expected or "WARNING" in log or "Exception in thread" in log:
            raise RuntimeError(f"Unexpected output in fork {index}")
    for name, path in zip(metadata, jars, strict=True):
        if metadata[name] != inspect(path, args.native):
            raise RuntimeError(f"Input changed during the run: {path}")
    (args.out / "jars.json").write_text(json.dumps(metadata, indent=2) + "\n")


if __name__ == "__main__":
    main()
