import unittest

from identity import require_identity


class IdentityReceipt(unittest.TestCase):
    def setUp(self):
        self.snapshot = {"inventory": True, "health": False}
        key = "filter.38.player.snapshot_1"
        self.entry = {"key": key, "snapshot": self.snapshot}
        self.package = {"selection": {"calls": ["field.item", key]}, "filters": {"38": [self.entry]}}

    def test_real_filter_shape(self):
        require_identity(self.package)

    def test_reject_missing_or_mixed_snapshot(self):
        for flags in (None, {}, {"inventory": False}, {"inventory": True, "health": True}):
            self.entry["snapshot"] = flags
            with self.subTest(flags=flags), self.assertRaises(ValueError):
                require_identity(self.package)

    def test_reject_unrelated_calls(self):
        for calls in (["field.item", "snapshot.Inventory"], ["field.item", "field.count", self.entry["key"]]):
            self.package["selection"]["calls"] = calls
            with self.subTest(calls=calls), self.assertRaises(ValueError):
                require_identity(self.package)

    def test_reject_multiple_filters(self):
        self.package["filters"]["38"].append(self.entry)
        with self.assertRaises(ValueError):
            require_identity(self.package)


if __name__ == "__main__":
    unittest.main()
