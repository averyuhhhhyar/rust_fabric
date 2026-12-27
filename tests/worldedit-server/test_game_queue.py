"""Exercise optional scheduling without starting any game or reserving the real queue."""

import io
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import game_queue
import run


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
        for key in (
            "RF_MC_QUEUE",
            "RF_GAME_LIFETIME",
            "RF_MC_KIND",
            "RF_RESERVATION",
            "RF_RESERVATION_KIND",
        ):
            os.environ.pop(key, None)

    def test_ci_without_queue(self):
        with game_queue.reservation("control", client=False) as lease:
            self.assertEqual(lease, ())

    def test_inherited_lease_cannot_fall_back_to_standalone_ci(self):
        with game_queue.reservation("standalone", client=True) as lease:
            self.assertEqual(lease, ())
        os.environ["RF_RESERVATION"] = "fixture"
        with self.assertRaisesRegex(ValueError, "Missing scheduler"):
            game_queue.reservation("nested", client=True)

    def test_configured_scheduler_takes_precedence_and_is_required(self):
        custom = self.root / "queue.py"
        os.environ["RF_MC_QUEUE"] = str(custom)
        with self.assertRaises(FileNotFoundError):
            game_queue.reservation("configured", client=False)
        custom.write_text(
            "from contextlib import nullcontext\n"
            "def reserve(label): return nullcontext(label)\n"
            "def acquire(label, kind): return nullcontext((label, kind))\n"
        )
        with game_queue.reservation("configured", client=False) as lease:
            self.assertEqual(lease, "configured")
        with game_queue.reservation("perf", client=False, benchmark=True) as lease:
            self.assertEqual(lease, ("perf", "bench"))

    @unittest.skipIf(os.name == "nt", "Creating Windows symlinks can require elevation")
    def test_dangling_local_links_fail_closed(self):
        tool = self.root / ".rf-dev"
        tool.symlink_to(self.root / "missing", target_is_directory=True)
        with self.assertRaisesRegex(FileNotFoundError, "RF_MC_QUEUE"):
            game_queue.reservation("stale checkout", client=False)
        tool.unlink()
        tool.mkdir()
        (tool / "mc_queue.py").symlink_to(self.root / "missing.py")
        with self.assertRaisesRegex(FileNotFoundError, "RF_MC_QUEUE"):
            game_queue.reservation("stale scheduler", client=False)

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
            game_queue.reservation("client", client=False),
        ):
            raise ValueError("test abort")
        self.assertEqual(local.with_suffix(".done").read_text(), "client")

    def test_server_only_lease_refuses_clients_before_loading_scheduler(self):
        os.environ["RF_MC_QUEUE"] = str(self.root / "never-opened.py")
        for key in ("RF_MC_KIND", "RF_RESERVATION_KIND"):
            with (
                self.subTest(key=key),
                patch.dict(os.environ, {key: "server"}),
                self.assertRaisesRegex(ValueError, "server"),
                game_queue.reservation("test", client=True),
            ):
                self.fail("admitted a client to a server reservation")

    def test_both_client_hosts_are_rejected_before_tool_resolution(self):
        os.environ["RF_RESERVATION_KIND"] = "server"
        for host in ("singleplayer", "multiplayer"):
            argv = ["run.py", "--host", host, "--stock", "--out", str(self.root / host)]
            if host == "multiplayer":
                argv.append("--eula-accepted")
            with (
                self.subTest(host=host),
                patch.object(sys, "argv", argv),
                patch.object(sys, "stderr", io.StringIO()) as error,
                patch.object(run, "tools", side_effect=AssertionError("tool lookup")),
                self.assertRaises(SystemExit) as stop,
            ):
                run.main()
            self.assertEqual(stop.exception.code, 2)
            self.assertIn("server-only", error.getvalue())
            self.assertFalse((self.root / host).exists())

    def test_legacy_queue_requires_a_guard_for_nested_launches(self):
        script = self.root / "queue.py"
        os.environ["RF_MC_QUEUE"] = str(script)
        script.write_text(
            "from contextlib import nullcontext\n"
            "def acquire(label, kind): return nullcontext((label, kind))\n"
        )
        with game_queue.reservation("old", client=True) as lease:
            self.assertEqual(lease, ("old", "client"))
        os.environ["RF_RESERVATION"] = "fixture"
        for client in (True, False):
            with (
                self.subTest(client=client),
                self.assertRaises(ValueError),
                game_queue.reservation("old", client=client),
            ):
                self.fail("admitted an unguarded nested launch")

    def test_guard_spans_the_launch_and_releases_on_failure(self):
        script = self.root / "queue.py"
        os.environ["RF_MC_QUEUE"] = str(script)
        script.write_text(
            "from contextlib import contextmanager\n"
            "from pathlib import Path\n"
            "root = Path(__file__).parent\n"
            "@contextmanager\n"
            "def reserve_launch(label, kind, *, benchmark=False):\n"
            "    assert kind == label and benchmark == (kind == 'client')\n"
            "    path = root / 'active'\n"
            "    path.touch(exist_ok=False)\n"
            "    try: yield (7, 8) if benchmark else (8,)\n"
            "    finally: path.unlink()\n"
        )
        with (
            self.assertRaisesRegex(ValueError, "test abort"),
            game_queue.reservation("client", client=True, benchmark=True) as lease,
        ):
            self.assertEqual(lease, (7, 8))
            with (
                self.assertRaises(FileExistsError),
                game_queue.reservation("server", client=False),
            ):
                self.fail("two overlapping launches")
            raise ValueError("test abort")
        with game_queue.reservation("server", client=False) as lease:
            self.assertEqual(lease, (8,))
        self.assertFalse((self.root / "active").exists())

    def test_every_launch_declares_its_host(self):
        with self.assertRaises(TypeError):
            game_queue.reservation("ambiguous", benchmark=True)
        with self.assertRaises(ValueError):
            game_queue.reservation("ambiguous", client=None, benchmark=True)

    def test_child_sees_only_the_active_reservation(self):
        script = self.root / "queue.py"
        os.environ["RF_MC_QUEUE"] = str(script)
        script.write_text(
            "from contextlib import contextmanager\n"
            "import os\n"
            "@contextmanager\n"
            "def reserve_launch(label, kind, benchmark=False):\n"
            "    os.environ.update(RF_RESERVATION='test', RF_RESERVATION_KIND='bench')\n"
            "    yield (2,)\n"
        )
        with game_queue.reservation("new", client=False, benchmark=True):
            env = game_queue.launch_env(self.root, client=False)
        self.assertEqual(env["RF_RESERVATION"], "test")
        self.assertEqual(env["RF_RESERVATION_KIND"], "bench")
        self.assertEqual(env["RF_MC_KIND"], "server")
        self.assertNotIn("RF_MC_KIND", os.environ)

    def test_lifetime_queues_must_provide_a_fresh_handoff(self):
        script = self.root / "queue.py"
        os.environ["RF_MC_QUEUE"] = str(script)
        script.write_text(
            "import os\n"
            "from contextlib import contextmanager\n"
            "GAME_LIFETIME = True\n"
            "@contextmanager\n"
            "def reserve_launch(label, kind, *, benchmark=False, lifetime=False):\n"
            "    assert lifetime and benchmark == (kind == 'client')\n"
            "    if label != 'missing': os.environ['RF_GAME_LIFETIME'] = 'issued'\n"
            "    try: yield (9,)\n"
            "    finally: os.environ.pop('RF_GAME_LIFETIME', None)\n"
        )
        with (
            self.assertRaisesRegex(ValueError, "did not issue"),
            game_queue.reservation("missing", client=False),
        ):
            self.fail("unexpected launch")
        for client in (True, False):
            with game_queue.reservation(
                "test", client=client, benchmark=client
            ) as lease:
                self.assertEqual(lease, (9,))
                env = game_queue.launch_env(self.root, client=client)
                self.assertEqual(env["RF_GAME_LIFETIME"], "issued")
                with self.assertRaisesRegex(ValueError, "Cannot reuse"):
                    game_queue.reservation("nested", client=client)
            self.assertNotIn("RF_GAME_LIFETIME", os.environ)
