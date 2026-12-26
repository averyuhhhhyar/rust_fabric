import math
from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest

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
        options = SimpleNamespace(profile="gc", forks=1, iterations=1, size="2048", access="hot",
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


if __name__ == "__main__":
    unittest.main()
