"""Compile supplemental ABI checks once against stock and replay on a second JAR."""

import argparse
import json
import subprocess
import zipfile
from pathlib import Path

from core_replay import classpath, source_inventory
from run import CACHE, REFERENCE, add_cli_option, digest, tool_home
from upstream.core_inputs import directory_manifest, inputs, verify
from upstream.results import origins
from upstream.source import REVISION, checkout

OBSERVATIONS = {
    "ConvolutionChecks": 65,
    "SideEffectsChecks": 9,
    "EventBusChecks": 3,
    "PathChecks": 14,
    "StringChecks": 8,
    "ContextChecks": 16,
    "VectorChecks": 9,
    "SorterChecks": 16,
}
CHECKS = {
    "ConvolutionChecks": [
        "com.sk89q.worldedit.math.convolution." + name
        for name in ("GaussianKernel", "LinearKernel", "HeightMapFilter", "Kernel")
    ],
    "SideEffectsChecks": [
        "com.sk89q.worldedit.util." + name
        for name in ("SideEffect", "SideEffect$State", "SideEffectSet")
    ],
    "EventBusChecks": [
        "com.sk89q.worldedit.util.eventbus." + name
        for name in (
            "EventBus",
            "EventHandler",
            "EventHandler$Priority",
            "Subscribe",
            "MethodEventHandler",
            "MethodHandleEventHandler",
        )
    ],
    "SorterChecks": [
        "com.sk89q.worldedit.math.BlockVector3",
        "com.sk89q.worldedit.internal.util.RegionOptimizedVectorSorter",
    ],
    "VectorChecks": [
        "com.sk89q.worldedit.math." + name
        for name in ("BitMath", "BlockVector2", "BlockVector3", "Vector2", "Vector3")
    ],
    "PathChecks": ["com.sk89q.worldedit.util.io.file.MorePaths"],
    "StringChecks": ["com.sk89q.util.StringUtil"],
    "ContextChecks": ["com.sk89q.worldedit.internal.util.LogManagerCompat"]
    + [
        "com.sk89q.minecraft.util.commands." + name
        for name in (
            "CommandContext",
            "CommandLocals",
            "SuggestionContext",
            "CommandException",
        )
    ],
}


def read_artifact(directory, pristine, stock):
    report = json.loads((directory / "tests.json").read_text())
    jar = directory / "worldedit.jar"
    surface = directory / "surface.json"
    if (
        report["source"] != REVISION
        or report["jar"] != digest(jar, "sha512")
        or report["surface"] != digest(surface)
        or any(report[key] != value for key, value in pristine.items())
    ):
        raise ValueError(f"Modified or incompatible replay at {directory}")
    if stock and (report["jar"] != REFERENCE or report["issues"]):
        raise ValueError("Use a passing, pinned stock core replay")
    return jar, report["jar"], set(json.loads(surface.read_text()))


def verify_manifest(jar, *, stock):
    # The pinned distribution advertises optional scripting and archive
    # libraries in adjacent directories. They must remain absent in this run.
    with zipfile.ZipFile(jar) as archive:
        names = [
            name
            for name in archive.namelist()
            if name.upper() == "META-INF/MANIFEST.MF"
        ]
        if not names and not stock:
            return
        if len(names) != 1:
            raise ValueError("Unexpected distribution manifest")
        manifest = archive.read(names[0]).decode()
    lines = []
    for line in manifest.splitlines():
        if line.startswith(" ") and lines:
            lines[-1] += line[1:]
        else:
            lines.append(line)
    entries = [line for line in lines if line.lower().startswith("class-path:")]
    if not entries and not stock:
        return
    expected = [
        prefix + library + ".jar"
        for library in ("truezip", "truevfs", "js")
        for prefix in ("", "WorldEdit/", "../", "../WorldEdit/")
    ]
    if len(entries) != 1 or entries[0].split()[1:] != expected:
        raise ValueError("Unexpected distribution classpath")
    if any((jar.parent / name).exists() for name in expected):
        raise ValueError("Optional distribution libraries must be absent")


def windows_jvm(java):
    settings = subprocess.run(
        [java / "bin/java", "-XshowSettings:properties", "-version"],
        capture_output=True,
        text=True,
        check=True,
        timeout=30,
    )
    names = [
        line.partition("=")[2].strip()
        for line in settings.stderr.splitlines()
        if line.strip().startswith("os.name =")
    ]
    if len(names) != 1:
        raise ValueError("Missing or ambiguous managed JVM host")
    return names[0].startswith("Windows")


