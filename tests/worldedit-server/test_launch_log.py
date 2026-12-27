"""Exercise bounded capture against child processes independent of Minecraft."""

import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from launch_log import run_game


class Capture(unittest.TestCase):
    def run_child(self, source, timeout=10):
        return run_game(
            [sys.executable, "-c", source],
            env=os.environ,
            game=self.log.parent,
            cwd=self.log.parent,
            log=self.log,
            timeout=timeout,
        )

    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.log = Path(temp.name) / "launch.log"

    @patch("launch_log.LOG_LIMIT", 16)
    def test_exact_size_and_exit_code(self):
        status = self.run_child(
            "import os; os.write(2, b'a' * 16); raise SystemExit(4)"
        )
        self.assertEqual(status, 4)
        self.assertEqual(self.log.read_bytes(), b"a" * 16)

    @patch("launch_log.LOG_LIMIT", 1024)
    def test_flood_fails_even_if_the_child_keeps_running(self):
        with self.assertRaisesRegex(ValueError, "exceeded 1024 bytes"):
            self.run_child("import os\nwhile True: os.write(1, b'b' * 8192)")
        self.assertEqual(self.log.read_bytes(), b"b" * 1024)

    def test_idle_launcher_times_out_without_output(self):
        with self.assertRaises(subprocess.TimeoutExpired):
            self.run_child("import time; time.sleep(60)", timeout=0.2)

    def test_zero_exit_requires_an_armed_guard(self):
        with self.assertRaisesRegex(ValueError, "never armed"):
            self.run_child("pass")

    def test_independent_watch_folders_are_removed(self):
        def path():
            self.assertEqual(
                self.run_child("""
from pathlib import Path
import sys
root = Path(sys.argv[-1].removeprefix("-PtestWatch="))
(root / "ready").touch()
print(root)
"""),
                0,
            )
            return Path(self.log.read_text().strip())

        first, second = path(), path()
        self.assertNotEqual(first, second)
        self.assertFalse(first.exists())
        self.assertFalse(second.exists())

    @patch("launch_log.LOG_LIMIT", 12)
    def test_overflow_signals_the_game_before_terminating_the_launcher(self):
        with self.assertRaisesRegex(ValueError, "exceeded 12 bytes"):
            self.run_child("""
from pathlib import Path
import os, sys, time
root = Path(sys.argv[-1].removeprefix("-PtestWatch="))
(root / "ready").touch()
os.write(1, b'x' * 13)
while not (root / "cancel").exists():
    time.sleep(0.01)
Path("ack").touch()
""")
        self.assertTrue((self.log.parent / "ack").exists())
        self.assertEqual(self.log.read_bytes(), b"x" * 12)

    @unittest.skipUnless(sys.platform == "linux", "Linux owner handoff")
    def test_one_attempt_even_after_staging_failed(self):
        root = self.log.parent / "game-life"
        root.mkdir(mode=0o700)
        marker = root / "1-2-0123456789abcdef01234567.lease"
        marker.touch(mode=0o600)
        with (
            patch.dict(os.environ, RF_GAME_LIFETIME=str(marker)),
            patch("subprocess.Popen", side_effect=OSError("test abort")) as spawn,
        ):
            with self.assertRaisesRegex(OSError, "test abort"):
                self.run_child("pass")
            self.assertNotIn("RF_GAME_LIFETIME", spawn.call_args.kwargs["env"])
            with self.assertRaisesRegex(ValueError, "Already used"):
                self.run_child("pass")
            spawn.assert_called_once()
        self.assertFalse(list(self.log.parent.glob(".rf-watch-*")))
        self.assertEqual(marker.stat().st_size, 0)

    @unittest.skipUnless(sys.platform == "linux", "Linux owner handoff")
    def test_stale_owner_and_symlinks_fail_before_spawn(self):
        root = self.log.parent / "game-life"
        root.mkdir(mode=0o700)
        link = root / "1-2-0123456789abcdef01234567.lease"
        target = root / "3-4-0123456789abcdef01234567.lease"
        target.touch(mode=0o600)
        link.symlink_to(target)
        with patch("subprocess.Popen") as spawn:
            with self.assertRaisesRegex(ValueError, "Stale"):
                run_game(
                    [],
                    game=self.log.parent,
                    cwd=self.log.parent,
                    env={"RF_GAME_LIFETIME": str(link)},
                    log=self.log,
                    timeout=1,
                )
            with (
                patch.dict(os.environ, RF_GAME_LIFETIME=str(link)),
                self.assertRaisesRegex(ValueError, "Invalid"),
            ):
                self.run_child("pass")
            spawn.assert_not_called()
        self.assertTrue(link.is_symlink())
        self.assertEqual(target.stat().st_size, 0)
