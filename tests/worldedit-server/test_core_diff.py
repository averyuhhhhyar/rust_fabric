import unittest

from core_diff import compare_cases


def suite(name, *cases):
    return {
        "suite": name,
        "cases": [
            {"id": key, "name": label, "state": state} for key, label, state in cases
        ],
    }


class CoreDelta(unittest.TestCase):
    def test_duplicate_display_names_and_missing_dynamic_cases(self):
        first = ("dynamic:1", "example", "SUCCESSFUL")
        second = ("dynamic:2", "example", "SUCCESSFUL")
        extra = ("dynamic:3", "example", "SUCCESSFUL")
        counts, rows = compare_cases(
            [suite("C", first, second)], [suite("C", extra, first)]
        )
        self.assertEqual(counts, {"matched": 1, "missing": 1, "unexpected": 1})
        self.assertEqual(rows[1]["id"], "dynamic:2")
        self.assertIsNone(rows[1]["observed"])
        self.assertIsNone(rows[2]["expected"])

    def test_discovery_failure_does_not_create_skips(self):
        reference = suite(
            "C", ("1", "disabled", "SKIPPED"), ("2", "property", "SUCCESSFUL")
        )
        candidate = suite("C")
        candidate["failures"] = [{"cause": "discovery"}]
        counts, rows = compare_cases([reference], [candidate])
        self.assertEqual(counts, {"missing": 2})
        self.assertEqual([row["observed"] for row in rows], [None, None])

    def test_rename_keeps_actual_failure_and_status_changes(self):
        stock = suite("C", ("1", "one", "SUCCESSFUL"), ("2", "two", "SKIPPED"))
        candidate = suite("C", ("2", "two", "ABORTED"), ("1", "changed", "FAILED"))
        counts, rows = compare_cases([stock], [candidate])
        self.assertEqual(counts, {"renamed": 1, "changed": 1})
        self.assertEqual(
            (rows[0]["observedName"], rows[0]["observed"]), ("changed", "FAILED")
        )
        self.assertEqual(rows[1]["observed"], "ABORTED")

    def test_order_independent_but_owner_sensitive(self):
        one = ("1", "test", "SUCCESSFUL")
        two = ("2", "test", "SUCCESSFUL")
        a, b = suite("A", one), suite("B", two)
        self.assertEqual(compare_cases([a, b], [b, a])[0], {"matched": 2})
        self.assertEqual(
            compare_cases([a, b], [suite("A", one, two), suite("B")])[0],
            {"matched": 1, "unexpected": 1, "missing": 1},
        )
