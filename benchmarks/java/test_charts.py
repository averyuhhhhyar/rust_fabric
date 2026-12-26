import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
import xml.etree.ElementTree as ET

from charts import bounds, write


def result(case, name):
    stats = {"median": 0.01, "bootstrap95": [0.005, 0.07]}
    return {"case": case, "variant": name, "baseline": "control", "metrics": {
        "ns_op": {"value": stats, "change_pct": {"median": 3.5}},
        "bytes_op": {"value": None},
    }}


class Charts(unittest.TestCase):
    def test_escape_and_paginate(self):
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            src = folder / "summary.json"
            src.write_text(json.dumps([result(str(i), "x<y>&z") for i in range(6)]))
            a, b = list(write(folder))
            for page in (a, b):
                root = ET.parse(page).getroot()
                self.assertEqual(root.tag, "{http://www.w3.org/2000/svg}svg")
                self.assertIn("x<y>&z", "".join(root.itertext()))
            self.assertIn("+3.50%", a.read_text())

    def test_chart_copy_preserves_archive_and_marks_paired_uncertainty(self):
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            row = result("identity", "candidate")
            row["metrics"]["ns_op"]["change_pct"]["bootstrap95"] = [-1, 5]
            (folder / "summary.json").write_text(json.dumps([row]))
            [chart] = list(write(folder, folder / "charts"))
            self.assertFalse(list(folder.glob("*.svg")))
            self.assertIn("+3.50% [-1, +5]", chart.read_text())
            self.assertNotIn("#b55315", chart.read_text())

    def test_invalid_intervals_fail(self):
        row = result("A", "control")
        row["metrics"]["ns_op"]["value"]["median"] = float("nan")
        with self.assertRaises(ValueError):
            bounds(row)


if __name__ == "__main__":
    unittest.main()
