"""Replay the candidate's own JVM assertions in separate managed processes."""

import argparse
import json
import os
import subprocess
from pathlib import Path

from caller_replay import BRIDGE, MOD_ID, check_rejection, launch, read_artifact
from core_replay import classpath, require_isolated_manifest, source_inventory
from run import REFERENCE, add_cli_option, digest, tool_home
from upstream.core_inputs import directory_manifest
from upstream.game import game_classpath
from upstream.source import REVISION

# The native export reached first is also the one expected in a failed load.
OWNERS = {
    "ShareBoundaryChecks": "com.sk89q.worldedit.extent.clipboard.io.share.ClipboardShareDestinations",
    "ManifestChecks": "com.sk89q.worldedit.WorldEditManifest",
    "NativeNbtChecks": "dev.rustfabric.worldedit.NativeNbt",
    "ActorChecks": "com.sk89q.worldedit.extension.platform.AbstractPlayerActor",
    "MaskCompletionChecks": "com.sk89q.worldedit.extension.factory.parser.mask.BlocksMaskParser",
    "PlacementChecks": "com.sk89q.worldedit.extension.platform.permission.ActorSelectorLimits",
    "SessionChecks": "com.sk89q.worldedit.session.SessionManager",
}
EXPORTS = {
    "ActorChecks": ("DirectionValues", "SightLines"),
    "MaskCompletionChecks": ("Strings",),
    "PlacementChecks": ("PlacementValues",),
    "SessionChecks": ("PlatformSelection", "PlacementValues"),
}
MARKERS = {
    "SessionChecks": [
        "RF_SESSION detached saves, owner reload, foreign data and invalid files OK",
    ],
    "NativeNbtChecks": [
        "RF_STATE mixed palette, escaped compound, nested lists and detached copies OK"
    ],
    "ActorChecks": [
        "RF_ACTOR permissions, messages, held items and movement OK",
        "RF_ACTOR compass edges and offset OK",
        "RF_ACTOR trace order, continuation, failure and last face OK",
    ],
}


def validate(name, loaded, text):
    expected = {OWNERS[name]}
    if name in EXPORTS:
        expected.add(BRIDGE)
        expected.update(
            "dev.rustfabric.worldedit." + export for export in EXPORTS[name]
        )
    if not expected.issubset(loaded):
        raise ValueError(
            f"Missing owners for {name}: {sorted(expected.difference(loaded))}"
        )
    markers = [line for line in text.splitlines() if line.startswith("RF_")]
    if markers != MARKERS.get(name, []) or "WARNING in native method" in text:
        raise ValueError(f"Invalid output for {name}")
    return markers


def check_native_failure(main, export, status, text, marker):
    # The event bus reports handler failures without rethrowing. Session
    # acquisition must then fail because platform selection never completed.
    wrapped = main == "dev.rustfabric.worldedit.replay.SessionChecks"
    if wrapped:
        end = (
            'Exception in thread "main" com.sk89q.worldedit.extension.platform.'
            "NoCapablePlatformException: No platform was found supporting CONFIGURATION"
        )
        if end not in text.splitlines() or not all(
            frame in text
            for frame in (
                "java.lang.reflect.InvocationTargetException",
                "at com.sk89q.worldedit.util.eventbus.EventBus.post(",
                "at com.sk89q.worldedit.extension.platform.PlatformManager.handlePlatformsRegistered(",
                "at dev.rustfabric.worldedit.PlatformSelection.select(",
                "at com.sk89q.worldedit.session.SessionManager.get(",
            )
        ):
            raise ValueError("Missing failed session registration")
    check_rejection(main, export, status, text, marker, wrapped=wrapped)


def compiler_annotations(baseline, pristine):
    # The game supplies Gson, but javac also needs its InlineMe annotation
    # with -Xlint:all -Werror. Keep this dependency off the runtime classpath.
    name = "error_prone_annotations-2.52.0.jar"
    checksum = "24822b246a2da324006fc5a1c940b1d2cf9cd716e530155c39fea695d5ab01c4"
    runtime = baseline / "worldedit-core/test/runtime.txt"
    paths = [
        Path(p) for p in runtime.read_text().split(os.pathsep) if Path(p).name == name
    ]
    if (
        pristine["dependencies"].count([name, checksum]) != 1
        or len(paths) != 1
        or not paths[0].is_absolute()
        or not paths[0].is_file()
        or digest(paths[0]) != checksum
    ):
        raise ValueError(
            "Expected the pinned compiler annotations in the source runtime"
        )
    return paths[0]


def execute(args):
    _, pristine = source_inventory(args.baseline)
    annotations = compiler_annotations(args.baseline, pristine)
    game = game_classpath(args.shared_server_cache)
    runtime = [[p.name, digest(p)] for p in game]
    candidate = read_artifact(args.candidate.resolve(), pristine, False, game=runtime)
    jar, checksum, _ = candidate
    if checksum == REFERENCE:
        raise ValueError("Expected a candidate JAR")
    require_isolated_manifest(jar)
    java = tool_home("java", args.offline, args.cli)
    root = args.out.resolve()
    root.mkdir(parents=True, exist_ok=False)
    classes = root / "callers"
    suite = Path(__file__).resolve().parent / "upstream"
    sources = [suite / (name + ".java") for name in OWNERS]
    subprocess.run(
        [
            java / "bin/javac",
            "-proc:none",
            "-Xlint:all,-path",
            "-Werror",
            "-cp",
            classpath([jar, annotations, *game]),
            "-d",
            classes,
            *sources,
        ],
        check=True,
    )
    compiled = directory_manifest(classes)
    results = {}
    for name in OWNERS:
        main = (
            name
            if name == "NativeNbtChecks"
            else "dev.rustfabric.worldedit.replay." + name
        )
        output = root / name
        _, text, loaded = launch(
            java, output, classes, game, candidate, main, root / "natives"
        )
        lines = validate(name, loaded, text)
        if compiled != directory_manifest(classes):
            raise ValueError("Assertion bytecode changed")
        results[name] = {"loaded": loaded, "markers": lines}
        if name in EXPORTS:
            blocked = output / "blocked"
            cache = output / "blocked-cache"
            status, text, _ = launch(
                java, blocked, classes, game, candidate, main, cache, blocked=True
            )
            export = "dev.rustfabric.worldedit." + EXPORTS[name][0]
            check_native_failure(main, export, status, text, cache / MOD_ID)
            if compiled != directory_manifest(classes):
                raise ValueError("Assertion bytecode changed")
            results[name]["blocked_native"] = export
        print(name, "passed")
    if runtime != [[p.name, digest(p)] for p in game]:
        raise ValueError("Candidate game libraries changed during replay")
    report = {
        "source": REVISION,
        "jar": checksum,
        "callers": compiled,
        "compiler_annotations": [annotations.name, digest(annotations)],
        "candidate_runtime": runtime,
        "results": results,
    }
    (root / "assertions.json").write_text(json.dumps(report, indent=2) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    add_cli_option(parser)
    parser.add_argument("--baseline", type=Path, required=True)
    parser.add_argument("--candidate", type=Path, required=True)
    parser.add_argument("--shared-server-cache", type=Path)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--offline", action="store_true")
    execute(parser.parse_args())


if __name__ == "__main__":
    main()
