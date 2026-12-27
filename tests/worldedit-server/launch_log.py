"""Bound game output and cancel the isolated JVM if its launcher gets stuck."""

import os
import re
import stat
import subprocess
import sys
import tempfile
import threading
from contextlib import contextmanager
from pathlib import Path

LOG_LIMIT = 8 * 1024 * 1024
_claim = threading.Lock()
_last_lifetime = None


def _cancel(child, watch):
    """The Gradle launcher and game may be in different process groups."""
    try:
        (watch / "cancel").touch()
        if (watch / "ready").is_file():
            # Allow the game's ordinary shutdown and its five-second failsafe.
            child.wait(timeout=7)
            return
    except (OSError, subprocess.TimeoutExpired):
        pass
    if child.poll() is None:
        child.terminate()
        try:
            child.wait(timeout=2)
        except subprocess.TimeoutExpired:
            child.kill()


@contextmanager
def watch_directory(game, env):
    global _last_lifetime
    owner = env.get("RF_GAME_LIFETIME")
    if owner != os.environ.get("RF_GAME_LIFETIME"):
        raise ValueError("Stale game launch environment")
    if owner is not None:
        # The scheduler admits one concrete launch at a time in this process.
        # Consume its unique nonce even when startup fails before a child exists.
        with _claim:
            if owner == _last_lifetime:
                raise ValueError("Already used game lifetime")
            _last_lifetime = owner
    prefix = ".rf-watch-owner-" if owner is not None else ".rf-watch-"
    with tempfile.TemporaryDirectory(prefix=prefix, dir=game) as root:
        directory = Path(root)
        if owner is not None:
            # TODO: The scheduler uses Linux process locks. Before enabling other
            # hosts, verify their native file identities, ACLs and lock semantics.
            path = Path(owner)
            if (
                sys.platform != "linux"
                or not path.is_absolute()
                or path.resolve(strict=True) != path
                or not re.fullmatch(
                    r"[1-9][0-9]*-[1-9][0-9]*-[0-9a-f]{24}\.lease", path.name
                )
                or path.parent.name != "game-life"
                or len(owner.encode("utf-8")) > 4096
            ):
                raise ValueError("Invalid game owner path")
            for p, mode in (
                (path.parent, stat.S_IFDIR | 0o700),
                (path, stat.S_IFREG | 0o600),
            ):
                info = p.lstat()
                if (
                    info.st_uid != os.geteuid()
                    or info.st_mode != mode
                    or (p == path and (info.st_nlink != 1 or info.st_size != 0))
                ):
                    raise ValueError("Untrusted game owner marker")
            # Do not open the actual owner file, even read-only. A close from
            # this process would discard its POSIX owner lock.
            marker = directory / "owner"
            with marker.open("xb") as stream:
                os.fchmod(stream.fileno(), 0o600)
                stream.write(owner.encode("utf-8"))
        yield directory


def run_game(command, *, game, cwd, env, log, timeout, lease=()):
    """Hold the lease until the launcher exits and save at most LOG_LIMIT bytes."""
    with (
        watch_directory(game, env) as root,
        log.open("wb") as stream,
        subprocess.Popen(
            [*command, f"-PtestWatch={Path(root).resolve()}"],
            cwd=cwd,
            env={k: v for k, v in env.items() if k != "RF_GAME_LIFETIME"},
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            pass_fds=lease or (),
        ) as child,
    ):
        watch = Path(root)
        expired = threading.Event()

        def stop():
            if child.poll() is None:
                expired.set()
                _cancel(child, watch)

        timer = threading.Timer(timeout, stop)
        timer.start()
        try:
            left = LOG_LIMIT
            while chunk := child.stdout.read1(min(left + 1, 65536)):
                if len(chunk) > left:
                    stream.write(chunk[:left])
                    raise ValueError(f"Game log exceeded {LOG_LIMIT} bytes. See {log}")
                stream.write(chunk)
                left -= len(chunk)
            status = child.wait()
        finally:
            timer.cancel()
            timer.join()
            if child.poll() is None:
                _cancel(child, watch)
        if expired.is_set():
            raise subprocess.TimeoutExpired(command, timeout)
        if not status and not (watch / "ready").is_file():
            raise ValueError("The game never armed the test launcher guard")
        return status
