#!/usr/bin/env python3
"""Parse a local run.py --profile jit directory with the headless JITWatch core."""
import argparse
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
from contextlib import contextmanager
from pathlib import Path
from urllib.parse import urlsplit
from urllib.request import urlopen

import release
import run

# Upstream 1.7.0 is distributed only as shaded release JARs. Keep this separate
# from the Maven lock. Ordinary tooling does not need this diagnostic download.
VERSION = "1.7.0"
ORIGIN = f"https://github.com/chriswhocodes/jitwatch/releases/download/{VERSION}"
ASSETS = {
    "linux-x86_64": ("linux-x64", 46_894_446,
                     "557630da3d8c9b1904346fea34af031f472c7073e28e58b2caf4a38ab912606d"),
    "macos-aarch64": ("macos-aarch64", 38_981_383,
                      "ae19ba302a6efd0453b0b9ef5754126914d974d81e3a7b621e4904f7bf4ed796"),
    "windows-x86_64": ("win-x64", 39_615_608,
                       "32f40802a11f78afc94719ff53646a876aae8621f6b2f0e9f88408d3de11bb8a"),
}


def default_cache():
    configured = os.environ.get("RUST_FABRIC_HOME")
    cache = os.environ.get("XDG_CACHE_HOME")
    base = Path(cache) if cache else Path.home() / ".cache"
    root = Path(configured) if configured else base / "rust-fabric"
    return root / "diagnostics" / "jitwatch"


def asset(host):
    if host not in ASSETS:
        raise ValueError(f"No official JITWatch {VERSION} bundle for {host}. Use the JDK inlining log.")
    classifier, size, digest = ASSETS[host]
    return f"{ORIGIN}/jitwatch-ui-{VERSION}-shaded-{classifier}.jar", size, digest


def download(source, sink, size, digest):
    checksum = hashlib.sha256()
    remaining = size
    while remaining > 0:
        data = source.read(min(1024 * 1024, remaining))
        if not data:
            raise ValueError("Truncated JITWatch release")
        sink.write(data)
        checksum.update(data)
        remaining -= len(data)
    if source.read(1) or checksum.hexdigest() != digest:
        raise ValueError("JITWatch release size or SHA-256 mismatch")


@contextmanager
def download_lock(jar):
    # TODO: Linux flock releases the lock on process exit. Add tested equivalents
    # on Windows and macOS. Until then those hosts still publish atomically.
    if sys.platform != "linux":
        yield
        return
    import fcntl

    # Never unlink the lock. Existing waiters must share an inode with new callers.
    flags = os.O_CREAT | os.O_RDWR | os.O_NOFOLLOW
    with os.fdopen(os.open(jar.with_suffix(".lock"), flags, 0o600), "r+b") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        try:
            yield
        finally:
            fcntl.flock(lock, fcntl.LOCK_UN)


def verified(jar, size, digest):
    if jar.is_symlink():
        raise ValueError("Unexpected link in JITWatch cache")
    return jar.is_file() and jar.stat().st_size == size and run.sha256(jar) == digest


def acquire(root, host, offline):
    url, size, digest = asset(host)
    root.mkdir(parents=True, exist_ok=True)
    if root.is_symlink():
        raise ValueError("Use a private JITWatch cache")
    jar = root / (digest + ".jar")
    if verified(jar, size, digest):
        return jar
    if offline:
        raise ValueError("JITWatch release missing or corrupt. Prime the JITWatch cache online.")
    with download_lock(jar):
        if not verified(jar, size, digest):
            publish(jar, url, size, digest)
    return jar


def publish(jar, url, size, digest):
    with tempfile.TemporaryDirectory(dir=jar.parent, prefix="get-") as stage:
        tmp = Path(stage) / "bundle"
        with urlopen(url, timeout=60) as source, tmp.open("xb") as sink:
            final = urlsplit(source.geturl())
            if final.scheme != "https" or final.hostname not in {
                "github.com", "release-assets.githubusercontent.com", "objects.githubusercontent.com",
            }:
                raise ValueError("Unexpected JITWatch release origin")
            download(source, sink, size, digest)
        try:
            os.replace(tmp, jar)
        except OSError:
            if not verified(jar, size, digest):
                raise


