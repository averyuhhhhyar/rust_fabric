import json
import os
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from upstream.core_inputs import baseline, fingerprint, inputs
from upstream.results import identities
from upstream.source import REVISION


class GradleInputs(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name).resolve()
        self.source = self.root / "source"
        build = self.source / "worldedit-fabric/build"
        self.tests = build / "classes/java/test"
        self.resources = build / "resources/test"
        self.main = build / "classes/java/main"
        self.tests.mkdir(parents=True)
        self.main.mkdir()
        (self.tests / "PermissionTest.class").write_bytes(b"original")
        self.game = (
            self.source / ".gradle/loom-cache/minecraftMaven/net/minecraft/game.jar"
        )
        self.game.parent.mkdir(parents=True)
        self.dependency = self.root / "junit.jar"
        self.artifact = self.root / "worldedit.jar"
        for jar in (self.game, self.dependency, self.artifact):
            jar.touch()
        self.original = self.capture(
            self.tests, self.resources, self.main, self.game, self.dependency
        )

    def capture(self, *paths, replay=False):
        (self.root / "runtime.txt").write_text(os.pathsep.join(map(str, paths)))
        return fingerprint(
            *inputs(
                self.source,
                self.root,
                "worldedit-fabric",
                self.artifact if replay else None,
            )
        )

    def test_loom_game_survives_missing_test_resources(self):
        actual = self.capture(
            self.tests,
            self.resources,
            self.artifact,
            self.game,
            self.dependency,
            replay=True,
        )
        self.assertEqual(actual, self.original)
        self.assertEqual(actual["testResources"], {})
        self.assertEqual(
            [name for name, _ in actual["dependencies"]], ["game.jar", "junit.jar"]
        )
        self.game.write_bytes(b"different game")
        self.assertNotEqual(
            self.capture(
                self.tests,
                self.resources,
                self.artifact,
                self.game,
                self.dependency,
                replay=True,
            ),
            self.original,
        )

    def test_artifact_cannot_shadow_tests_or_leak_project_classes(self):
        for paths in (
            [self.artifact, self.tests, self.resources, self.dependency],
            [self.tests, self.resources, self.artifact, self.main, self.dependency],
            [self.tests, self.resources, self.artifact, self.dependency, self.artifact],
            [self.tests, self.resources, self.artifact, "", self.dependency],
        ):
            with self.subTest(paths=paths), self.assertRaises(ValueError):
                self.capture(*paths, replay=True)

    def test_source_receipt_requires_complete_original_results(self):
        module = "worldedit-fabric"
        cases = [{"class": "C", "name": "permission()", "result": "passed"}]
        report = {
            "source": REVISION,
            "modules": {
                module: {
                    "origin": "source",
                    "issues": [],
                    "classes": ["Api"],
                    "cases": cases,
                    "declarations": [],
                }
            },
            "gradle_exit_code": 0,
            "platform_transform": {"result": "passed"},
            "fabricInputs": self.original,
        }

        def read():
            (self.root / "tests.json").write_text(json.dumps(report))
            return baseline(self.root)

        with (
            patch("upstream.core_inputs.EXPECTED", {module: (0, 1)}),
            patch("upstream.core_inputs.IDENTITIES", {module: identities([], cases)}),
        ):
            self.assertEqual(read()["fabricInputs"], self.original)
            cases[0]["result"] = "skipped"
            with self.assertRaisesRegex(ValueError, "Invalid source baseline"):
                read()
            cases[0]["result"] = "passed"
            del report["fabricInputs"]
            with self.assertRaisesRegex(ValueError, "record"):
                read()
            report["jar"] = "candidate"
            with self.assertRaisesRegex(ValueError, "complete"):
                read()
