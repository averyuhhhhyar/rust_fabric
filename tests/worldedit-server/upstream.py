"""Run the pinned WorldEdit tests from source or replay their bytecode against a Fabric JAR."""

import argparse
import json
import os
import shutil
import subprocess
from pathlib import Path

from run import (
    CACHE,
    HERE,
    ROOT,
    add_cli_option,
    cargo_environment,
    digest,
    fabric_command,
    stage,
    tool_home,
)
from upstream import distribution
from upstream.core_inputs import baseline, fingerprint, input_key, inputs
from upstream.results import EXPECTED, inspect
from upstream.source import REVISION, checkout
from upstream.transform import platform_transform


def java_tools(java, folder):
    output = folder / "tools"
    subprocess.run(
        [
            java / "bin/javac",
            "-Xlint:all",
            "-Werror",
            "-d",
            output,
            HERE / "upstream/TestTargets.java",
        ],
        check=True,
    )
    return output


def bukkit_fixture(java, output, baseline, offline, cli=None):
    """Build test-only bindings against the same Bukkit dependencies as the pristine tests."""
    project = output / "bukkit"
    source = project / "src"
    source.mkdir(parents=True)
    shutil.copyfile(HERE / "bukkit/lib.rs", source / "lib.rs")
    shutil.copyfile(ROOT / "Cargo.lock", project / "Cargo.lock")
    package = "worldedit-permission-tests"
    manifest = project / "Cargo.toml"
    manifest.write_text(f"""
[workspace]
[package]
name = "{package}"
version = "0.1.0"
edition = "2024"
publish = false
[lib]
crate-type = ["cdylib"]
[dependencies]
fabric = {{ path = {json.dumps(str(ROOT / "crates/fabric"))}, default-features = false, features = ["mc-26-4-1"] }}
[lints.rust]
warnings = "deny"
""")
    options = ["--offline"] if offline else []
    env = cargo_environment(offline)
    env["CARGO_TARGET_DIR"] = str(ROOT / "target")
    subprocess.run(
        ["cargo", "test", *options, "--manifest-path", manifest],
        cwd=ROOT,
        env=env,
        check=True,
    )
    subprocess.run(
        [
            *fabric_command(offline, cli),
            "build",
            "--manifest-path",
            manifest,
            "--debug",
        ],
        cwd=ROOT,
        env=env,
        check=True,
    )
    jar = project / "test-only.jar"
    shutil.copyfile(ROOT / f"target/fabric/{package}-0.1.0-dev.jar", jar)
    classpath = (baseline / "worldedit-bukkit/test/compile.txt").read_text()
    classes = project / "classes"
    subprocess.run(
        [
            java / "bin/javac",
            "-proc:none",
            "-Xlint:all",
            "-Werror",
            "-cp",
            str(jar) + os.pathsep + classpath,
            "-d",
            classes,
            HERE / "bukkit/DinnerPermsResolver.java",
        ],
        check=True,
    )
    subprocess.run(
        [
            java / "bin/jar",
            "--update",
            "--file",
            jar,
            "-C",
            classes,
            "com/sk89q/wepif/DinnerPermsResolver.class",
        ],
        check=True,
    )
    return jar


