from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
import zipfile

import shapes


class Shapes(unittest.TestCase):
    def test_key_spaces_and_distinct_cases(self):
        for count in shapes.COUNTS:
            for density in ("dense", "sparse"):
                values = shapes.keys(count, density)
                self.assertEqual(len(values), count)
                self.assertEqual(values, sorted(set(values)))
                self.assertTrue(all(1 <= key <= 16384 for key in values))
                self.assertEqual(values, shapes.keys(count, density))
            self.assertEqual(shapes.keys(count, "dense"), list(range(1, count + 1)))
        with self.assertRaisesRegex(ValueError, "Duplicate"):
            shapes.unique([1, 1])

    def test_exact_branch_coverage(self):
        from re import findall
        for count in (0, 1, 32, 33, 1024):
            keys = shapes.keys(count, "sparse")
            cases = list(zip(keys, range(count)))
            for name in ("If", "Split", "Balanced", "Switch"):
                code = shapes.emit(name, keys)
                choices = findall(r"(?:id == |case )(\d+)(?:\)|:) return (\d+);", code)
                self.assertEqual([(int(a), int(b)) for a, b in choices], cases, name)

    def test_method_sizes_are_taken_from_emitted_code(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            path = root / "rustfabric/bench"
            path.mkdir(parents=True)
            (path / "Selector0dense$If.class").write_bytes(b"fixture")
            sizes = [{"type": "Selector0dense$If"}]
            stats = ("class\tmethod\tcode\n"
                     "rustfabric/bench/Selector0dense$If\tselect\t2\n"
                     "rustfabric/bench/Selector0dense$If\tbatch\t35")
            with patch("run.output", return_value=stats):
                shapes.audit(root, sizes, root, "java")
            self.assertEqual(sizes[0]["methods"], {"select": 2, "batch": 35})
            with zipfile.ZipFile(root / "adapters.jar") as archive:
                self.assertEqual(archive.read(archive.namelist()[0]), b"fixture")


if __name__ == "__main__":
    unittest.main()
