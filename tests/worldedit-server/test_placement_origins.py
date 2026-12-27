import tempfile
import unittest
from pathlib import Path

import placement_origins as origins
from run import script_inputs


class PlacementOrigins(unittest.TestCase):
    def test_copy_only_and_complete_selections(self):
        lines = list(origins.script())
        with tempfile.TemporaryDirectory() as tmp:
            script = Path(tmp) / "origins.txt"
            script.write_text("\n".join(lines) + "\n")
            commands = script_inputs(script)
        self.assertEqual(len(commands), len(lines) - 16)
        self.assertEqual(commands.count("//copy"), commands.count("//size -c"))
        self.assertEqual(commands.count("//pos2 36,161,33"), 8)
        for index, line in enumerate(lines):
            if line.startswith("//placement "):
                self.assertEqual(lines[index + 1 : index + 3], ["//copy", "//size -c"])
            if line.startswith("//sel "):
                secondary = lines.index("//placement min", index) - index - 2
                if line in ("//sel poly", "//sel polyextend", "//sel convex"):
                    self.assertEqual(secondary, 3)
            if line.startswith("//"):
                self.assertIn(
                    line.split()[0],
                    {
                        "//sel",
                        "//pos1",
                        "//pos2",
                        "//shift",
                        "//expand",
                        "//contract",
                        "//placement",
                        "//copy",
                        "//size",
                    },
                )

    def test_no_stale_clipboard_or_missing_origin(self):
        rows = []
        for shape, points in origins.INITIAL.items():
            for point in points:
                for command, text in (
                    ("//copy", "25 blocks affected"),
                    ("//size -c", f"Offset: {point}"),
                ):
                    rows.append(
                        {
                            "group": f"origin sequence {shape}",
                            "input": command,
                            "messages": [{"text": text}],
                        }
                    )
        origins.verify(rows)
        rows[1]["messages"][0]["text"] = "Offset: (0, 0, 0)"
        with self.assertRaisesRegex(ValueError, "Unexpected reference"):
            origins.verify(rows)
        rows[1]["messages"].clear()
        with self.assertRaisesRegex(ValueError, "Missing clipboard"):
            origins.verify(rows)
        rows[0]["messages"][0]["text"] = "0 blocks affected"
        with self.assertRaisesRegex(ValueError, "reference clipboard"):
            origins.verify(rows)
