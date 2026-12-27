"""Replay the pinned upstream Fabric permissions tests in two isolated JVMs."""

import argparse
import hashlib
import json
import os
import subprocess
import zipfile
from pathlib import Path

from core_replay import classpath, compile_launcher, require_isolated_manifest
from run import CACHE, add_cli_option, digest, stage, tool_home
from upstream import distribution
from upstream.core_inputs import fingerprint, inputs, verify
from upstream.game import game_classpath
from upstream.results import EXPECTED, IDENTITIES, identities, origins
from upstream.source import REVISION, checkout

MODULE = "worldedit-fabric"
SUITE = "com.sk89q.worldedit.fabric.internal.FabricPermissionsProviderTest"
TEST_BYTECODE = "b9f568509457fa1055d14ad562f5ab788f0fc6d9a787ddeaee2eb1aad0dd62ef"
# Pinned Fabric Loader, permission and base APIs, JUnit, and javac annotations.
TEST_MODULES = "866c3fad9c8f10ba90712cb02c60a87787bd75afc80c02104c5779853945dba6"
FAMILIES = (
    "fabric-loader-",
    "fabric-permission-api-v1-",
    "fabric-api-base-",
    "junit-",
    "apiguardian-",
    "opentest4j-",
    "error_prone_annotations-",
)


def fabric_inputs(source, baseline):
    report = json.loads((baseline / "tests.json").read_text())
    fabric = report["modules"][MODULE]
    if (
        report["source"] != REVISION
        or report["gradle_exit_code"] != 0
        or fabric["origin"] != "source"
        or fabric["issues"]
        or identities(fabric["declarations"], fabric["cases"]) != IDENTITIES[MODULE]
        or any(case["result"] != "passed" for case in fabric["cases"])
    ):
        raise ValueError("Use the passing original Fabric baseline from upstream.py")
    folder = baseline / MODULE / "test"
    # Filter before resolving files, so the reference implementation and its
    # dependencies never enter the runtime of the packaged mod.
    names = {
        Path(entry).name
        for entry in (folder / "runtime.txt").read_text().split(os.pathsep)
        if Path(entry).name.startswith(FAMILIES)
    }
    paths = inputs(source, folder, MODULE, selected=names)
    observed = fingerprint(*paths)
    expected = {SUITE.replace(".", "/") + ".class": TEST_BYTECODE}
    encoded = json.dumps(observed["dependencies"], separators=(",", ":")).encode()
    if (
        observed["testBytecode"] != expected
        or observed["testResources"]
        or hashlib.sha256(encoded).hexdigest() != TEST_MODULES
    ):
        raise ValueError("Changed Fabric test classes or runtime dependencies")
    return paths, observed


def check_optional_jars(artifact):
    # The original JAR lists optional archive and scripting libraries. Stage
    # it two levels deep to keep every reference inside a fresh directory.
    with zipfile.ZipFile(artifact) as jar:
        raw = jar.read("META-INF/MANIFEST.MF").replace(b"\r\n ", b"")
    entries = [
        line.split()[1:]
        for line in raw.decode().splitlines()
        if line.lower().startswith("class-path:")
    ]
    expected = [
        prefix + name + ".jar"
        for name in ("truezip", "truevfs", "js")
        for prefix in ("", "WorldEdit/", "../", "../WorldEdit/")
    ]
    if entries != [expected] or any((artifact.parent / p).exists() for p in expected):
        raise ValueError("Unexpected optional JAR in source reference")


def case_ids(report):
    cases = report["cases"]
    count = EXPECTED[MODULE][1]
    names = [{"class": SUITE, "name": case["name"]} for case in cases]
    if (
        report["suite"] != SUITE
        or report["found"] != count
        or len(cases) != count
        or report["failures"]
        or identities([], names)[1] != IDENTITIES[MODULE][1]
        or any(case["state"] != "SUCCESSFUL" for case in cases)
    ):
        raise ValueError("Incomplete Fabric permission results")
    expected = [
        f"[engine:junit-jupiter]/[class:{SUITE}]/[method:{row['name']}]"
        for row in cases
    ]
    if expected != [row["id"] for row in cases]:
        raise ValueError("Unexpected JUnit identities")
    return sorted(expected)


