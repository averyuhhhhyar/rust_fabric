"""Run cancellation and packet observer controls in disposable JVMs using the workspace's JDK."""

import argparse
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from run import HERE, add_cli_option, tool_home


def check_lifetime(java, root, classes):
    """Linux-only proof of OS lock ownership, including independent class loaders."""
    import fcntl

    life = root / "game-life"
    life.mkdir(mode=0o700)
    nonce = life / ("1-1-" + "a" * 24 + ".lease")
    nonce.touch(mode=0o600)
    game = root / "lifetime"
    game.mkdir()
    watch = game / ".rf-watch-owner-test"
    watch.mkdir(mode=0o700)
    marker = watch / "owner"
    marker.write_bytes(str(nonce).encode("utf-8"))
    marker.chmod(0o600)
    cmd = [java / "bin/java", "-cp", classes, "dev.rustfabric.worldedit.LifetimeChecks"]
    lock = fcntl.LOCK_EX | fcntl.LOCK_NB
    with nonce.open("r+b") as owner:
        fd = owner.fileno()
        fcntl.lockf(fd, lock, 1)
        with subprocess.Popen(
            [*cmd, "duplicate", watch], cwd=game, stdin=subprocess.PIPE
        ) as child:
            try:
                deadline = time.monotonic() + 10
                while not (watch / "probed").exists():
                    if child.poll() is not None or time.monotonic() >= deadline:
                        raise ValueError("Missing class loader probe")
                    time.sleep(0.01)
                try:
                    fcntl.lockf(fd, lock, 1, 1)
                except BlockingIOError:
                    pass
                else:
                    raise ValueError("Second class loader dropped the JVM lock")
                child.communicate(b"x", timeout=5)
                if child.returncode:
                    raise ValueError("Duplicate loader control failed")
            finally:
                if child.poll() is None:
                    child.kill()
        # Automatic release by the game JVM, without touching the launcher's lock.
        fcntl.lockf(fd, lock, 1, 1)
    print("Passed cross-loader game lifetime guard")


def check(java):
    with tempfile.TemporaryDirectory() as temporary:
        root = Path(temporary)
        classes = root / "classes"
        subprocess.run(
            [
                java / "bin/javac",
                "-Xlint:all",
                "-Werror",
                "-d",
                classes,
                HERE / "java/dev/rustfabric/worldedit/GameWatch.java",
                HERE / "java/dev/rustfabric/worldedit/GameLifetime.java",
                HERE / "java/dev/rustfabric/worldedit/UpdateCapture.java",
                HERE / "guards/WatchChecks.java",
                HERE / "guards/LifetimeChecks.java",
                HERE / "guards/UpdateChecks.java",
            ],
            check=True,
        )
        subprocess.run(
            [
                java / "bin/java",
                "-cp",
                classes,
                "dev.rustfabric.worldedit.UpdateChecks",
            ],
            check=True,
            timeout=15,
        )
        print("Passed packet observer thread guard")
        if sys.platform == "linux":
            check_lifetime(java, root, classes)
        for mode in ("early", "foreign", "normal", "cancel", "blocked"):
            game = root / mode
            game.mkdir()
            watch = (root if mode == "foreign" else game) / ".rf-watch-test"
            watch.mkdir()
            result = subprocess.run(
                [
                    java / "bin/java",
                    "-cp",
                    classes,
                    "dev.rustfabric.worldedit.WatchChecks",
                    mode,
                    watch,
                ],
                cwd=game,
                timeout=15,
                check=False,
            )
            cancelled = mode in ("cancel", "blocked")
            if result.returncode != (124 if cancelled else 0):
                raise ValueError(f"{mode} guard returned {result.returncode}")
            if (watch / "ready").exists() != (mode not in ("early", "foreign")):
                raise ValueError(f"Wrong guard readiness for {mode}")
            if (watch / "shutdown").exists() != cancelled:
                raise ValueError(
                    f"Expected ordinary JVM shutdown before escalation for {mode}"
                )
            print(f"Passed guard control {mode}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    add_cli_option(parser)
    parser.add_argument("--offline", action="store_true")
    args = parser.parse_args()
    check(tool_home("java", args.offline, args.cli))
