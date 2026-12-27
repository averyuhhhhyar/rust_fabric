import struct
import tempfile
import unittest
from pathlib import Path

import directions
from run import script_inputs


class DirectionTests(unittest.TestCase):
    def inputs(self, lines, **kwargs):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "commands.txt"
            path.write_text("\n".join(lines) + "\n", encoding="utf-8")
            return script_inputs(path, **kwargs)

    def test_real_command_scripts(self):
        for scope in directions.SCOPES:
            with self.subTest(scope=scope):
                lines = list(directions.script(scope))
                self.assertLess(len(lines), 1024)
                self.assertIn("//undo", self.inputs(lines))
                for index, line in enumerate(lines):
                    if line.startswith("complete "):
                        self.assertEqual(line[9:], lines[index + 1])
                    self.assertNotIn("click ", line)
        lines = list(directions.script("selection"))
        for suffix in ("e,", "e,,w", "e, s", '"e, s"', ""):
            self.assertIn("complete //shift 1 " + suffix, lines)
        self.assertIn("complete //shift 1", lines)

    def test_look_is_a_dedicated_operator_action(self):
        for prefix in ("console ", "other ", "guest ", "complete "):
            with self.assertRaises(ValueError):
                self.inputs(["[case]", prefix + directions.look(0, 0)])
        with self.assertRaises(ValueError):
            self.inputs(["[connected]", directions.look(0, 0)], connected=True)
        for text in ("NaN 0", "0 Infinity", "0", "10 0", "0 0 1", "361 0", "0 -91"):
            with self.assertRaises(ValueError):
                self.inputs(["[case]", "/fixture-look " + text])

    def test_angles_survive_float_roundtrip(self):
        for angle in (22.5, -22.5, 67.5, -67.5):
            bits = [
                struct.unpack(">I", struct.pack(">f", float(str(value))))[0]
                for value in directions.neighbors(angle)
            ]
            self.assertEqual(bits, [bits[1] - 1, bits[1], bits[1] + 1])
        commands = set(directions.script("pitch")) | set(directions.script("yaw"))
        self.assertEqual(
            directions.LOOKS,
            {line for line in commands if line.startswith("/fixture-look")},
        )

    def test_empty_or_unchanged_control_is_rejected(self):
        with self.assertRaisesRegex(ValueError, "Incomplete"):
            directions.verify_control([])
        lines = list(directions.script("console"))[1:7]
        rows = [
            {"group": directions.CONTROL, "input": line, "volume": {"sample": []}}
            for line in lines
        ]
        with self.assertRaisesRegex(ValueError, "south"):
            directions.verify_control(rows)
