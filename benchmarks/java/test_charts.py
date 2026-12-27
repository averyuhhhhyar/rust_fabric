import json
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path
from tempfile import TemporaryDirectory

from charts import bounds, render, write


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

    def test_only_measured_paired_intervals_can_change_the_color(self):
        for median, limits, color in [
            (-5, None, "#65798a"), (5, None, "#65798a"),
            (-5, [-6, 0], "#65798a"), (5, [0, 6], "#65798a"),
            (-5, [-6, -4], "#236988"), (5, [4, 6], "#b55315"),
        ]:
            with self.subTest(median=median, limits=limits):
                row = result("case", "candidate")
                change = row["metrics"]["ns_op"]["change_pct"]
                change["median"] = median
                if limits is not None:
                    change["bootstrap95"] = limits
                root = ET.fromstring(render([("case", [row])]))
                self.assertEqual(root.find("{*}g/{*}rect").get("fill"), color)

    def test_large_labels_and_extreme_measurements_fit_their_columns(self):
        name = "Ｗ" * 200 + "suffix"
        row = result(name, name)
        for value in (5e-324, 9_999_999.999, 1.7976931348623157e308):
            with self.subTest(value=value):
                stat = {"median": value, "bootstrap95": [value / 2, value]}
                row["metrics"]["ns_op"] = {"value": stat, "change_pct": stat}
                row["metrics"]["bytes_op"]["value"] = stat
                root = ET.fromstring(render([(name, [row])]))
                group = root.find("{*}g")
                self.assertIn(name, group.findtext("{*}title"))
                label = group.findtext("{*}text")
                self.assertTrue(label.endswith("suffix"))
                self.assertLessEqual(18 * len(label), 240)
                self.assertIn("% [", group.findall("{*}text")[2].text)
                limit = float(root.get("viewBox").split()[2])
                right = 0
                for element in group:
                    if element.tag.endswith("title"):
                        continue
                    if element.tag.endswith("path"):
                        self.assertNotRegex(element.get("d"), "nan|inf")
                        continue
                    x = float(element.get("x"))
                    self.assertGreater(x, right)
                    if element.tag.endswith("rect"):
                        width = float(element.get("width"))
                        self.assertEqual(width, 450)
                    else:
                        self.assertEqual(element.get("lengthAdjust"), "spacingAndGlyphs")
                        width = float(element.get("textLength"))
                        self.assertGreaterEqual(width, 8 * len(element.text))
                        if x != 30:
                            self.assertNotIn("…", element.text)
                    right = x + width
                    self.assertLess(right, limit)

    def test_invalid_intervals_fail(self):
        row = result("A", "control")
        row["metrics"]["ns_op"]["value"]["median"] = float("nan")
        with self.assertRaises(ValueError):
            bounds(row)


if __name__ == "__main__":
    unittest.main()
