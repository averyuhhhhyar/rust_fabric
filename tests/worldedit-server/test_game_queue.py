"""Exercise optional scheduling without starting any game or reserving the real queue."""

import os
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import game_queue


class QueueTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        fake_file = self.root / "tests/worldedit-server/game_queue.py"
        file_patch = patch.object(game_queue, "__file__", str(fake_file))
        file_patch.start()
        self.addCleanup(file_patch.stop)
        environment = patch.dict(os.environ)
        environment.start()
        self.addCleanup(environment.stop)
        os.environ.pop("RF_MC_QUEUE", None)

    def test_ci_without_queue(self):
        with game_queue.reservation("control") as lease:
            self.assertEqual(lease, ())

    def test_configured_scheduler_takes_precedence_and_is_required(self):
        custom = self.root / "queue.py"
        os.environ["RF_MC_QUEUE"] = str(custom)
        with self.assertRaises(FileNotFoundError):
            game_queue.reservation("configured")
        custom.write_text(
            "from contextlib import nullcontext\n"
            "def reserve(label): return nullcontext(label)\n"
            "def acquire(label, kind): return nullcontext((label, kind))\n"
        )
        with game_queue.reservation("configured") as lease:
            self.assertEqual(lease, "configured")
        with game_queue.reservation("perf", benchmark=True) as lease:
            self.assertEqual(lease, ("perf", "bench"))

    @unittest.skipIf(os.name == "nt", "Creating Windows symlinks can require elevation")
    def test_dangling_local_links_fail_closed(self):
        tool = self.root / ".rf-dev"
        tool.symlink_to(self.root / "missing", target_is_directory=True)
        with self.assertRaisesRegex(FileNotFoundError, "RF_MC_QUEUE"):
            game_queue.reservation("stale checkout")
        tool.unlink()
        tool.mkdir()
        (tool / "mc_queue.py").symlink_to(self.root / "missing.py")
        with self.assertRaisesRegex(FileNotFoundError, "RF_MC_QUEUE"):
            game_queue.reservation("stale scheduler")

    def test_local_checkout_uses_the_shared_lane_and_releases_on_failure(self):
        local = self.root / ".rf-dev" / "mc_queue.py"
        local.parent.mkdir()
        local.write_text(
            "from contextlib import contextmanager\n"
            "from pathlib import Path\n"
            "@contextmanager\n"
            "def reserve(label):\n"
            "    try: yield ()\n"
            "    finally: Path(__file__).with_suffix('.done').write_text(label)\n"
        )
        with (
            self.assertRaisesRegex(ValueError, "test abort"),
            game_queue.reservation("client"),
        ):
            raise ValueError("test abort")
        self.assertEqual(local.with_suffix(".done").read_text(), "client")
