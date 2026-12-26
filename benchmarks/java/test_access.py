import unittest

from access import handles


def hook(function, name, descriptor):
    return {
        "action": "reflect", "function": function,
        "jvm": {"owner": "example.Bridge", "method": name, "descriptor": descriptor},
    }


class Handles(unittest.TestCase):
    def setUp(self):
        self.hooks = [
            hook("get_x", "rf0", "(Ljava/lang/Object;)I"),
            hook("set_x", "rf1", "(Ljava/lang/Object;I)V"),
            hook("get_x_double", "rf2", "(Ljava/lang/Object;)D"),
        ]

    def test_exact_signatures(self):
        result = handles({"hooks": [*self.hooks, hook("skip", "other", "()V")]})
        self.assertEqual(result, {"owner": "example.Bridge", "get": "rf0", "set": "rf1", "call": "rf2"})

    def test_rejects_incomplete_or_inconsistent_hooks(self):
        for hooks in (self.hooks[:-1], self.hooks + self.hooks):
            with self.assertRaises(ValueError):
                handles({"hooks": hooks})
        self.hooks[-1]["jvm"]["owner"] = "other"
        with self.assertRaisesRegex(ValueError, "Mismatched"):
            handles({"hooks": self.hooks})
        self.hooks[-1]["jvm"]["descriptor"] = "(Ljava/lang/Object;)I"
        with self.assertRaisesRegex(ValueError, "signature"):
            handles({"hooks": self.hooks})


if __name__ == "__main__":
    unittest.main()
