"""Check a trusted Linux WorldEdit release against this source checkout, offline."""

import argparse
import hashlib
import json
import re
import stat
import tomllib
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
EXAMPLE = ROOT / "examples/worldedit"
ADVENTURE = "adventure-api-5.2.0"
MAPPINGS = {"net.kyori.adventure": "dev.rustfabric.worldedit.adventure"}
NOTICES = ROOT / "crates/cargo-fabric/src/bridge/relocated"
# Sorted LF-separated path:sha256 pairs for the 353 relocated classes, no final LF.
ADVENTURE_DIGEST = "d24448ce5c19ee9ab483e7094272bcbd5093340f24dd001c1a8ae1702250ae52"
PLATFORM = "linux-x86_64"
NATIVE = f"natives/{PLATFORM}/librustedit.so"
CHECKSUM = f"META-INF/rust-fabric/rustedit/{PLATFORM}.sha256"


MIXINS = {
    "worldedit-watchdog.mixins.json": {
        "required": True,
        "package": "dev.rustfabric.worldedit.mixin",
        "compatibilityLevel": "JAVA_25",
        "server": ["TickTime"],
        "injectors": {"defaultRequire": 1},
    },
    "worldedit-command-sources.mixins.json": {
        "required": True,
        "package": "com.sk89q.worldedit.coremc.mixin",
        "compatibilityLevel": "JAVA_25",
        "mixins": ["AccessorCommandSourceStack", "CommandBlockSourceAccess"],
    },
}


def members(archive):
    names = set()
    for entry in archive.infolist():
        name = entry.filename
        kind = stat.S_IFMT(entry.external_attr >> 16)
        if (
            name in names
            or entry.orig_filename != name
            or kind not in (0, stat.S_IFREG)
            or "\\" in name
            or ":" in name
            or any(part in {"", ".", ".."} for part in name.split("/"))
        ):
            raise ValueError(f"Unexpected or repeated entry {name!r}")
        names.add(name)
    return names


def check_bytes(archive, classes, expected):
    entries = []
    for name in sorted(classes):
        with archive.open(name) as source:
            digest = hashlib.file_digest(source, "sha256").hexdigest()
        entries.append(f"{name}:{digest}")
    if hashlib.sha256("\n".join(entries).encode()).hexdigest() != expected:
        raise ValueError("Changed dependency class set or bytecode")


def libraries(archive, names, settings, resources):
    roots = tuple(package.replace(".", "/") + "/" for package in MAPPINGS.values())
    classes = {n for n in names if n.startswith(roots) and n.endswith(".class")}
    if "java-bundled" in settings:
        raise ValueError("Unexpected bundled dependencies")
    selected = settings.get("java-relocated", [])
    if not selected and not classes:
        return set()
    if selected != [{"library": ADVENTURE, "packages": MAPPINGS}]:
        raise ValueError("Unexpected Adventure selection")
    check_bytes(archive, classes, ADVENTURE_DIGEST)
    resources[f"META-INF/licenses/{ADVENTURE}.txt"] = (
        NOTICES / f"{ADVENTURE}.txt"
    ).read_bytes()
    return classes


def check(jar):
    package = tomllib.loads((EXAMPLE / "Cargo.toml").read_text())["package"]
    path = jar.with_suffix(".bindings.json")
    if any(p.is_symlink() or not p.is_file() for p in (path, jar)):
        raise ValueError("Expected a local JAR and adjacent build receipt")
    report = json.loads(path.read_text())
    build = report["compilation"]
    if (
        report["platforms"] != [PLATFORM]
        or build["profile"] != "release"
        or build["native_cpu"] is not False
    ):
        # TODO: Verify macOS and Windows resource names and loading on their hosts.
        raise ValueError("Expected a portable Linux x86-64 release")

    with jar.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
        if digest != report["jar_sha256"]:
            raise ValueError("Release does not match build receipt")
        stream.seek(0)
        with zipfile.ZipFile(stream) as archive:
            verify(
                archive, report["generated_classes"], package, report.get("hooks", [])
            )
    return digest


