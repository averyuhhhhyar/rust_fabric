import math
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace
from unittest.mock import patch

import jmh


class RegistryEvidence(unittest.TestCase):
    def test_each_fork_contributes_one_median(self):
        data = {"rawData": [[1, 2, 100], [30, 31, 32]]}
        self.assertEqual(jmh.trial(data, 2, 3)["median"], 16.5)

    def test_rejects_partial_and_invalid_results(self):
        for data in ([], [[1]], [[-1, 2]], [[math.inf, 2]], [[1, math.nan]], [[1, "NaN"]], [[True, False]]):
            with self.subTest(data=data), self.assertRaises(ValueError):
                jmh.trial({"rawData": data}, 1, 2)

    def test_allocation_and_configuration_guards(self):
        options = SimpleNamespace(scopes=False, profile="gc", forks=1, iterations=1, size="2048", access="hot",
                                  warmups=1, methods=["identity"])
        metric = {"scoreUnit": "ns/op", "rawData": [[3.0]]}
        row = {"benchmark": jmh.REGISTRY + ".identity", "params": {"size": "2048", "access": "hot"},
               "mode": "avgt", "forks": 1, "threads": 1, "warmupIterations": 1, "measurementIterations": 1, "primaryMetric": metric,
               "secondaryMetrics": {}}
        with TemporaryDirectory() as d:
            with self.assertRaisesRegex(ValueError, "allocation"):
                jmh.report([row], Path(d), options)
            row["secondaryMetrics"]["gc.alloc.rate.norm"] = dict(metric, scoreUnit="B/op")
            with self.assertRaisesRegex(ValueError, "Duplicate"):
                jmh.report([row, row], Path(d), options)
            with self.assertRaisesRegex(ValueError, "unexpected"):
                jmh.report([dict(row, forks=2)], Path(d), options)
            with self.assertRaisesRegex(ValueError, "Incomplete"):
                jmh.report([row], Path(d), SimpleNamespace(**(vars(options) | {"size": None})))
            options.methods.append("hash")
            with self.assertRaisesRegex(ValueError, "Incomplete"):
                jmh.report([row], Path(d), options)
            jmh.report([row, dict(row, benchmark=jmh.REGISTRY + ".hash")], Path(d), options)


class ScopeEvidence(unittest.TestCase):
    def options(self, *arguments):
        with patch("sys.argv", ["jmh.py", "--out", "ignored", "--scopes", *arguments]):
            return jmh.parse()

    def test_profiles_are_offline_and_distinct(self):
        self.assertTrue(self.options("--profile", "verify").offline)
        self.assertEqual(self.options().methods, ["prebound", "scoped"])
        for args in [("--size", "2048"), ("--methods", "identity"), ("--access", "hot"),
                     ("--profile", "jit"), ("--profile", "verify", "--size", "1"),
                     ("--profile", "footprint")]:
            with self.subTest(args=args), patch("sys.stderr"), self.assertRaises(SystemExit):
                self.options(*args)

    def test_scope_body_comes_from_production(self):
        server = (jmh.ROOT / "java/bridge/ServerBlocks.java.in").read_text()
        fixture = (jmh.HERE / "jmh/ScopeBench.java.in").read_text()
        code = jmh.scope_source(fixture, server)
        self.assertIn("MemorySegment.ofAddress(address).reinterpret(size, arena, null)", code)
        self.assertNotIn("net.minecraft", code)
        with self.assertRaises(ValueError):
            jmh.scope_source(fixture, server + server)

    def test_scope_grid_and_independent_diagnostics(self):
        opts = self.options("--size", "17", "--access", "points", "--methods", "scoped",
                            "--iterations", "1", "--forks", "1")
        metric = {"scoreUnit": "ns/op", "rawData": [[1.0]]}
        row = {"benchmark": jmh.SCOPES + ".scoped", "params": {"size": "17", "access": "points"},
               "mode": "avgt", "threads": 1, "forks": 1, "warmupIterations": opts.warmups,
               "measurementIterations": 1, "jvmArgs": ["--enable-native-access=ALL-UNNAMED"],
               "primaryMetric": metric, "secondaryMetrics": {}}
        with TemporaryDirectory() as tmp:
            out = Path(tmp)
            jmh.report([row], out, opts)
            self.assertIn("ns/window", (out / "summary.md").read_text())
            with self.assertRaisesRegex(ValueError, "flags"):
                jmh.report([dict(row, jvmArgs=[])], out, opts)
            with self.assertRaisesRegex(ValueError, "unexpected"):
                jmh.report([dict(row, params=dict(row["params"], extra="x"))], out, opts)
            row["secondaryMetrics"]["gc.alloc.rate.norm"] = dict(metric, scoreUnit="B/op")
            with self.assertRaisesRegex(ValueError, "profiler"):
                jmh.report([row], out, opts)
            opts.profile = "gc"
            jmh.report([row], out, opts)
            opts.profile = "jit"
            row["secondaryMetrics"].clear()
            row["jvmArgs"].append("-XX:+PrintCompilation")
            (out / "run.log").write_text("ScopeBench::prebound")
            with self.assertRaisesRegex(ValueError, "compilation"):
                jmh.report([row], out, opts)
            (out / "run.log").write_text("ScopeBench::scoped")
            jmh.report([row], out, opts)


if __name__ == "__main__":
    unittest.main()
