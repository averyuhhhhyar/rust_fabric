"""Failure controls for the isolated upstream Fabric replay."""

import tempfile
import unittest
import zipfile
from pathlib import Path

from fabric_replay import SUITE, case_ids, check_optional_jars


class FabricReplayTest(unittest.TestCase):
    def test_case_identity(self):
        tests = []
        for method in (
            "escapesInvalidCharactersAndUnderscores",
            "escapesUtf8Bytes",
            "mapsStandardPermission",
            "normalizesCase",
            "preservesPathSeparators",
            "rejectsInvalidPermissionNodes",
        ):
            name = method + "()"
            tests.append(
                {
                    "name": name,
                    "state": "SUCCESSFUL",
                    "id": f"[engine:junit-jupiter]/[class:{SUITE}]/[method:{name}]",
                }
            )
        result = {"suite": SUITE, "found": 6, "cases": tests, "failures": []}
        self.assertEqual(case_ids(result), sorted(row["id"] for row in tests))
        for change in (
            {"suite": "AnotherTest"},
            {"found": 0},
            {"failures": ["Not executed"]},
            {"cases": tests[:-1]},
            {"cases": [*tests[:-1], tests[0]]},
        ):
            with self.assertRaises(ValueError):
                case_ids({**result, **change})
        for change in ({"id": tests[0]["id"]}, {"state": "ABORTED"}):
            updated = [*tests[:-1], {**tests[-1], **change}]
            with self.assertRaises(ValueError):
                case_ids({**result, "cases": updated})

    def test_original_manifest(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            artifact = root / "nested/worldedit.jar"
            artifact.parent.mkdir()
            names = [
                prefix + name + ".jar"
                for name in ("truezip", "truevfs", "js")
                for prefix in ("", "WorldEdit/", "../", "../WorldEdit/")
            ]
            for extra in (" other.jar", ""):
                with zipfile.ZipFile(artifact, "w") as jar:
                    jar.writestr(
                        "META-INF/MANIFEST.MF",
                        "Class-Path: " + " ".join(names) + extra + "\r\n",
                    )
                if extra:
                    with self.assertRaises(ValueError):
                        check_optional_jars(artifact)
                else:
                    check_optional_jars(artifact)
            (root / "js.jar").touch()
            with self.assertRaises(ValueError):
                check_optional_jars(artifact)
