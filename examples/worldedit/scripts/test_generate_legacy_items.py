# SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
# SPDX-License-Identifier: GPL-3.0-or-later
import json
import tempfile
import unittest
from pathlib import Path

from generate_legacy_items import SOURCE, distinct, generate, rows


class GenerationTests(unittest.TestCase):
    def test_conflicting_keys(self):
        with self.assertRaisesRegex(ValueError, "duplicate key"):
            json.loads('{"1:0":"minecraft:stone","1:0":"minecraft:air"}', object_pairs_hook=distinct)
        with self.assertRaisesRegex(ValueError, "duplicate legacy"):
            rows({"1:0": "minecraft:stone", "01:00": "minecraft:air"})

    def test_ranges_and_identifier_format(self):
        for key in ["-1:0", "4096:0", "1:16", "1:-1", "1", "1:0:0", "1:"]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                rows({key: "minecraft:stone"})
        with self.assertRaises(ValueError):
            rows({"1:0": "minecraft:stone\""})
        keys = rows({"4095:15": "minecraft:stick", "0:0": "minecraft:air"})
        self.assertEqual(keys, [(0, "minecraft:air"), (65535, "minecraft:stick")])

    def test_properties_only_for_block_states(self):
        state = "minecraft:oak_log[axis=x,waterlogged=false]"
        self.assertEqual(rows({"17:4": state}, blocks=True), [(276, state)])
        with self.assertRaises(ValueError):
            rows({"17:4": state})
        for value in ["[]", "[axis]", "[axis=]", "[axis=x,]", "[a=0]extra"]:
            with self.subTest(value=value), self.assertRaises(ValueError):
                rows({"17:4": "minecraft:oak_log" + value}, blocks=True)

    def test_source_digest(self):
        with tempfile.TemporaryDirectory() as directory:
            checkout = Path(directory)
            source = checkout / SOURCE
            source.parent.mkdir(parents=True)
            source.write_bytes(b'{"items":{}}')
            with self.assertRaisesRegex(ValueError, "expected"):
                generate(checkout)


if __name__ == "__main__":
    unittest.main()
