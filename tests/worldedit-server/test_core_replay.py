"""Fail closed on stale inputs, skipped tests, duplicated IDs and replacement cases."""

import copy
import hashlib
import json
import os
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest.mock import patch

import core_replay
from upstream.core_inputs import fingerprint, inputs, verify
from upstream.results import DISABLED


class CaseIdentity(unittest.TestCase):
    def setUp(self):
        owner, disabled = DISABLED
        self.expected = {"First": 2, owner: 1}
        self.reports = [
            {
                "suite": "First",
                "found": 2,
                "cases": [
                    {"id": "one", "name": "A", "state": "SUCCESSFUL"},
                    {"id": "two", "name": "A", "state": "SUCCESSFUL"},
                ],
                "failures": [],
            },
            {
                "suite": owner,
                "found": 1,
                "cases": [{"id": "three", "name": disabled, "state": "SKIPPED"}],
                "failures": [],
            },
        ]
        digest = self.summary()["identity"]
        fixture = patch.object(core_replay, "EXPECTED_TESTS", digest)
        fixture.start()
        self.addCleanup(fixture.stop)

    def summary(self):
        return core_replay.summarize(self.expected, self.reports)

    def test_identities_keep_multiplicity_and_ignore_worker_order(self):
        self.reports[0]["cases"].reverse()
        self.reports.reverse()
        self.assertEqual([], self.summary()["issues"])

    def test_duplicate_test_does_not_replace_a_missing_test(self):
        cases = self.reports[0]["cases"]
        cases[1] = copy.deepcopy(cases[0])
        with self.assertRaisesRegex(ValueError, "Duplicate test identifier"):
            self.summary()

    def test_stale_case_identity_fails_despite_matching_count(self):
        self.reports[0]["cases"][0]["id"] = "new"
        self.assertIn("IDs", self.summary()["issues"][0])

    def test_discovery_failure_is_separate_from_executed_cases(self):
        self.reports[0].update(found=0, cases=[], failures=[{"cause": "missing"}])
        result = self.summary()
        self.assertEqual({"SKIPPED": 1}, result["counts"])
        self.assertIn("First", result["issues"][0])

    def test_duplicate_or_missing_suite_reports(self):
        self.reports[1] = self.reports[0]
        with self.assertRaisesRegex(ValueError, "suite reports"):
            self.summary()
        self.reports.pop()
        with self.assertRaisesRegex(ValueError, "suite reports"):
            self.summary()

    def test_skipped_container_must_report_the_discovered_test(self):
        self.reports[1]["cases"].clear()
        result = self.summary()
        self.assertIn(DISABLED[0], result["issues"][0])
        self.assertNotIn("SKIPPED", result["counts"])

    def test_skip_is_tied_to_the_exact_disabled_case(self):
        self.reports[0]["cases"][0]["state"] = "SKIPPED"
        self.reports[1]["cases"][0]["state"] = "SUCCESSFUL"
        self.assertEqual(2, len(self.summary()["issues"]))


class InputIdentity(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        root = Path(work.name).resolve()
        self.source = root / "checkout"
        module = self.source / "worldedit-core/build"
        self.tests = module / "classes/java/test"
        self.original = module / "classes/java/main"
        self.resources = module / "resources/test"
        for path in self.tests, self.original, self.resources:
            path.mkdir(parents=True)
        self.dependency = root / "runtime.jar"
        self.dependency.touch()
        self.test = self.tests / "Check.class"
        self.resource = self.resources / "sample.gzip"
        self.test.write_bytes(b"test")
        self.resource.write_bytes(b"data")
        self.runtime = root / "runtime.txt"
        self.runtime.write_text(
            os.pathsep.join(
                map(str, (self.tests, self.original, self.dependency, self.resources))
            )
        )
        self.paths = inputs(self.source, root)
        self.expected = fingerprint(*self.paths)

    def test_original_main_classes_are_removed(self):
        self.assertEqual((self.tests, self.resources, [self.dependency]), self.paths)
        verify(self.paths, self.expected)

    def test_other_checkouts_or_external_class_directories_are_rejected(self):
        with self.assertRaisesRegex(ValueError, "different WorldEdit checkout"):
            inputs(self.source / "another", self.runtime.parent)
        self.runtime.write_text(
            self.runtime.read_text() + os.pathsep + str(self.runtime.parent)
        )
        with self.assertRaisesRegex(ValueError, "JAR dependencies"):
            inputs(self.source, self.runtime.parent)

    def test_modified_bytecode_resources_or_jars_fail(self):
        for path in self.test, self.resource, self.dependency:
            with self.subTest(path=path):
                original = path.read_bytes()
                path.write_bytes(original + b".")
                with self.assertRaisesRegex(ValueError, "changed"):
                    verify(self.paths, self.expected)
                path.write_bytes(original)
        (self.tests / "WorldEdit.class").touch()
        with self.assertRaisesRegex(ValueError, "changed"):
            verify(self.paths, self.expected)

    def test_classpath_order_matters(self):
        second = self.runtime.parent / "second.jar"
        second.touch()
        self.paths[2].append(second)
        expected = fingerprint(*self.paths)
        self.paths[2].reverse()
        with self.assertRaisesRegex(ValueError, "changed"):
            verify(self.paths, expected)

    def test_candidate_uses_only_test_engines_and_pinned_game(self):
        engine = self.dependency.with_name("junit-platform-engine-6.jar")
        engine.write_bytes(b"engine")
        game = self.dependency.with_name("game.jar")
        game.write_bytes(b"game")
        self.paths[2].append(engine)
        pristine = fingerprint(*self.paths)
        self.runtime.write_text(self.runtime.read_text() + os.pathsep + str(engine))
        self.dependency.unlink()
        record = pristine["dependencies"][1:]
        pin = hashlib.sha256(
            json.dumps(record, separators=(",", ":")).encode()
        ).hexdigest()

        def select():
            return core_replay.candidate_inputs(
                self.source, self.runtime.parent, pristine, None
            )

        with self.assertRaisesRegex(ValueError, "test engine"):
            select()
        with (
            patch.object(core_replay, "TEST_MODULES", pin),
            patch.object(core_replay, "game_classpath", return_value=[game]),
        ):
            paths, observed = select()
            self.assertEqual(paths[2], [engine, game])
            self.assertNotEqual(pristine, observed)
            verify(paths, observed)
            for jar in engine, game:
                old = jar.read_bytes()
                jar.write_bytes(b"other")
                with self.assertRaisesRegex(ValueError, "changed"):
                    verify(paths, observed)
                jar.write_bytes(old)
            with (
                patch.object(core_replay, "game_classpath", return_value=[engine]),
                self.assertRaisesRegex(ValueError, "Duplicate"),
            ):
                select()

    def test_candidate_manifest_cannot_extend_classpath(self):
        with zipfile.ZipFile(self.dependency, "w") as archive:
            archive.writestr("META-INF/MANIFEST.MF", b"Manifest-Version: 1.0\r\n\r\n")
        core_replay.require_isolated_manifest(self.dependency)
        with zipfile.ZipFile(self.dependency, "w") as archive:
            archive.writestr("META-INF/MANIFEST.MF", b"cLaSs-Path: extra.jar\n")
        with self.assertRaisesRegex(ValueError, "manifest"):
            core_replay.require_isolated_manifest(self.dependency)
