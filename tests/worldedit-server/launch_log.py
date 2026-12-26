"""Bound game output and cancel the isolated JVM if its launcher gets stuck."""

import subprocess
import tempfile
import threading
from pathlib import Path

LOG_LIMIT = 8 * 1024 * 1024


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


def run_game(command, *, game, cwd, env, log, timeout, lease=()):
    """Hold the lease until the launcher exits and save at most LOG_LIMIT bytes."""
    with (
        tempfile.TemporaryDirectory(prefix=".rf-watch-", dir=game) as root,
        log.open("wb") as stream,
        subprocess.Popen(
            [*command, f"-PtestWatch={Path(root).resolve()}"],
            cwd=cwd,
            env=env,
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
