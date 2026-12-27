import tempfile
import unittest
from pathlib import Path

import resize
from run import script_inputs


class ResizeTests(unittest.TestCase):
    def test_dedicated_input_and_terminal_height_expansion(self):
        lines = list(resize.script())
        with tempfile.TemporaryDirectory() as tmp:
            script = Path(tmp) / "resize.txt"
            script.write_text("\n".join(lines) + "\n")
            commands = script_inputs(script)
        self.assertEqual(len(commands), len(lines) - 8)
        self.assertEqual(commands.count("//expand vert"), 8)
        for index, line in enumerate(lines):
            if line == "//expand vert":
                self.assertEqual(lines[index + 1], "//size")
                self.assertTrue(
                    index + 2 == len(lines) or lines[index + 2].startswith("[")
                )
            elif line in (*resize.OPERATIONS, *resize.PARTIAL):
                self.assertEqual(tuple(lines[index + 1 : index + 3]), resize.OBSERVE)
        self.assertEqual(commands.count("//sel poly"), 4)
        self.assertEqual(commands.count("//set stone"), commands.count("//undo"))

    def test_partial_groups_start_from_identical_polygons(self):
        lines = list(resize.script())
        for index, operation in enumerate(resize.PARTIAL):
            offset = lines.index(f"[resize partial {index}]") + 1
            self.assertEqual(
                lines[offset : offset + 5],
                [
                    "//sel poly",
                    "//pos1 " + resize.POLYGON[0],
                    *("//pos2 " + point for point in resize.POLYGON[1:]),
                ],
            )
            self.assertEqual(lines[offset + 9], operation)

    def test_unchanged_or_mismatched_reference_is_not_coverage(self):
        with self.assertRaisesRegex(ValueError, "selector"):
            resize.verify([])
        rows = []
        for line in resize.script():
            if line.startswith("["):
                group = line[1:-1]
                continue
            text = "Counted: 3" if line == "//count air" else ""
            if line.startswith("//sel "):
                text = resize.SHAPES[line.split()[1]][0]
            rows.append(
                {
                    "group": group,
                    "input": line,
                    "messages": [{"text": text}],
                    "volume": {
                        "changed": 3 if line == "//set stone" else 0,
                        "hash": "initial",
                    },
                }
            )
        resize.verify(rows)
        fill = next(row for row in rows if row["input"] == "//set stone")
        for count in (0, 4):
            fill["volume"]["changed"] = count
            with self.assertRaisesRegex(ValueError, "fill"):
                resize.verify(rows)
        fill["volume"]["changed"] = 3
        undo = next(row for row in rows if row["input"] == "//undo")
        undo["volume"]["hash"] = "other"
        with self.assertRaisesRegex(ValueError, "undo"):
            resize.verify(rows)
