"""Validate test inventory, discovery errors, and implementation provenance."""

import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest.mock import patch

from upstream.results import (
    EXPECTED,
    IDENTITIES,
    identities,
    inspect,
    inventory,
    origins,
    results,
)


class Replay(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.folder = Path(temp.name)
        self.tests = self.folder / "source/build/classes/java/test"
        self.jar = self.folder / "Rust port.jar"
        self.log = self.folder / "classes-11.log"
        self.xml = self.folder / "xml/TEST-case.xml"
        self.xml.parent.mkdir()
        self.targets = self.folder / "targets.tsv"

    def test_tests_are_distinct_from_symbol_references(self):
        self.targets.write_text(
            "a.Suite\tmethod\ttest\tTestFactory\n"
            "a.Suite\tmethod\ttype\tb.Factory\n"
            "a.Suite\tmethod\tmember\tb.Factory#run ()void\n"
            "a.Suite\tmethod\tmember\tb.Factory#run (int)int\n"
            "a.Suite\tmethod\ttype\tb.Other\n"
        )
        tests, targets = inventory(self.folder)
        self.assertEqual(
            tests, [{"class": "a.Suite", "method": "method", "kind": "TestFactory"}]
        )
        self.assertEqual(
            targets, {"b.Factory": ["run ()void", "run (int)int"], "b.Other": []}
        )

    def test_duplicate_names_keep_exact_multiplicity(self):
        one = {"class": "A", "method": "run", "kind": "TestFactory"}
        two = dict(one, method="alternate")
        alpha = {"class": "A", "name": "[1]"}
        beta = {"class": "A", "name": "[2]"}
        expected = identities([one, two], [alpha, beta, alpha])
        # Different parameterized methods can legitimately share a display name.
        self.assertEqual(identities([two, one], [alpha, alpha, beta]), expected)
        self.assertNotEqual(identities([one, one], [alpha, alpha, beta]), expected)
        self.assertNotEqual(identities([one, two], [beta, alpha, beta]), expected)
        self.assertNotEqual(
            identities([one, two], [alpha, beta, {**alpha, "class": "B"}]),
            expected,
        )

    def test_a_duplicate_cannot_replace_a_missing_case(self):
        self.targets.write_text("a.Suite\tmethod\ttest\tTestFactory\n")
        self.log.write_text(
            f"[info][class,load] com.sk89q.Edit source: {self.jar.as_uri()}"
        )
        xml = (
            '<testsuite><testcase classname="a.Suite" name="first"/>'
            '<testcase classname="a.Suite" name="second"/></testsuite>'
        )
        self.xml.write_text(xml)
        pinned = identities(inventory(self.folder)[0], results(self.folder)[0])
        with (
            patch.dict(EXPECTED, {"fixture": (1, 2)}),
            patch.dict(IDENTITIES, {"fixture": pinned}),
        ):
            baseline, _ = inspect("fixture", self.folder, self.jar, self.tests)
            self.assertEqual(baseline["issues"], [])
            self.xml.write_text(xml.replace("second", "first"))
            duplicate, _ = inspect("fixture", self.folder, self.jar, self.tests)
            self.assertEqual(duplicate["counts"], baseline["counts"])
            self.assertEqual(
                duplicate["issues"],
                ["declaration or case identities differ from pinned source"],
            )

    def test_discovery_failures_are_not_executed_cases(self):
        self.xml.write_text("""<testsuite>
            <testcase classname="Suite" name="success" time="1.25" />
            <testcase classname="Suite" name="ignored"><skipped/></testcase>
            <testcase classname="Suite" name="problem"><failure message="different"/></testcase>
            <testcase classname="executor" name="load"><error>failed to discover tests
             NoClassDefFoundError: com/sk89q/worldedit/WorldEdit
             ClassNotFoundException: com.sk89q.worldedit.WorldEdit</error></testcase>
        </testsuite>""")
        cases, discovery, missing = results(self.folder)
        self.assertEqual([c["result"] for c in cases], ["passed", "skipped", "failed"])
        self.assertEqual(cases[0]["seconds"], 1.25)
        self.assertEqual(discovery[0]["name"], "load")
        self.assertEqual(missing, ["com.sk89q.worldedit.WorldEdit"])

    def test_candidate_classes_cannot_be_shadowed_by_test_outputs(self):
        owners = [
            "org.rustfabric.generated.H000000000000000000000000",
            "org.enginehub.linbus.tree.LinCompoundTag",
            "dev.rustfabric.worldedit.adventure.text.Component",
            "com.sk89q.worldedit.EditSession",
        ]
        with zipfile.ZipFile(self.jar, "w") as jar:
            for owner in owners:
                jar.writestr(owner.replace(".", "/") + ".class", b"class")

        def load(name, path):
            self.log.write_text(f"[info][class,load] {name} source: {path.as_uri()}")
            return origins(self.folder, self.jar, [self.tests], candidate=True)

        self.assertEqual(load("com.sk89q.Test", self.tests), [])
        for owner in owners:
            load(owner, self.jar)
            for path in (self.tests, self.folder / "stock.jar"):
                with (
                    self.subTest(owner=owner, path=path),
                    self.assertRaisesRegex(ValueError, "unexpected"),
                ):
                    load(owner, path)
        for path in (self.jar, self.tests, self.folder / "stock.jar"):
            with self.assertRaisesRegex(ValueError, "Unexpected Piston"):
                load("org.enginehub.piston.CommandManager", path)
            self.assertEqual(origins(self.folder, self.jar, [self.tests]), [])
        for name in ("net.kyori.text.Component", "net.kyori.adventure.key.Key"):
            with self.assertRaisesRegex(ValueError, "Unrelocated"):
                load(name, self.tests)

    def test_other_test_directories_cannot_hide_implementation_classes(self):
        logs = [
            f"[info][class,load] com.sk89q.Test source: {self.tests.as_uri()}/",
            f"[info][class,load] com.sk89q.Edit source: {self.jar.as_uri()}",
        ]
        self.log.write_text("\n".join(logs))
        self.assertEqual(
            origins(self.folder, self.jar, [self.tests]), ["com.sk89q.Edit"]
        )
        for wrong in [
            self.folder / "stock.jar",
            self.folder / "other/build/classes/java/test",
        ]:
            self.log.write_text(
                "\n".join(
                    [
                        *logs,
                        f"[info][class,load] dev.rustfabric.Bridge source: {wrong.as_uri()}",
                    ]
                )
            )
            with (
                self.subTest(wrong=wrong),
                self.assertRaisesRegex(ValueError, "unexpected"),
            ):
                origins(self.folder, self.jar, [self.tests])

    def test_partial_and_skipped_suites_fail_even_if_gradle_succeeds(self):
        self.targets.write_text("a.Suite\tmethod\ttest\tTest\n")
        self.xml.write_text(
            '<testsuite><testcase classname="Suite" name="ignored"><skipped/></testcase></testsuite>'
        )
        summary, _ = inspect("worldedit-fabric", self.folder, self.jar, self.tests)
        self.assertEqual(summary["counts"], {"skipped": 1})
        self.assertIn("unexpected skipped tests", summary["issues"])
        self.assertIn("no implementation classes observed", summary["issues"])
        self.assertIn("test case count differs from pinned source", summary["issues"])
        self.assertIn("declaration count differs from pinned source", summary["issues"])
