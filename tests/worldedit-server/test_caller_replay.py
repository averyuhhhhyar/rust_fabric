"""Negative controls for the supplemental WorldEdit caller checks."""

import tempfile
import unittest
import zipfile
from pathlib import Path

from caller_replay import (
    ACTORS,
    BRIDGE,
    CHECKS,
    EXPORTS,
    FIRST_EXPORT,
    OBSERVATIONS,
    ORIGINS_ONLY,
    SUPPLEMENTAL,
    check_blocked,
    check_declarations,
    check_native_owners,
    check_output,
    check_runtime,
    selection,
    verify_manifest,
)


class Replay(unittest.TestCase):
    def test_explicit_supplemental_selection_preserves_the_default(self):
        other = selection(None, False)
        extra = selection(None, True)
        self.assertTrue(other)
        self.assertEqual(extra, SUPPLEMENTAL)
        self.assertTrue(set(extra).isdisjoint(other))
        self.assertEqual(set(CHECKS), set(extra).union(other))
        self.assertEqual(sum(OBSERVATIONS[name] for name in extra), 84)
        self.assertEqual(selection(["BuilderChecks"] * 2, False), ["BuilderChecks"])

    def test_supplemental_owners_must_each_be_observed(self):
        for name in SUPPLEMENTAL:
            owners = {*CHECKS[name], *ORIGINS_ONLY.get(name, ())}
            lines = ["result"] * OBSERVATIONS[name]
            for owner in owners:
                with (
                    self.subTest(name=name, owner=owner),
                    self.assertRaises(ValueError),
                ):
                    check_output(name, lines, owners - {owner}, windows=False)

    def test_candidate_runtime_is_direct_and_ordered(self):
        engine = ["junit-platform-launcher.jar", "test"]
        game = [["server.jar", "game"], ["gson.jar", "digest"]]
        stock = ["reference.jar", "stock"]
        compiler = ["error_prone_annotations-api.jar", "annotations"]
        dependencies = [engine, stock, compiler]
        expected = [engine, *game]
        check_runtime({"candidate_runtime": expected}, dependencies, game)
        for rows in (
            None,
            [engine],
            [*expected, stock],
            [*expected, compiler],
            expected[::-1],
        ):
            with (
                self.subTest(rows=rows),
                self.assertRaisesRegex(ValueError, "different runtime"),
            ):
                check_runtime({"candidate_runtime": rows}, dependencies, game)

    def test_missing_classes_or_changed_output_count_fail_each_check(self):
        self.assertEqual(set(CHECKS), set(OBSERVATIONS))
        for name, declared in CHECKS.items():
            loaded = [*declared, *ORIGINS_ONLY.get(name, ())]
            lines = ["result"] * OBSERVATIONS[name]
            check_output(name, lines, loaded, windows=False)
            for output, origins in (
                (lines[1:], loaded),
                (lines + lines, loaded),
                (lines, loaded[1:]),
                (lines, loaded[:-1]),
            ):
                with (
                    self.subTest(name=name),
                    self.assertRaisesRegex(ValueError, "Incomplete caller"),
                ):
                    check_output(name, output, origins, windows=False)

    def test_path_count_must_match_managed_jvm_host(self):
        name = "PathChecks"
        for windows, wanted in ((False, 14), (True, 17)):
            for count in (13, 14, 15, 16, 17, 18):
                with self.subTest(windows=windows, count=count):
                    lines = ["result"] * count
                    if count == wanted:
                        check_output(name, lines, CHECKS[name], windows=windows)
                    else:
                        with self.assertRaisesRegex(ValueError, "Incomplete caller"):
                            check_output(name, lines, CHECKS[name], windows=windows)

    def test_candidate_can_omit_manifest_or_classpath(self):
        with tempfile.TemporaryDirectory() as tmp:
            jar = Path(tmp) / "candidate.jar"
            for manifest in (None, "Manifest-Version: 1.0\n"):
                with zipfile.ZipFile(jar, "w") as archive:
                    if manifest:
                        archive.writestr("META-INF/MANIFEST.MF", manifest)
                verify_manifest(jar, stock=False)
                with self.assertRaisesRegex(ValueError, "Unexpected distribution"):
                    verify_manifest(jar, stock=True)
            with zipfile.ZipFile(jar, "w") as archive:
                archive.writestr("META-INF/MANIFEST.MF", "cLaSs-PaTh: extra\n .jar\n")
            with self.assertRaisesRegex(ValueError, "Unexpected distribution"):
                verify_manifest(jar, stock=False)

    def test_every_covered_owner_must_have_direct_declarations(self):
        name = "SideEffectsChecks"
        headers = {owner.replace(".", "/") + " class" for owner in CHECKS[name]}
        fewer = set(headers)
        fewer.pop()
        check_declarations(name, headers, headers | {"unrelated class"})
        for source, actual in ((fewer, fewer), (headers, fewer), (fewer, headers)):
            with (
                self.subTest(actual=actual),
                self.assertRaisesRegex(ValueError, "Public declarations"),
            ):
                check_declarations(name, source, actual)

    def test_ignored_path_warnings_are_limited_to_known_absent_entries(self):
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp) / "stock"
            directory.mkdir()
            jar = directory / "worldedit.jar"
            paths = [
                f"{prefix}{library}.jar"
                for library in ("truezip", "truevfs", "js")
                for prefix in ("", "WorldEdit/", "../", "../WorldEdit/")
            ]

            def write(entries):
                with zipfile.ZipFile(jar, "w") as archive:
                    archive.writestr(
                        "META-INF/MANIFEST.MF",
                        "Class-Path: " + " ".join(entries) + "\r\n",
                    )

            for stock in (True, False):
                write(paths + ["extra.jar"])
                with self.assertRaisesRegex(ValueError, "Unexpected distribution"):
                    verify_manifest(jar, stock=stock)
                write(paths)
                verify_manifest(jar, stock=stock)
            (directory.parent / "js.jar").touch()
            for stock in (True, False):
                with self.assertRaisesRegex(ValueError, "must be absent"):
                    verify_manifest(jar, stock=stock)

    def test_only_native_adapters_must_differ_from_stock(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            stock, candidate = root / "old.jar", root / "new.jar"
            for name, (export, adapter) in EXPORTS.items():
                with self.subTest(name=name):
                    owners = [*CHECKS[name], *ORIGINS_ONLY.get(name, ())]
                    (owner,) = [c for c in owners if c.endswith("." + adapter)]
                    member = owner.replace(".", "/") + ".class"
                    for jar, data in ((stock, b"stock"), (candidate, b"adapter")):
                        with zipfile.ZipFile(jar, "w") as archive:
                            archive.writestr(member, data)
                    required = [BRIDGE, "dev.rustfabric.worldedit." + export]
                    if name == "ToolChecks":
                        required.append("dev.rustfabric.worldedit.MiningPlan")
                        required.append("dev.rustfabric.worldedit.CycleChoice")
                        required.append("dev.rustfabric.worldedit.TreeWalk")
                    if name == "AssetChecks":
                        required.append("dev.rustfabric.worldedit.FileNames")
                        required.append("dev.rustfabric.worldedit.PlatformSelection")
                    if name == "EditSessionChecks":
                        required.append("dev.rustfabric.worldedit.EditGeometry")
                        required.append("dev.rustfabric.worldedit.BlockMapIndex")
                        required.append("dev.rustfabric.worldedit.GravityColumns")
                        required.append("dev.rustfabric.worldedit.EditPaths")
                        required.append("dev.rustfabric.worldedit.ShellProbe")
                        required.append("dev.rustfabric.worldedit.SoilLayers")
                        required.append("dev.rustfabric.worldedit.FloodTraversal")
                        required.append("dev.rustfabric.worldedit.WeatherColumns")
                        required.append("dev.rustfabric.worldedit.MorphPlan")
                        required.append("dev.rustfabric.worldedit.Expressions")
                        required.append("dev.rustfabric.worldedit.FormulaSpace")
                        required.append("dev.rustfabric.worldedit.LegacyKeys")
                        required.append("dev.rustfabric.worldedit.GenerationRows")
                        required.append("dev.rustfabric.worldedit.GardenRows")
                        required.append("dev.rustfabric.worldedit.PatternSampling")
                        required.append("dev.rustfabric.worldedit.RegionResize")
                        required.append("dev.rustfabric.worldedit.ShapePages")
                        required.append("dev.rustfabric.worldedit.PlacementOrder")
                        required.append("dev.rustfabric.worldedit.VectorSort")
                    if name == "PatternChecks":
                        required.append("dev.rustfabric.worldedit.PatternTokens")
                    if name == "ItemParserChecks":
                        required.append("dev.rustfabric.worldedit.NbtText")
                        required.append("dev.rustfabric.worldedit.LegacyKeys")
                    if name == "EventBusChecks":
                        required.append("dev.rustfabric.worldedit.SuggestionRanges")
                    if name in ("RoundChecks", "ConvexChecks"):
                        required.append("dev.rustfabric.worldedit.RegionGeometry")
                    if name in FIRST_EXPORT:
                        required.append(
                            "dev.rustfabric.worldedit." + FIRST_EXPORT[name]
                        )
                    pair = {"stock": {"loaded": []}, "candidate": {"loaded": required}}
                    self.assertEqual(
                        check_native_owners(name, pair, stock, candidate), export
                    )
                    with self.assertRaisesRegex(ValueError, "retained the stock"):
                        check_native_owners(name, pair, stock, stock)
                    # Each native class must originate only from the candidate,
                    # including any earlier export on the same execution path.
                    for index, owner in enumerate(required):
                        missing = required[:index] + required[index + 1 :]
                        for original, actual in (([owner], required), ([], missing)):
                            pair = {
                                "stock": {"loaded": original},
                                "candidate": {"loaded": actual},
                            }
                            with self.assertRaisesRegex(ValueError, "candidate-only"):
                                check_native_owners(name, pair, stock, candidate)

    def test_platform_callbacks_require_their_actual_first_export(self):
        for name in ACTORS:
            marker = Path("blocked") / "rustedit"
            wrapper = name in ("LifecycleChecks", "ToolChecks")
            prefix = "Caused by: " if wrapper else 'Exception in thread "main" '
            export = FIRST_EXPORT.get(name, EXPORTS[name][0])
            lines = [
                prefix + "java.lang.LinkageError: Cannot load rustedit for test",
                f"\tat {BRIDGE}.load(Unknown Source)",
                f"\tat dev.rustfabric.worldedit.{export}.invoke(Unknown Source)",
                f"\tat dev.rustfabric.worldedit.replay.{name}.main(Unknown Source)",
                f"Caused by: java.nio.file.FileAlreadyExistsException: {marker}",
                f"\tat {BRIDGE}$Library.extract(Unknown Source)",
            ]
            output = "\n".join(lines)
            check_blocked(name, 1, output, marker)
            for missing in lines:
                with (
                    self.subTest(name=name, missing=missing),
                    self.assertRaises(ValueError),
                ):
                    check_blocked(name, 1, output.replace(missing, ""), marker)

    def test_blocked_native_proof_rejects_success_and_unrelated_failures(self):
        name = "StringChecks"
        marker = Path("cache with space") / "rustedit"
        lines = [
            'Exception in thread "main" java.lang.LinkageError: Cannot load rustedit for linux-x86_64',
            f"\tat {BRIDGE}.load(Unknown Source)",
            "\tat dev.rustfabric.worldedit.Strings.distance(Unknown Source)",
            f"\tat dev.rustfabric.worldedit.replay.{name}.main(Unknown Source)",
            f"Caused by: java.nio.file.FileAlreadyExistsException: {marker}",
            f"\tat {BRIDGE}$Library.extract(Unknown Source)",
        ]
        text = "\n".join(lines)
        self.assertEqual(BRIDGE, "dev.rustfabric.examples.rustedit.NativeBridge")
        check_blocked(name, 1, text, marker)
        for stale in ("load rustedit", BRIDGE, str(marker)):
            with self.subTest(stale=stale), self.assertRaises(ValueError):
                old = stale.replace("rustedit", "worldedit")
                check_blocked(name, 1, text.replace(stale, old), marker)
        with self.assertRaisesRegex(ValueError, "native cache rejection"):
            check_blocked(name, 0, text, marker)
        for missing in lines:
            with (
                self.subTest(line=missing),
                self.assertRaisesRegex(ValueError, "native cache rejection"),
            ):
                check_blocked(name, 1, text.replace(missing, ""), marker)