def replay(java, folder, artifact, launcher, tests, runtime, candidate):
    folder.mkdir()
    with (folder / "run.log").open("x") as log:
        subprocess.run(
            [
                java / "bin/java",
                "-ea",
                "-Xmx256m",
                "-Xcheck:jni",
                "--enable-native-access=ALL-UNNAMED",
                "-Xlog:class+load=info:file=classes-%p.log:level,tags",
                f"-Drustfabric.cache={folder}/natives",
                "-cp",
                classpath([launcher, tests, artifact, *runtime]),
                "dev.rustfabric.worldedit.replay.CoreLauncher",
                SUITE,
            ],
            stdin=subprocess.DEVNULL,
            stdout=log,
            stderr=subprocess.STDOUT,
            cwd=folder,
            timeout=90,
            check=True,
        )
    classes = origins(folder, artifact, [launcher, tests], candidate=candidate)
    required = {SUITE.removesuffix("Test")}
    if candidate:
        required.add("dev.rustfabric.worldedit.Permissions")
    if not required.issubset(classes):
        raise ValueError("Missing Fabric permission implementation")
    result = json.loads((folder / "suites.jsonl").read_text())
    return {"cases": case_ids(result), "classes": classes}


def execute(args):
    source = checkout(args.source, args.offline)
    paths, observed = fabric_inputs(source, args.baseline)
    tests, _, libraries = paths
    game = game_classpath(args.shared_server_cache)
    modules = [*libraries, *game]
    if len({p.name for p in modules}) != len(modules):
        raise ValueError("Duplicate Fabric runtime module")
    for jar in modules:
        require_isolated_manifest(jar)
    output = args.out.resolve()
    output.mkdir(parents=True, exist_ok=False)
    java = tool_home("java", args.offline, args.cli)
    launcher = compile_launcher(java, output, modules)
    runtime = [p for p in modules if not p.name.startswith("error_prone_annotations-")]
    manifest = [[p.name, digest(p)] for p in runtime]
    summary = {"source": REVISION, "test": TEST_BYTECODE, "runtime": manifest}
    for role, build in (("reference", args.source_build), ("candidate", None)):
        target = output / "artifacts" / role
        target.mkdir(parents=True)
        options = argparse.Namespace(source_build=build, jar=args.jar, stock=None)
        artifact, checksum, version = stage(options, target)
        if build:
            check_optional_jars(artifact)
            summary["source_receipt"] = digest(build / distribution.RECEIPT)
        else:
            require_isolated_manifest(artifact)
        record = replay(
            java, output / role, artifact, launcher, tests, runtime, not build
        )
        verify(paths, observed)
        if digest(artifact, "sha512") != checksum or manifest != [
            [p.name, digest(p)] for p in runtime
        ]:
            raise ValueError("Fabric replay inputs changed")
        summary[role] = {**record, "jar": checksum, "version": version}
    if summary["reference"]["cases"] != summary["candidate"]["cases"]:
        raise ValueError("Fabric case identities differ")
    (output / "tests.json").write_text(json.dumps(summary, indent=2) + "\n")
    print("Matching Fabric permission cases", len(summary["candidate"]["cases"]))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    add_cli_option(parser)
    parser.add_argument("--source", type=Path, default=CACHE / REVISION)
    parser.add_argument("--baseline", type=Path, required=True)
    parser.add_argument("--source-build", type=Path, required=True)
    parser.add_argument("--jar", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--shared-server-cache", type=Path)
    parser.add_argument("--offline", action="store_true")
    execute(parser.parse_args())


if __name__ == "__main__":
    main()
