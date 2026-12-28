"""Keep diagnostic origins visible even when both servers report the same error."""

import unittest
from copy import deepcopy

from compare import compare
from run import HERE, script_inputs
from test_compare import observation


class DiagnosticHovers(unittest.TestCase):
    def test_script_pairs_invalid_commands_with_valid_controls(self):
        commands = script_inputs(HERE / "diagnostics.txt")
        for good, bad in [
            ("//count $plains", "//count $PLAINS"),
            ("//count %100", "//count %101"),
            ("//count %0", "//count %-1"),
            ("//count =1", "//count ="),
        ]:
            with self.subTest(command=bad):
                self.assertEqual(commands.count(bad), 1)
                self.assertEqual(commands[commands.index(bad) - 1], good)

        moves = [i for i, cmd in enumerate(commands) if cmd == "//move -b 1 east"]
        self.assertEqual(len(moves), 2)
        for i, shape in zip(moves, ("ellipsoid", "convex"), strict=True):
            with self.subTest(shape=shape):
                self.assertIn(f"//sel {shape}", commands[i - 6 : i])
                self.assertEqual(commands[i - 1], "//count stone")
                self.assertEqual(
                    commands[i + 1 : i + 5],
                    ["//count stone", "//move 1 east", "//undo", "//count stone"],
                )

    def test_hover_payload_and_state_changes_are_both_reported(self):
        left = observation()
        left["input"] = "//count %101"
        error = "java.lang.IllegalArgumentException: density must be <= 1"
        trace = error + "\n\tat example.Filter.check(Filter.java:9)"
        origin = "RustEdit at spatial.rs:12:8"
        left["messages"] = [
            {
                "text": error,
                "overlay": False,
                "spans": [
                    {
                        "text": error,
                        "style": {
                            "hover_event": {"action": "show_text", "value": trace}
                        },
                    }
                ],
            }
        ]
        right = deepcopy(left)
        style = right["messages"][0]["spans"][0]["style"]
        self.assertEqual(compare([left], [right])["matching"], 1)
        style["hover_event"]["value"] = origin
        report = compare([left], [right])
        self.assertEqual(report["matching"], 0)
        self.assertEqual(report["counts"], {"style": 1})
        diff = report["mismatches"][0]["differences"]["style"]
        for side, expected in (("stock", trace), ("candidate", origin)):
            hover = diff[side][0][0][0]["style"]["hover_event"]
            self.assertEqual(hover, {"action": "show_text", "value": expected})

        right["volume"]["hash"] = "different"
        for missing in (False, True):
            with self.subTest(missing=missing):
                if missing:
                    del style["hover_event"]
                self.assertEqual(
                    compare([left], [right])["counts"], {"style": 1, "hash": 1}
                )