def verify(archive, generated, package, hooks):
    names = members(archive)
    resources = {
        name: (EXAMPLE / "resources" / name).read_bytes()
        for name in ("LICENSE.txt", "NOTICE.txt")
    }
    root = EXAMPLE / "resources"
    if package["metadata"]["fabric"].get("mixins") != list(MIXINS):
        raise ValueError("Unexpected WorldEdit mixin selection")
    for name, config in MIXINS.items():
        local = root / name
        if local.is_symlink() or not local.is_file():
            raise ValueError(f"Missing local mixin configuration {name}")
        resources[name] = local.read_bytes()
        if json.loads(resources[name]) != config:
            raise ValueError(f"Unexpected mixin configuration {name}")
        for owner in config.get("mixins", []) + config.get("server", []):
            if f"{config['package']}.{owner}" not in generated:
                raise ValueError(f"Missing mixin class {owner}")
    for path in root.rglob("*"):
        name = path.relative_to(root).as_posix()
        if path.is_symlink():
            raise ValueError("Unexpected resource link")
        if name in resources or path.is_dir():
            continue
        if not (
            name.startswith("com/sk89q/worldedit/")
            and path.suffix in {".properties", ".json"}
            and path.is_file()
        ):
            raise ValueError(f"Unsupported local resource {name}")
        resources[name] = path.read_bytes()
    relocated = libraries(archive, names, package["metadata"]["fabric"], resources)
    ids = [hook["id"] for hook in hooks if hook["action"] != "reflect"]
    if len(set(ids)) != len(ids) or any(
        not re.fullmatch(r"[0-9a-f]{24}", key) for key in ids
    ):
        raise ValueError("Invalid generated hook identity")
    wrappers = {"org.rustfabric.generated.H" + key for key in ids}
    if not wrappers.issubset(generated):
        raise ValueError("Missing generated hook class")
    classes = set()
    for owner in generated:
        if owner not in wrappers and not re.fullmatch(
            r"(?:com\.sk89q|org\.enginehub\.linbus|dev\.rustfabric\.(?:examples\.rustedit|worldedit))(?:\.[\w$]+)+",
            owner,
        ):
            raise ValueError(f"Foreign generated class {owner}")
        classes.add(owner.replace(".", "/") + ".class")
    bridge = "dev/rustfabric/examples/rustedit/NativeBridge.class"
    if len(classes) != len(generated) or classes & relocated or bridge not in classes:
        raise ValueError("Inconsistent generated class ownership")

    bridge_sources = EXAMPLE / "bridge"
    # Only source-backed ABI adapters may use the compatibility namespace.
    adapters = {
        source.relative_to(bridge_sources).with_suffix("").as_posix()
        for source in bridge_sources.rglob("*.java")
    }
    owners = {
        path.removesuffix(".class").split("$", 1)[0]
        for path in classes
        if path.startswith(("com/sk89q/", "org/enginehub/"))
    }
    if not owners <= adapters or any(
        f"{adapter}.class" not in classes for adapter in adapters
    ):
        raise ValueError("WorldEdit classes do not match the local adapter sources")

    resources["META-INF/MANIFEST.MF"] = b"Manifest-Version: 1.0\r\n\r\n"
    expected = (
        classes | relocated | resources.keys() | {NATIVE, CHECKSUM, "fabric.mod.json"}
    )
    if names != expected:
        raise ValueError(f"Unexpected or missing members: {sorted(names ^ expected)}")
    meta = json.loads(archive.read("fabric.mod.json"))
    if (
        meta["id"] != "rustedit"
        or meta.get("name") != "RustEdit"
        or meta.get("breaks") != {"worldedit": "*"}
        or meta.get("provides")
        or meta["version"] != package["version"]
        or meta["license"] != "GPL-3.0-or-later"
        or meta["license"] != package["license"]
        or meta.get("mixins") != list(MIXINS)
        or meta.get("jars")
    ):
        raise ValueError("Unexpected WorldEdit metadata")

    with archive.open(NATIVE) as native:
        resources[CHECKSUM] = hashlib.file_digest(native, "sha256").digest()
    for name, wanted in resources.items():
        if (
            archive.getinfo(name).file_size != len(wanted)
            or archive.read(name) != wanted
        ):
            raise ValueError(f"Resource mismatch: {name}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("jar", type=Path)
    print(check(parser.parse_args().jar))
