#!/usr/bin/env python3
"""Check real Fabric generation without rebuilding either supplied mod."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
from zipfile import ZipFile


INDEX = "META-INF/rustfabric/datagen.sha256"


def check(ok, message):
    if not ok:
        raise ValueError(message)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def expected_files(jar):
    with ZipFile(jar) as archive:
        names = archive.namelist()
        check(len(set(names)) == len(names), "duplicate archive member")
        result = {}
        for line in archive.read(INDEX).decode("ascii").splitlines():
            expected, name = line.split(" ", 1)
            check(name.startswith("data/") and name.endswith(".json"), name)
            check(name not in result and digest(archive.read(name)) == expected, name)
            result[name] = expected
        check(list(result) == sorted(result), "unsorted provider index")
        check("data/minecraft/tags/block/mineable/pickaxe.json" in result, "missing mining tag")
        check("data/rustfabric_lifecycle/dimension/quarry.json" in result, "missing dimension")
        check(not any("unreachable" in name for name in result), "unreachable data retained")
        return result


def check_conditions(pack):
    # The export must include both outcomes. RecipeTest checks Fabric's
    # runtime decisions for these resources during the actual game test.
    def conditions(path):
        file = pack / "data/rustfabric_lifecycle" / (path + ".json")
        return json.loads(file.read_bytes())["fabric:load_conditions"]

    for name, kind in [("make_tool", "fabric:and"), ("absent", "fabric:or")]:
        recipe = conditions("recipe/" + name)
        check(recipe == conditions("advancement/recipes/misc/" + name), "unlock drift")
        check(recipe[0]["condition"] == kind, "wrong condition for " + name)
    check(conditions("advancement/absent")[0]["condition"] == "fabric:or", "missing tag guard")
    check(conditions("loot_table/chests/relics")[0]["condition"] == "fabric:all_mods_loaded",
          "missing chest condition")
    check(conditions("loot_table/suppressed")[0]["condition"] == "fabric:not",
          "missing negative loot condition")


def exercise(args, target):
    env = dict(os.environ, CARGO_TARGET_DIR=str(target))
    cli = [str(args.cli.resolve(strict=True))]
    if args.offline:
        env["CARGO_NET_OFFLINE"] = "true"
        cli.append("--offline")
    output = target / "fabric/datagen"

    def run(package, jar):
        command = [*cli, "datagen", "-p", package, "--jar", str(jar.resolve(strict=True))]
        return subprocess.run(command, env=env, text=True, errors="replace",
                              stdout=subprocess.PIPE, stderr=subprocess.STDOUT)

    with ZipFile(args.hello) as archive:
        check(INDEX not in archive.namelist(), "unexpected HelloWorld data provider")
    omitted = run("hello-world", args.hello)
    check(omitted.returncode != 0 and "No Rust server data provider" in omitted.stdout
          and not output.exists(), omitted.stdout)
    expected = expected_files(args.lifecycle)

    def export():
        invocation = run("lifecycle-fixture", args.lifecycle)
        log = invocation.stdout
        check(invocation.returncode == 0 and "Running data generator for " in log, log)
        prefix = "Generated server data in "
        path, = [Path(line.removeprefix(prefix)) for line in log.splitlines()
                 if line.startswith(prefix)]
        check(path.parent == output / "lifecycle-fixture", "unexpected export directory")
        check(not path.is_symlink() and list(path.iterdir()) == [path / "data"], str(path))
        files = {}
        for entry in path.rglob("*"):
            check(not entry.is_symlink(), str(entry))
            if entry.is_file():
                files[entry.relative_to(path).as_posix()] = digest(entry.read_bytes())
        check(files == expected, "export differs from packaged Rust data")
        check_conditions(path)
        return path

    first = export()
    sentinel = first / "keep.txt"
    sentinel.write_bytes(b"previous export")
    second = export()
    check(first != second and sentinel.read_bytes() == b"previous export", "reused export")
    check(set(first.parent.iterdir()) == {first, second}, "leftover launch profile")
    print(f"Verified two isolated exports of {len(expected)} files and a missing provider")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--offline", action="store_true")
    parser.add_argument("cli", type=Path, help="cargo-fabric executable")
    parser.add_argument("hello", type=Path, help="HelloWorld JAR")
    parser.add_argument("lifecycle", type=Path, help="lifecycle fixture JAR")
    args = parser.parse_args()
    if not Path("tests/fixtures/lifecycle/Cargo.toml").is_file():
        parser.error("run from the framework workspace root")
    with tempfile.TemporaryDirectory(prefix="fabric-datagen-") as directory:
        exercise(args, Path(directory).resolve())


if __name__ == "__main__":
    main()
