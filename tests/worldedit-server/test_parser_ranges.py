"""Command fixtures, UTF-16 splicing and positive reference controls."""

import tempfile
import unittest
from pathlib import Path

import parser_ranges
from compare import validate_replacements
from run import script_inputs


class ParserRanges(unittest.TestCase):
    def test_completion_inputs_reach_dispatcher_without_trimming(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "commands.txt"
            path.write_text("\n".join(parser_ranges.actions()) + "\n")
            commands = script_inputs(path)[2:]
        self.assertEqual(commands[::2], commands[1::2])
        self.assertEqual(commands[::2], list(parser_ranges.probes()))
        self.assertIn("//replace  stone  ", commands)
        self.assertIn("//replace stone\td", commands)
        self.assertIn("//set '" + "x" * 511 + "🪓'", commands)

    def test_applied_matches_include_utf16_and_split_surrogates(self):
        for start, end, text, expected in [
            (6, 8, "stone", "//set stone!"),
            (7, 8, "x", "//set \ud83ex!"),
            (8, 8, "x", "//set 🪓x!"),
        ]:
            match = {"from": start, "to": end, "text": text, "applied": expected}
            row = {
                "input": "//set 🪓!",
                "replacement": {"from": 6, "to": 8},
                "suggestions": [match],
            }
            validate_replacements(row)
            for bad in [
                dict(match, applied="wrong"),
                dict(match, to=12),
                dict(match, to=-1),
                dict(match, **{"from": 5}),
            ]:
                with self.assertRaises(ValueError):
                    validate_replacements(dict(row, suggestions=[bad]))

    def test_empty_or_all_rejected_suggestions_cannot_pass_reference(self):
        rows = [
            {
                "record": "suggest",
                "input": key,
                "suggestions": [{"from": start, "to": end, "text": text}],
            }
            for key, start, end, text in [
                ('//set "sto', 6, 10, '"stone"'),
                ("//replace stone d", 16, 17, "damaged_anvil"),
            ]
        ]
        parser_ranges.verify(rows)
        with self.assertRaises(ValueError):
            parser_ranges.verify(rows[:1])
        rows[0]["suggestions"].clear()
        with self.assertRaises(ValueError):
            parser_ranges.verify(rows)
