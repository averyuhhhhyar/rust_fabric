"""Check coverage accounting independently of the game and stock JAR."""

import json
import tempfile
import unittest
from pathlib import Path

from compare import probe_coverage
from matrix import generate, handlers, plan


def command(name, *aliases, parts=()):
    return {
        "name": name,
        "aliases": aliases,
        "parts": parts,
        "permissions": ["worldedit.test"],
    }


def subcommands(*commands, required=True):
    return {"commands": commands, "required": required}


def flag(key, **metadata):
    return dict(flag=key, required=False, **metadata)


class Matrix(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.folder = Path(temp.name) / "matrix"
        self.catalog = Path(temp.name) / "catalog.json"

    def generate(self, *entries):
        self.catalog.write_text(json.dumps(entries))
        return generate(self.catalog, self.folder)

    def test_help_metadata_is_separate_from_the_matrix(self):
        self.catalog.write_text(json.dumps({"schema": 1, "commands": [command("set")]}))
        with self.assertRaisesRegex(TypeError, "without RUST_FABRIC_WE_HELP_METADATA"):
            generate(self.catalog, self.folder)

    def test_skip_only_the_deprecated_roots(self):
        stock = [
            command("/fast"),
            command("selwand", "/selwand"),
            command("floodfill", "flood"),
            command(
                "tool",
                parts=[subcommands(command("selwand"), command("floodfill", "flood"))],
            ),
            command("/perf"),
        ]
        data, scripts = plan(json.dumps(stock).encode())
        self.assertEqual(
            data["deprecated"],
            ["//fast", "//selwand", "/flood", "/floodfill", "/selwand"],
        )
        self.assertEqual((data["handlers"], data["paths"]), (3, 4))
        commands = scripts["alias"].decode().splitlines()
        self.assertIn("/tool flood stone 2", commands)
        self.assertIn("/tool selwand", commands)
        self.assertIn("//perf", commands)
        for path in data["deprecated"]:
            self.assertFalse(any(line.split(" ")[0] == path for line in commands))
        with self.assertRaisesRegex(ValueError, "Mixed supported"):
            plan(json.dumps([command("tree", "other")]).encode())

    def test_required_parent_and_optional_parent(self):
        brush = command(
            "brush",
            "br",
            parts=[
                subcommands(
                    command(
                        "apply",
                        "a",
                        parts=[subcommands(command("set", "s"))],
                    )
                )
            ],
        )
        edit = command(
            "worldedit", "we", parts=[subcommands(command("version"), required=False)]
        )
        result = self.generate(brush, edit)
        self.assertEqual((result["handlers"], result["paths"]), (3, 12))
        alias = result["suites"]["alias"]["cases"]
        guest = result["suites"]["guest"]["cases"]
        self.assertIn("/br a sphere 2 s stone", [case["input"] for case in alias])
        self.assertIn("/we", [case["input"] for case in alias])
        self.assertEqual(
            [c["input"] for c in guest], ["guest " + c["input"] for c in alias]
        )
        self.assertNotIn("//set stone", (self.folder / "guest.txt").read_text())

    def test_switch_values_and_no_upload(self):
        result = self.generate(
            command("/set", parts=[flag("m", argument="mask")]),
            command(
                "worldedit", parts=[subcommands(command("report", parts=[flag("p")]))]
            ),
            command("schematic", parts=[subcommands(command("share"))]),
        )
        flags = [c["input"] for c in result["suites"]["flag"]["cases"]]
        self.assertEqual(
            flags, ["//set -m stone glass", "complete /worldedit report -p"]
        )
        share = result["suites"]["alias"]["cases"][-1]
        self.assertEqual(
            share["input"], "/schematic share rf_missing.schem no_such_destination"
        )

    def test_scoped_probes_preserve_catalog_and_exclude_aliases(self):
        entries = [
            command("/set", "/s", parts=[flag("a")]),
            command("cs"),
            command(".s"),
            command("/regen", parts=[flag("b"), flag("c")]),
            command("/watchdog"),
            command("delchunks", parts=[flag("o")]),
            command(
                "schematic",
                "schem",
                parts=[subcommands(command("delete", "d"), command("share"))],
            ),
            command(
                "worldedit",
                "we",
                parts=[subcommands(command("report", parts=[flag("p")]))],
            ),
        ]
        source = json.dumps(entries).encode()
        self.catalog.write_bytes(source)
        self.assertEqual(plan(source), plan(source, scope="full"))
        matrix = generate(self.catalog, self.folder, scope="core-edits")
        self.assertEqual((self.folder / "catalog.json").read_bytes(), source)
        self.assertEqual(matrix["full"], {"handlers": 9, "paths": 15, "flags": 5})
        self.assertEqual((matrix["handlers"], matrix["paths"]), (1, 2))
        self.assertEqual(len(matrix["omitted"]), 8)
        expected, scripts = plan(json.dumps(entries[:1]).encode())
        self.assertEqual(matrix["suites"], expected["suites"])
        for suite, body in scripts.items():
            self.assertEqual((self.folder / f"{suite}.txt").read_bytes(), body)
        report = {"steps": 4, "mismatches": []}
        script = self.folder / "flag.txt"
        manifest = self.folder / "coverage.json"
        evidence = probe_coverage(report, manifest, script)
        self.assertEqual(evidence["scope"], "core-edits")
        self.assertEqual(evidence["full"]["flags"], 5)
        self.assertEqual(evidence["count"], 1)
        for change in (
            {"scope": "full"},
            {"omitted": []},
            {"full": {}},
            {"scope": "other"},
        ):
            with self.subTest(change=change), self.assertRaises(ValueError):
                manifest.write_text(json.dumps({**matrix, **change}))
                probe_coverage(report, manifest, script)

    def test_scoping_does_not_hide_duplicate_or_empty_catalogs(self):
        with self.assertRaisesRegex(ValueError, "No commands remain"):
            plan(json.dumps([command("cs")]).encode(), scope="core-edits")
        with self.assertRaisesRegex(ValueError, "Duplicate"):
            plan(
                json.dumps([command("cs"), command("foo", "cs")]).encode(),
                scope="core-edits",
            )

    def test_unhandled_or_duplicate_spelling_fails_closed(self):
        for part in [{"required": True}, flag("j", argument="unhandled")]:
            with (
                self.subTest(part=part),
                self.assertRaisesRegex(ValueError, "bounded example"),
            ):
                list(handlers([command("unknown", parts=[part])]))
        with self.assertRaisesRegex(ValueError, "Duplicate"):
            self.generate(command("foo", "bar"), command("bar"))

    def test_truncated_or_relabeled_switches_cannot_count_as_full_coverage(self):
        matrix = self.generate(
            command("/set", "/s", parts=[flag("a"), flag("m", argument="mask")])
        )
        report = {"steps": 5, "mismatches": []}
        script = self.folder / "flag.txt"
        file = self.folder / "coverage.json"
        suite = matrix["suites"]["flag"]
        self.assertEqual(probe_coverage(report, file, script)["count"], 2)
        first, second = suite["cases"]
        for cases in [
            [first],
            [first, dict(second, flag="-m dirt")],
            [first, dict(second, path="//s")],
        ]:
            suite.update(cases=cases, expected=len(cases))
            file.write_text(json.dumps(matrix))
            with (
                self.subTest(cases=cases),
                self.assertRaisesRegex(ValueError, "catalog"),
            ):
                probe_coverage(report, file, script)

    def test_setup_difference_only_excludes_its_own_handler(self):
        self.generate(command("/set", "/s"), command("/count"))
        report = {"steps": 9, "mismatches": [{"step": 1}]}
        probes = probe_coverage(
            report, self.folder / "coverage.json", self.folder / "alias.txt"
        )
        self.assertEqual(probes["matching"], 3)
        self.assertEqual(probes["matching_with_setup"], 1)
        self.assertEqual((probes["matching_handlers"], probes["handlers"]), (1, 2))
        self.assertEqual(
            [case["setup_matches"] for case in probes["cases"]], [False, False, True]
        )

    def test_guest_and_switches_do_not_count_absent_setups(self):
        self.generate(command("/set", "/s", parts=[flag("a")]), command("/count"))
        for suite, steps, total in [("guest", 3, 2), ("flag", 4, 1)]:
            with self.subTest(suite):
                probes = probe_coverage(
                    {"steps": steps, "mismatches": [{"step": steps}]},
                    self.folder / "coverage.json",
                    self.folder / f"{suite}.txt",
                )
                self.assertEqual(probes["handlers"], total)
                self.assertEqual(probes["matching_handlers"], total - 1)
                self.assertEqual(probes["matching_with_setup"], probes["count"] - 1)
                self.assertTrue(all(case["setup_matches"] for case in probes["cases"]))

    def test_setup_steps_are_not_probes(self):
        matrix = self.generate(command("/set", "/s"))
        report = {"steps": 5, "mismatches": [{"step": 1}, {"step": 5}]}
        script = self.folder / "alias.txt"
        file = self.folder / "coverage.json"
        probes = probe_coverage(report, file, script)
        self.assertEqual((probes["count"], probes["matching"]), (2, 1))
        self.assertEqual([case["step"] for case in probes["cases"]], [4, 5])
        first, second = matrix["suites"]["alias"]["cases"]
        for cases in [
            [first],
            [first, first],
            [first, dict(second, line=-1)],
            [first, dict(second, line=1)],
            [first, dict(second, input="//set stone")],
            [first, dict(second, command="other")],
        ]:
            matrix["suites"]["alias"]["cases"] = cases
            file.write_text(json.dumps(matrix))
            with self.subTest(cases=cases), self.assertRaises(ValueError):
                probe_coverage(report, file, script)
        script.write_text(script.read_text() + "//copy\n")
        with self.assertRaisesRegex(ValueError, "another script"):
            probe_coverage(report, file, script)
