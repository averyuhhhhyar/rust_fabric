"""Exercise the real Cargo directory resolution without compiling the benchmark."""
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from build import control_target


class ControlTarget(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(tempfile.TemporaryDirectory())).resolve()
        (self.root / "Cargo.toml").write_text('[workspace]\nresolver = "3"\n')
        self.target = self.root / "target/inventory-control"
        self.enterContext(patch.dict(os.environ))
        for name in ("CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR", "CARGO_BUILD_BUILD_DIR"):
            os.environ.pop(name, None)

    def test_fresh_checkout_and_repeat(self):
        for _ in range(2):
            self.assertEqual(control_target(self.root), self.target)
            self.assertTrue(self.target.is_dir())

    def test_collisions_are_detected_before_writing(self):
        for name in ("CARGO_TARGET_DIR", "CARGO_BUILD_BUILD_DIR"):
            for value in (str(self.target), "target/inventory-control/debug"):
                with self.subTest(name=name, value=value), patch.dict(os.environ, {name: value}):
                    with self.assertRaisesRegex(ValueError, "collides"):
                        control_target(self.root)
                    self.assertFalse(self.target.exists())

    def test_workspace_cargo_config(self):
        config = self.root / ".cargo"
        config.mkdir()
        (config / "config.toml").write_text('[build]\ntarget-dir = "target/inventory-control"\n')
        with self.assertRaisesRegex(ValueError, "collides"):
            control_target(self.root)


    @unittest.skipUnless(os.name == "posix", "Requires directory symlinks")
    def test_control_must_not_alias_an_existing_workspace_target(self):
        self.target.parent.mkdir()
        self.target.symlink_to(self.target.parent, target_is_directory=True)
        with self.assertRaisesRegex(ValueError, "symlink"):
            control_target(self.root)
