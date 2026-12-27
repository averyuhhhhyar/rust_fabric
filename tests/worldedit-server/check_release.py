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
KYORI = "kyori-text-api-3.0.4"
MAPPINGS = {
    "net.kyori.text": "com.sk89q.worldedit.util.formatting.text",
    "net.kyori.minecraft": "com.sk89q.worldedit.util.kyori",
}
# Sorted LF-separated class paths from the 83-class Text API, no final LF.
# Cargo Fabric checks the relocated bytecode itself when validating a launch.
KYORI_PATHS = "056170023fbd785305ba8a63e22dd9356a2ade2c3cca2884c84038e9dcdcc9a1"
SERIALIZER = "kyori-text-serializer-gson-3.0.4"
STYLE = (
    MAPPINGS["net.kyori.text"].replace(".", "/")
    + "/serializer/gson/StyleSerializer.class"
)
LINBUS = "lin-bus-0.2.0"
NOTICES = ROOT / "crates/cargo-fabric/src/bridge/relocated"
# Sorted LF-separated path:sha256 pairs, no final LF. Derived from the 113
# original LinBus classes and 83 + 6 relocated Kyori classes respectively.
LINBUS_DIGEST = "23fda44687833334770d885df6e7444c75d6ca46f6d578213a1d2f53d63a6d0d"
SERIALIZER_DIGEST = "aaf091694127b585896a0110e255cf1a5108ae341cda837203d670b8489a5f1d"
PLATFORM = "linux-x86_64"
NATIVE = f"natives/{PLATFORM}/libworldedit.so"
CHECKSUM = f"META-INF/rust-fabric/worldedit/{PLATFORM}.sha256"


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
    bundled = {
        n
        for n in names
        if n.startswith("org/enginehub/linbus/") and n.endswith(".class")
    }
    if bundled or "java-bundled" in settings:
        if settings.get("java-bundled") != [LINBUS]:
            raise ValueError("Unexpected LinBus selection")
        check_bytes(archive, bundled, LINBUS_DIGEST)
        resources[f"META-INF/licenses/{LINBUS}.txt"] = (
            NOTICES / "linbus/NOTICE.txt"
        ).read_bytes()

    selected = settings.get("java-relocated", [])
    if not selected and not classes:
        return bundled
    base = {"library": KYORI, "packages": MAPPINGS}
    if selected == [base | {"gson": "custom-style"}]:
        provided = settings.get("java-provided", [])
        if (
            STYLE not in classes
            or not isinstance(provided, list)
            or provided.count("gson") != 1
            or settings.get("java-sources") != "bridge"
        ):
            raise ValueError("Expected custom StyleSerializer and provided Gson")
        # The replacement must be generated from a local source like any other adapter.
        classes.remove(STYLE)
        check_bytes(archive, classes, SERIALIZER_DIGEST)
        resources[f"META-INF/licenses/{SERIALIZER}.txt"] = (
            NOTICES / f"{SERIALIZER}.txt"
        ).read_bytes()
    elif selected == [base]:
        owners = "\n".join(sorted(classes)).encode()
        if hashlib.sha256(owners).hexdigest() != KYORI_PATHS:
            raise ValueError("Unexpected Kyori class set")
    else:
        raise ValueError("Unexpected Kyori selection")
    resources[f"META-INF/licenses/{KYORI}.txt"] = (
        NOTICES / f"{KYORI}.txt"
    ).read_bytes()
    return classes | bundled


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
            verify(archive, report["generated_classes"], package)
    return digest


def verify(archive, generated, package):
    names = members(archive)
    resources = {
        name: (EXAMPLE / "resources" / name).read_bytes()
        for name in ("LICENSE.txt", "NOTICE.txt")
    }
    relocated = libraries(archive, names, package["metadata"]["fabric"], resources)
    classes = set()
    for owner in generated:
        if not re.fullmatch(
            r"(?:com\.sk89q|dev\.rustfabric\.(?:examples\.)?worldedit)(?:\.[\w$]+)+",
            owner,
        ):
            raise ValueError(f"Foreign generated class {owner}")
        classes.add(owner.replace(".", "/") + ".class")
    bridge = "dev/rustfabric/examples/worldedit/NativeBridge.class"
    if len(classes) != len(generated) or classes & relocated or bridge not in classes:
        raise ValueError("Inconsistent generated class ownership")

    bridge_sources = EXAMPLE / "bridge"
    adapters = {
        source.relative_to(bridge_sources).with_suffix("").as_posix()
        for source in (bridge_sources / "com/sk89q").rglob("*.java")
    }
    owners = {
        path.removesuffix(".class").split("$", 1)[0]
        for path in classes
        if path.startswith("com/sk89q/")
    }
    if owners != adapters or any(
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
        meta["id"] != "worldedit"
        or meta["version"] != package["version"]
        or meta["license"] != "GPL-3.0-or-later"
        or meta["license"] != package["license"]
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
