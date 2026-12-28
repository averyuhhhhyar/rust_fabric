import unittest

from editor_version import _expected, assert_version


class VersionTests(unittest.TestCase):
    version = "7.4.7-beta.1+rustfabric"

    def setUp(self):
        self.messages = _expected(self.version)

    def test_version_and_header(self):
        assert_version(self.messages, self.version)
        self.assertEqual(self.messages[0]["text"], f"RustEdit version {self.version}")
        self.assertEqual(
            self.messages[2]["text"],
            "------------------ Platforms ------------------\n"
            f"* Fabric-Rust({self.version}, upstream target 7.4.7-beta-01+113916974)\n",
        )
        self.assertIn("WORLDEDIT_CUI: Fabric-Rust\n", self.messages[3]["text"])

    def test_stale_version(self):
        with self.assertRaises(ValueError):
            assert_version(self.messages, self.version + "-stale")

    def test_missing_or_out_of_order(self):
        for changed in [self.messages[:3], self.messages[::-1]]:
            with self.assertRaises(ValueError):
                assert_version(changed, self.version)

    def test_visible_text_and_spans_must_agree(self):
        self.messages[0]["text"] = f"WorldEdit version {self.version}"
        with self.assertRaises(ValueError):
            assert_version(self.messages, self.version)

    def test_formatting_and_actions(self):
        for message, span, key, value in [
            (0, 0, "color", "#FF55FF"),
            (0, 0, "bold", 1),
            (1, 1, "click_event", {"action": "run_command", "command": "/stop"}),
            (
                2,
                7,
                "hover_event",
                {"action": "show_text", "value": "rustfabric:worldedit"},
            ),
            (3, 0, "strikethrough", False),
        ]:
            with self.subTest(key=key):
                changed = _expected(self.version)
                changed[message]["spans"][span]["style"][key] = value
                with self.assertRaises(ValueError):
                    assert_version(changed, self.version)

    def test_unregistered_cui(self):
        capabilities = self.messages[3]
        capabilities["text"] = capabilities["text"].replace(
            "WORLDEDIT_CUI: Fabric-Rust", "WORLDEDIT_CUI: none"
        )
        capabilities["spans"][24]["text"] = "none"
        with self.assertRaises(ValueError):
            assert_version(self.messages, self.version)
