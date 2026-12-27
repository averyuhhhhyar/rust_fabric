"""Check Gradle launch pins against the verified distribution before an upgrade."""

import argparse
import hashlib
import json
import stat
import sys
import zipfile
from pathlib import Path

VERSIONS = Path(__file__).resolve().parents[1] / "versions"


def selection(version):
    return {
        "bin/gradle",
        "bin/gradle.bat",
        f"lib/agents/gradle-instrumentation-agent-{version}.jar",
        f"lib/gradle-cli-{version}.jar",
        f"lib/gradle-daemon-main-{version}.jar",
        f"lib/gradle-gradle-cli-main-{version}.jar",
        f"lib/gradle-launcher-{version}.jar",
    }


def derive(archive, version, pin):
    digests = {}
    names = selection(version)
    root = f"gradle-{version}/"
    with archive.open("rb") as raw:
        if hashlib.file_digest(raw, "sha256").hexdigest() != pin:
            raise ValueError("Gradle ZIP SHA-256 differs from the version manifest")
        raw.seek(0)
        with zipfile.ZipFile(raw) as source:
            for entry in source.infolist():
                name = entry.filename.removeprefix(root)
                if name not in names:
                    continue
                mode = entry.external_attr >> 16
                if (
                    entry.filename != root + name
                    or name in digests
                    or entry.is_dir()
                    or not entry.file_size
                    or stat.S_IFMT(mode) not in (0, stat.S_IFREG)
                ):
                    raise ValueError(f"Invalid Gradle launch input {entry.filename!r}")
                with source.open(entry) as member:
                    digests[name] = hashlib.file_digest(member, "sha256").hexdigest()
    if missing := names.difference(digests):
        raise ValueError(f"Missing Gradle inputs {sorted(missing)!r}")
    return (
        json.dumps({"archive": pin, "inputs": digests}, indent=2, sort_keys=True) + "\n"
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("--print", dest="emit", action="store_true")
    args = parser.parse_args()
    tools = json.loads((VERSIONS / "26.4.1-tools.json").read_text(encoding="utf-8"))
    props = (VERSIONS / "26.4.1.properties").read_text(encoding="utf-8").splitlines()
    version = dict(row.split("=", 1) for row in props if "=" in row)["gradle"]
    actual = derive(args.archive, version, tools["gradle"][1])
    if args.emit:
        sys.stdout.write(actual)
    elif actual != (VERSIONS / "26.4.1-gradle.json").read_text(encoding="utf-8"):
        sys.exit("Gradle input manifest differs from the verified distribution")


if __name__ == "__main__":
    main()
