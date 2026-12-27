"""Maintainers only. Verify or print Linux JDK pins from an existing archive.

Run with the cached tar.gz path. On a JDK upgrade, first update the trusted
archive pin in versions/26.4.1-tools.json, then use --print to derive the new
input manifest. Review changes before replacing the checked-in JSON.
"""
import argparse
import hashlib
import json
from pathlib import Path
import sys
import tarfile

VERSIONS = Path(__file__).resolve().parents[1] / "versions"
SELECTION = frozenset("""
bin/java bin/javac lib/modules lib/jvm.cfg lib/ct.sym lib/jrt-fs.jar
lib/server/libjvm.so lib/server/classes.jsa lib/server/classes_coh.jsa
lib/server/classes_nocoops.jsa lib/server/classes_nocoops_coh.jsa
lib/libjli.so lib/libjava.so lib/libjimage.so lib/libzip.so lib/libverify.so
lib/libnet.so lib/libnio.so lib/libmanagement.so lib/libmanagement_ext.so
""".split())


def derive(archive, pin):
    digests = {}
    with archive.open("rb") as raw:
        if hashlib.file_digest(raw, "sha256").hexdigest() != pin:
            raise ValueError("Cached JDK SHA-256 differs from the version manifest")
        raw.seek(0)
        with tarfile.open(fileobj=raw, mode="r:gz") as source:
            for entry in source:
                name = entry.name.partition("/")[2]
                if name not in SELECTION:
                    continue
                if name in digests or not entry.isreg():
                    raise ValueError(f"Duplicate or non-file JDK input {entry.name!r}")
                with source.extractfile(entry) as member:
                    digests[name] = hashlib.file_digest(member, "sha256").hexdigest()
    missing = SELECTION.difference(digests)
    if missing:
        raise ValueError(f"Missing JDK inputs {sorted(missing)!r}")
    return json.dumps({"archive": pin, "inputs": digests}, indent=2, sort_keys=True) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("--print", dest="emit", action="store_true")
    args = parser.parse_args()
    tools = json.loads((VERSIONS / "26.4.1-tools.json").read_text(encoding="utf-8"))
    _, pin = tools["jdk"]["linux-x86_64"]
    actual = derive(args.archive, pin)
    if args.emit:
        sys.stdout.write(actual)
    elif actual != (VERSIONS / "26.4.1-jdk-linux-x86_64.json").read_text(encoding="utf-8"):
        sys.exit("JDK input manifest differs from the verified archive")


if __name__ == "__main__":
    main()
