#!/usr/bin/env python3
"""Build private paired cache inputs with the same bytes and compression in each JAR."""
import argparse
import json
from pathlib import Path
import random
import zipfile

import release
from run import sha256

CLASSES = ['dev/rustfabric/usage/NativeBridge.class', 'dev/rustfabric/usage/NativeBridge$Library.class']


def entry(name):
    info = zipfile.ZipInfo(name)
    info.compress_type = zipfile.ZIP_DEFLATED
    return info


def fixture(source, dest, mib):
    """Copy only the extractor and its host. These are intentionally not executable mods."""
    with zipfile.ZipFile(source) as original, zipfile.ZipFile(dest, "x") as jar:
        for name in CLASSES:
            jar.writestr(entry(name), original.read(name))
        with jar.open(entry("natives/benchmark/payload.bin"), "w") as out:
            rng = random.Random(93472)
            for _ in range(mib * 32):
                out.write(rng.randbytes(16384))
                out.write(bytes(16384))


def main():
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("--before", type=Path, required=True)
    args.add_argument("--after", type=Path, required=True)
    args.add_argument("--out", type=Path, required=True)
    args.add_argument("--mib", type=int, nargs="+", choices=[1, 4, 16, 64], default=[1, 4, 16])
    config = args.parse_args()
    config.out.mkdir(parents=True)
    sources = [config.before, config.after]
    packages = [release.check(path) for path in sources]
    release.require_same_native(*packages)
    with zipfile.ZipFile(config.before) as before, zipfile.ZipFile(config.after) as after:
        if before.read(CLASSES[1]) == after.read(CLASSES[1]):
            raise ValueError("The generated extractors are identical")
    metadata = {"packages": packages, "runs": {}}
    for size in config.mib:
        folder = config.out / f"{size}MiB"
        folder.mkdir()
        results = {}
        for name, src in zip(("before", "after"), sources, strict=True):
            target = folder / (name + ".jar")
            fixture(src, target, size)
            results[name] = {"sha256": sha256(target), "bytes": target.stat().st_size}
        metadata["runs"][size] = results
        print(folder)
    if [release.check(path) for path in sources] != packages:
        raise ValueError("Package changed while preparing inputs")
    (config.out / "inputs.json").write_text(json.dumps(metadata, indent=2) + "\n")


if __name__ == "__main__":
    main()
