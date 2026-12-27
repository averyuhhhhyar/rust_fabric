"""Run cancellation and packet observer controls in disposable JVMs using the workspace's JDK."""

import argparse
import subprocess
import tempfile
from pathlib import Path

from run import HERE, tools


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
                HERE / "java/dev/rustfabric/worldedit/UpdateCapture.java",
                HERE / "guards/WatchChecks.java",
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
    parser.add_argument("--offline", action="store_true")
    check(tools(parser.parse_args().offline)[0])
