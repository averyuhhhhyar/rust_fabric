"""Acquire and validate the exact WorldEdit source used by all upstream replays."""

import subprocess
import tempfile
from pathlib import Path

REVISION = "1139169747ba8c7ff164a0e1d4dd6556788eef63"
SOURCE = "https://github.com/EngineHub/WorldEdit.git"


def checkout(path, offline):
    if not path.exists():
        if offline:
            raise ValueError("Supply a clean checkout with --source or run online once")
        path.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=path.parent) as working:
            directory = Path(working) / "WorldEdit"
            subprocess.run(["git", "init", "-q", directory], check=True)
            subprocess.run(
                ["git", "fetch", "--depth=1", SOURCE, REVISION],
                cwd=directory,
                check=True,
            )
            subprocess.run(
                ["git", "checkout", "--detach", REVISION], cwd=directory, check=True
            )
            directory.rename(path)
    revision = subprocess.check_output(
        ["git", "rev-parse", "HEAD"], cwd=path, text=True
    ).strip()
    changes = subprocess.check_output(["git", "status", "--porcelain"], cwd=path)
    if revision != REVISION or changes:
        raise ValueError(f"Expected a clean WorldEdit checkout at {REVISION}")
    return path.resolve()
