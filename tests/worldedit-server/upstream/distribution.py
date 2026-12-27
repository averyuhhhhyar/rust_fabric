"""Package the unmodified pinned upstream Fabric mod for game comparisons."""

import hashlib
import json
import os
import shutil
import subprocess
import zipfile

from upstream.source import REVISION, checkout

TASK = ":worldedit-fabric:shadowJar"
VERSION_PREFIX = "7.4.7-beta-01+"
ENTRY = "com.sk89q.worldedit.fabric.internal.FabricWorldEdit"
ARTIFACT = "worldedit-fabric.jar"
RECEIPT = "source.json"


def digest(path, algorithm="sha256"):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, algorithm).hexdigest()


def details(folder):
    jar = folder / ARTIFACT
    with zipfile.ZipFile(jar) as archive:
        metadata = json.loads(archive.read("fabric.mod.json"))
        required = {
            ENTRY.replace(".", "/") + ".class",
            "com/sk89q/worldedit/WorldEdit.class",
            "worldedit-coremc.mixins.json",
        }
        version = metadata["version"]
        commit = version.removeprefix(VERSION_PREFIX)
        names = archive.namelist()
        if (
            metadata["id"] != "worldedit"
            or not version.startswith(VERSION_PREFIX)
            or len(commit) < 7
            or not REVISION.startswith(commit)
            or metadata["entrypoints"]["main"] != [ENTRY]
            or not required.issubset(names)
            or not any(
                name.startswith("META-INF/jars/worldeditcui-protocol-fabric-")
                for name in names
            )
            or any(
                name.startswith(("META-INF/jarjar/", "dev/rustfabric/"))
                for name in names
            )
        ):
            raise ValueError("Expected the upstream WorldEdit Fabric distribution")
    log = (folder / "build.log").read_text(errors="replace").splitlines()
    if f"> Task {TASK}" not in log or not any(
        line.startswith("BUILD SUCCESSFUL") for line in log
    ):
        raise ValueError("Missing successful shadowJar task in the build log")
    return {
        "revision": REVISION,
        "task": TASK,
        "version": version,
        "jar": digest(jar, "sha512"),
        "log": digest(folder / "build.log"),
    }


def verify(folder):
    expected = details(folder)
    if json.loads((folder / RECEIPT).read_text()) != expected:
        raise ValueError("Source build receipt does not match this distribution")
    return expected


def build(source, out, java, offline):
    source = checkout(source, offline)
    if out.resolve().is_relative_to(source):
        raise ValueError("Keep build evidence outside the upstream checkout")
    out.mkdir(parents=True, exist_ok=False)
    command = [
        source / "gradlew",
        "--console=plain",
        "--no-daemon",
        "--no-configuration-cache",
        "--no-build-cache",
        "--rerun-tasks",
    ]
    if offline:
        command.append("--offline")
    command.append(TASK)
    with (out / "build.log").open("xb") as log:
        subprocess.run(
            command,
            cwd=source,
            env={**os.environ, "JAVA_HOME": str(java)},
            check=True,
            stdin=subprocess.DEVNULL,
            stdout=log,
            stderr=subprocess.STDOUT,
        )
    checkout(source, offline=True)
    jars = list((source / "worldedit-fabric/build/libs").glob("*-dist.jar"))
    if len(jars) != 1 or jars[0].is_symlink() or not jars[0].is_file():
        raise ValueError("Expected one Fabric shadowJar distribution")
    shutil.copyfile(jars[0], out / ARTIFACT)
    receipt = details(out)
    (out / RECEIPT).write_text(json.dumps(receipt, indent=2) + "\n")
    print("Built", receipt["version"], receipt["jar"])