def execute(args):
    original = baseline(args.baseline) if args.baseline else None
    source = checkout(args.source, args.offline)
    output = args.out.resolve()
    output.mkdir(parents=True, exist_ok=False)
    java = tool_home("java", args.offline, args.cli)
    scanner = java_tools(java, output)
    gradle = [
        source / "gradlew",
        "--console=plain",
        "--no-configuration-cache",
        "--no-daemon",
        "--continue",
        "-I",
        HERE / "upstream/capture.gradle",
        f"-PrfResults={output}",
    ]
    if args.offline:
        gradle.append("--offline")
    metadata = {"source": REVISION, "modules": {}}
    modules = dict.fromkeys(EXPECTED)
    if args.jar or args.stock or args.source_build:
        artifact, sha, version = stage(args, output)
        metadata.update(jar=sha, version=version)
        if args.source_build:
            metadata["source_distribution"] = REVISION
        modules = {"worldedit-core": artifact, "worldedit-fabric": artifact}
        gradle.append(f"-PrfJar={artifact}")
        if args.bukkit_from:
            fixture = bukkit_fixture(
                java, output, args.bukkit_from, args.offline, args.cli
            )
            metadata["bukkit_test_only"] = digest(fixture)
            modules["worldedit-bukkit"] = fixture
            gradle.append(f"-PrfBukkit={fixture}")
        gradle.extend(f":{mod}:test" for mod in modules)
    else:
        discovered = {
            f.parent.name
            for f in source.glob("worldedit-*/src")
            if (f / "test/java").is_dir()
        }
        if discovered != set(EXPECTED):
            raise ValueError(f"Unexpected tested modules: {discovered}")
        gradle.append("test")
    with (output / "gradle.log").open("w") as log:
        result = subprocess.run(
            gradle,
            env={**os.environ, "JAVA_HOME": str(java)},
            cwd=source,
            stdin=subprocess.DEVNULL,
            stdout=log,
            stderr=subprocess.STDOUT,
            check=False,
        )
    metadata["gradle_exit_code"] = result.returncode
    signatures = {}
    failed = bool(result.returncode)
    for module, artifact in modules.items():
        folder = output / module / "test"
        if not (folder / "compile.txt").is_file():
            summary = {"issues": ["missing test task output"], "counts": {}}
        else:
            subprocess.run(
                [
                    java / "bin/java",
                    "-cp",
                    scanner,
                    "TestTargets",
                    source / module / "src/test/java",
                    folder,
                ],
                check=True,
            )
            tests = source / module / "build/classes/java/test"
            summary, signatures[module] = inspect(module, folder, artifact, tests)
            key = input_key(module)
            metadata[key] = fingerprint(*inputs(source, folder, module, artifact))
            if original is not None and metadata[key] != original[key]:
                summary["issues"].append(
                    "test bytecode, resources or ordered dependencies differ from source"
                )
            if module == "worldedit-core":
                extra = platform_transform(java, folder, artifact, tests)
                metadata["platform_transform"] = extra
                print(
                    "BlockTransformExtentTest with upstream test platform",
                    extra["result"],
                )
                failed = failed or extra["result"] != "passed"
        summary["origin"] = "source" if artifact is None else artifact.name
        print(module, summary["origin"], summary["counts"], *summary["issues"])
        metadata["modules"][module] = summary
        failed = failed or bool(summary["issues"])
    for name, value in [("signatures", signatures), ("tests", metadata)]:
        (output / f"{name}.json").write_text(json.dumps(value, indent=2) + "\n")
    if failed:
        raise SystemExit(
            f"Test run incomplete or failing. See {output / 'tests.json'} and {output / 'gradle.log'}"
        )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    add_cli_option(parser)
    parser.add_argument(
        "--source",
        type=Path,
        default=CACHE / REVISION,
        help="Clean pinned Git checkout",
    )
    parser.add_argument("--out", type=Path, required=True, help="New results directory")
    choice = parser.add_mutually_exclusive_group()
    choice.add_argument(
        "--stock",
        nargs="?",
        const="download",
        metavar="REFERENCE_JAR",
        help="Replay on the released Fabric JAR",
    )
    choice.add_argument(
        "--build-reference",
        action="store_true",
        help="Package the pinned Fabric distribution without running tests",
    )
    choice.add_argument(
        "--source-build",
        type=Path,
        metavar="DIR",
        help="Use the local Fabric distribution produced by --build-reference",
    )
    choice.add_argument("--jar", type=Path, help="Replay on this candidate Fabric JAR")
    parser.add_argument(
        "--bukkit-from",
        type=Path,
        help="Add the separate Rust Bukkit test fixture using a prior source result directory",
    )
    parser.add_argument(
        "--baseline",
        type=Path,
        help="Verify each replay's test inputs against a complete source run",
    )
    parser.add_argument("--offline", action="store_true")
    args = parser.parse_args()
    if args.baseline and not (args.stock or args.jar or args.source_build):
        parser.error("--baseline requires --stock, --jar or --source-build")
    if args.bukkit_from and not args.jar:
        parser.error("--bukkit-from requires --jar")
    CACHE.mkdir(parents=True, exist_ok=True)
    if args.build_reference:
        java = tool_home("java", args.offline, args.cli)
        distribution.build(args.source, args.out, java, args.offline)
    else:
        execute(args)


if __name__ == "__main__":
    main()
