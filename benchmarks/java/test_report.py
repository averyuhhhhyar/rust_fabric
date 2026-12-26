import math
import os
from pathlib import Path
import random
from statistics import median
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

from report import estimate, interval, per_fork, process
from run import IMPLICIT_OPTIONS, clean_env, input_digest


def row(i=0, name="a", **change):
    record = dict(schema=1, case="synthetic", variant=name, fork=i, batch=4, verify=-10,
                  batches=5, timed_ns=100, wall_ns=120, caller_bytes=800, process_cpu_ns=60,
                  gc_count=0, gc_ms=0, heap_bytes=1024, direct_bytes=256, first_ns=120,
                  samples_ns=[16, 17, 19, 20, 28])
    return record | change


class Reports(unittest.TestCase):
    def test_fractional_metrics_and_tail_units(self):
        data = per_fork(row())
        self.assertEqual(data["ns_op"], 5)
        self.assertEqual(data["wall_ns_op"], 6)
        self.assertEqual(data["bytes_op"], 40)
        self.assertEqual(data["p50_ns_batch"], 19)
        self.assertIsNone(data["p99_ns_batch"])

    def test_unavailable_is_not_zero(self):
        self.assertIsNone(per_fork(row(caller_bytes=-1))["bytes_op"])
        self.assertIsNone(estimate([None, 0]))
        self.assertEqual(estimate([0, 0])["mean"], 0)

    def test_different_probe_is_an_error(self):
        with self.assertRaisesRegex(ValueError, "first batch"):
            process([row(), row(name="b", verify=77)], 1)

    def test_missing_and_duplicate_forks_are_an_error(self):
        for data in ([], [row()], [row(), row()], [row(), row(1), row(2)]):
            with self.subTest(data=data), self.assertRaises(ValueError):
                process(data, 2)

    def test_pairs_follow_order_in_fork_zero(self):
        rows = [row(0), row(0, "b", timed_ns=110),
                row(1, "b", timed_ns=220), row(1, timed_ns=200)]
        results = process(rows, 2)
        measure = results[1]["metrics"]["ns_op"]
        self.assertTrue(math.isclose(measure["change_pct"]["median"], 10))
        self.assertEqual(measure["delta"]["n"], 2)
        self.assertNotIn("bootstrap95", measure["value"])

    def test_balance_requires_all_variant_positions(self):
        regular = [row(0), row(0, "b"), row(1, "b"), row(1)]
        process(regular, 2, balanced=True)
        for bad in (regular[:2], [*regular[:2], row(1), row(1, "b")]):
            with self.assertRaisesRegex(ValueError, "balance"):
                process(bad, len(bad) // 2, balanced=True)

    def test_baseline_is_the_first_trial_of_fork_zero(self):
        result = process([row(1, "b"), row(1), row(0), row(0, "b")], 2)
        self.assertEqual({case["baseline"] for case in result}, {"a"})

    def test_inputs_hash_both_directory_structure_and_content(self):
        with TemporaryDirectory() as temp:
            root = Path(temp)
            file = root / "Bridge.class"
            file.write_bytes(b"one")
            a = input_digest(root)
            file.write_bytes(b"two")
            b = input_digest(root)
            file.rename(root / "Other.class")
            self.assertEqual(len({a, b, input_digest(root)}), 3)

    def test_implicit_options_do_not_reach_benchmark_jvms(self):
        env = {key: "invalid" for key in IMPLICIT_OPTIONS}
        with patch.dict(os.environ, env, clear=True):
            os.environ["KEEP_ME"] = "ok"
            self.assertEqual(clean_env(), {"KEEP_ME": "ok"})

    def test_bootstrap_matches_naive_resampling(self):
        for n in (5, 6, 9, 12):
            values = sorted(x * x % 29 for x in range(n))
            rng = random.Random(0xFAB1C)
            means = sorted(median(rng.choices(values, k=n)) for _ in range(5000))
            self.assertEqual(interval(values), [means[124], means[4874]])


if __name__ == "__main__":
    unittest.main()