def classpath(folder, receipt):
    # Match the JIT VM's types exactly. Only analyze logs and classes from a
    # trusted local run, since the parser resolves classes in a separate JVM.
    if receipt["mode"] != "jit" or not receipt["forks"]:
        raise ValueError("Expected a completed run.py --profile jit folder")
    classes = folder / "classes"
    if run.input_digest(classes) != receipt["classes_sha256"]:
        raise ValueError("Class directory changed since capture")
    entries = None
    for fork in receipt["forks"]:
        cmd = fork["command"]
        cp = cmd[cmd.index("-cp") + 1].split(os.pathsep)
        if Path(cp[0]).resolve() != classes:
            raise ValueError("Analyze the original run directory")
        if entries is not None and cp != entries:
            raise ValueError("Classpaths differ across forks")
        entries = cp
    for item in entries[1:]:
        if run.input_digest(Path(item)) != receipt["sources_and_jars"].get(item):
            raise ValueError(f"Classpath changed since capture: {item}")
    return entries


def parse_status(log, tsv):
    """Distinguish completed rows from a complete, warning-free HotSpot capture."""
    text = log.read_text()
    counts = re.search(r"^(\d+) completed compilations under .*, (\d+) parser warnings$", text,
                       re.MULTILINE)
    if not counts:
        raise ValueError(f"Missing JITWatch completion record in {log}")
    completed, warnings = map(int, counts.groups())
    if not completed or completed != len(tsv.read_text().splitlines()) - 1:
        raise ValueError(f"Unexpected JITWatch compilation count in {tsv}")
    return {"completed": completed, "warnings": warnings, "fragment": "<fragment>" in text,
            "log_sha256": run.sha256(log)}


def execute(command, cwd, log):
    with (cwd / log).open("w") as stream:
        subprocess.run(command, cwd=cwd, env=run.clean_env(), check=True,
                       stdout=stream, stderr=subprocess.STDOUT)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--offline", action="store_true")
    parser.add_argument("--run", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument("--cache", type=Path, default=default_cache(),
                        help="Reusable diagnostic JAR directory")
    parser.add_argument("--prefix", default="rustfabric.bench.")
    args = parser.parse_args()
    source = run.SOURCE / "JitAudit.java"
    folder = args.run.resolve(strict=True)
    receipt = json.loads((folder / "run.json").read_text())
    inputs = classpath(folder, receipt)
    jar = acquire(args.cache.absolute(), release.host(), args.offline)
    jdk = run.managed_bin(args.offline)
    dest = args.out.resolve()
    if any(os.pathsep in str(item) for item in (dest, jar)):
        parser.error("Use paths without classpath separators")
    dest.mkdir(parents=True)
    classes = dest / "classes"
    classes.mkdir()
    compile_cmd = [str(jdk / "javac"), "-proc:none", "-Xlint:all", "-Werror", "-d", str(classes),
                   "-cp", str(jar), str(source)]
    execute(compile_cmd, dest, "compile.log")
    cp = os.pathsep.join([str(classes), str(jar), *inputs])
    result = {
        "source": run.sha256(source), "bundle": run.sha256(jar),
        "url": asset(release.host())[0], "run": run.sha256(folder / "run.json"), "forks": [],
    }
    for index in range(len(receipt["forks"])):
        prefix = f"fork-{index}"
        xml = folder / f"{prefix}.xml"
        tsv = dest / f"{prefix}.tsv"
        command = [str(jdk / "java"), "-Djava.awt.headless=true", "-Xmx768m", "-cp", cp,
                   "rustfabric.bench.JitAudit", str(xml), str(tsv), args.prefix]
        execute(command, dest, f"{prefix}.log")
        status = parse_status(dest / f"{prefix}.log", tsv)
        if status["fragment"] or status["warnings"]:
            print(f"{prefix} has parser warnings or incomplete tasks. Review {prefix}.log.")
        result["forks"].append({"xml": run.sha256(xml), "tsv": run.sha256(tsv),
                                "command": command, "parser": status})
    (dest / "jitwatch.json").write_text(json.dumps(result, indent=2) + "\n")


if __name__ == "__main__":
    main()
