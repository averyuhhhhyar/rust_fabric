"""Exercise offline and ordinary fixture commands without running a build."""

import argparse
import io
import os
import runpy
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from run import HERE, ROOT, add_cli_option, main, tool_home, tools


class OfflineServer(unittest.TestCase):
    @unittest.skipUnless(sys.platform == "linux", "Linux server cache")
    def test_fresh_server_requires_cache_before_tool_lookup(self):
        for host in ("gametest", "dedicated"):
            argv = ["run.py", "--stock", "--host", host, "--offline", "--out", "unused"]
            with (
                self.subTest(host=host),
                patch("sys.argv", argv),
                patch("sys.stderr", new_callable=io.StringIO) as error,
                patch("run.tools") as lookup,
                self.assertRaises(SystemExit) as result,
            ):
                main()
            self.assertEqual(result.exception.code, 2)
            self.assertIn("--shared-server-cache", error.getvalue())
            lookup.assert_not_called()


class CargoEnvironment(unittest.TestCase):
    def test_offline_applies_to_cargo_and_the_cli_only_in_child_processes(self):
        bukkit = runpy.run_path(str(HERE / "upstream.py"))["bukkit_fixture"]
        parent = {
            "CARGO_NET_OFFLINE": "false",
            "RUSTUP_AUTO_INSTALL": "1",
            "PATH": "test",
        }
        for offline in (True, False):
            with (
                self.subTest(offline=offline),
                tempfile.TemporaryDirectory() as temp,
                patch.dict(os.environ, parent, clear=True),
                patch("subprocess.check_output", return_value=temp) as home,
                patch("subprocess.run") as build,
                patch("shutil.copyfile"),
            ):
                folder = Path(temp)
                classpath = folder / "worldedit-bukkit/test/compile.txt"
                classpath.parent.mkdir(parents=True)
                classpath.write_text("")
                tools(offline)
                bukkit(folder, folder, folder, offline)
                calls = home.call_args_list + [
                    c for c in build.call_args_list if c.args[0][0] == "cargo"
                ]
                commands = [c.args[0][1] for c in calls]
                self.assertEqual(commands, ["fabric", "fabric", "test", "fabric"])
                for i, call in enumerate(calls):
                    env = call.kwargs["env"]
                    self.assertEqual("--offline" in call.args[0], offline)
                    self.assertEqual(
                        env["CARGO_NET_OFFLINE"], "true" if offline else "false"
                    )
                    self.assertEqual(
                        env["RUSTUP_AUTO_INSTALL"], "0" if offline else "1"
                    )
                    self.assertEqual(env["PATH"], "test")
                    if i >= 2:
                        self.assertEqual(env["CARGO_TARGET_DIR"], str(ROOT / "target"))
                self.assertEqual(dict(os.environ), parent)

    def test_prebuilt_is_one_executable_and_java_does_not_request_gradle(self):
        parser = argparse.ArgumentParser()
        add_cli_option(parser)
        parser.add_argument("--offline", action="store_true")
        with tempfile.TemporaryDirectory() as temp:
            folder = Path(temp).resolve()
            cli = folder / "my cargo-fabric"
            cli.touch()
            cli.chmod(0o700)
            args = parser.parse_args(["--offline", "--cli", str(cli)])
            with patch("subprocess.check_output", return_value=str(folder)) as resolve:
                self.assertEqual(tool_home("java", args.offline, args.cli), folder)
            resolve.assert_called_once()
            command = resolve.call_args.args[0]
            self.assertEqual(
                command, [cli, "fabric", "--offline", "doctor", "--print", "java-home"]
            )
            self.assertEqual(
                resolve.call_args.kwargs["env"]["CARGO_NET_OFFLINE"], "true"
            )
            for invalid in ("relative", folder, folder / "missing"):
                with (
                    self.subTest(invalid=invalid),
                    patch("sys.stderr", new_callable=io.StringIO),
                    self.assertRaises(SystemExit),
                ):
                    parser.parse_args(["--cli", str(invalid)])
            with (
                patch("os.access", return_value=False),
                patch("sys.stderr", new_callable=io.StringIO),
                self.assertRaises(SystemExit),
            ):
                parser.parse_args(["--cli", str(cli)])