def check_output(name, lines, loaded, *, windows):
    expected = OBSERVATIONS[name] + (3 if windows and name == "PathChecks" else 0)
    if len(lines) != expected or not set(CHECKS[name]).issubset(loaded):
        raise ValueError(f"Incomplete caller run for {name}")


def check_declarations(name, original, candidate):
    for cls in CHECKS[name]:
        prefix = cls.replace(".", "/") + " "
        expected = {line for line in original if line.startswith(prefix)}
        actual = {line for line in candidate if line.startswith(prefix)}
        if not expected or actual != expected:
            raise ValueError(f"Public declarations differ for {cls}")


def run(java, output, classes, dependencies, artifact, name, windows, *, cache):
    jar, checksum, _ = artifact
    output.mkdir(parents=True)
    log = output / "launch.log"
    with log.open("w") as stream:
        subprocess.run(
            [
                java / "bin/java",
                "-ea",
                "-Xcheck:jni",
                "--enable-native-access=ALL-UNNAMED",
                "-Xlog:class+load=info:file=classes-%p.log:level,tags",
                f"-Drustfabric.cache={cache}",
                "-cp",
                classpath([classes, jar, *dependencies]),
                "dev.rustfabric.worldedit.replay." + name,
            ],
            cwd=output,
            stdin=subprocess.DEVNULL,
            stdout=stream,
            stderr=subprocess.STDOUT,
            check=True,
            timeout=60,
        )
    lines = [
        line for line in log.read_text().splitlines() if line.startswith("RF_RESULT ")
    ]
    loaded = origins(output, jar, [classes])
    check_output(name, lines, loaded, windows=windows)
    if digest(jar, "sha512") != checksum:
        raise ValueError(f"Artifact changed during {name}")
    return {"lines": lines, "jar": checksum, "loaded": loaded}


def execute(args):
    source = checkout(args.source, args.offline)
    _, pristine = source_inventory(args.baseline)
    paths = inputs(source, args.baseline / "worldedit-core/test")
    verify(paths, pristine)
    dependencies = paths[2]
    stock = read_artifact(args.stock.resolve(), pristine, True)
    candidate = read_artifact(args.candidate.resolve(), pristine, False)
    if stock[1] == candidate[1]:
        raise ValueError("Choose a different candidate JAR")
    verify_manifest(stock[0], stock=True)
    verify_manifest(candidate[0], stock=False)
    java = tool_home("java", args.offline, args.cli)
    windows = windows_jvm(java)
    output = args.out.resolve()
    output.mkdir(parents=True, exist_ok=False)
    classes = output / "callers"
    selected = list(dict.fromkeys(args.check or CHECKS))
    sources = [
        Path(__file__).resolve().parent / "upstream/callers" / (name + ".java")
        for name in selected
    ]
    subprocess.run(
        [
            java / "bin/javac",
            "-proc:none",
            "-Xlint:all,-path",
            "-Werror",
            "-cp",
            classpath([stock[0], *dependencies]),
            "-d",
            classes,
            *sources,
        ],
        check=True,
    )
    compiled = directory_manifest(classes)
    results = {}
    for name in selected:
        check_declarations(name, stock[2], candidate[2])
        pair = {}
        for label, artifact in (("stock", stock), ("candidate", candidate)):
            pair[label] = run(
                java,
                output / name / label,
                classes,
                dependencies,
                artifact,
                name,
                windows,
                # NativeBridge verifies the extracted library digest on every load.
                cache=output / "natives" / label,
            )
            if compiled != directory_manifest(classes):
                raise ValueError("Caller bytecode changed")
        if pair["stock"]["lines"] != pair["candidate"]["lines"]:
            raise ValueError(f"Caller output differs for {name}")
        results[name] = pair
        print(name, "matched", len(pair["stock"]["lines"]), "observations")
    verify(paths, pristine)
    report = {"source": REVISION, "callers": compiled, "results": results}
    (output / "callers.json").write_text(json.dumps(report, indent=2) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    add_cli_option(parser)
    parser.add_argument("--source", type=Path, default=CACHE / REVISION)
    parser.add_argument("--baseline", type=Path, required=True)
    parser.add_argument("--stock", type=Path, required=True)
    parser.add_argument("--candidate", type=Path, required=True)
    parser.add_argument("--check", action="append", choices=CHECKS)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--offline", action="store_true")
    execute(parser.parse_args())


if __name__ == "__main__":
    main()
