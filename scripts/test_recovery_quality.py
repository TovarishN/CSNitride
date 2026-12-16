"""Hand-checked source-mapping and preservation contracts."""
import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from recovery_quality import Edit, map_span, preservation, quality_failures  # noqa: E402


class MappingTests(unittest.TestCase):
    def test_insertion_moves_following_item_but_not_previous(self):
        edit = Edit(3, 3, "𝑥")
        self.assertEqual(map_span([0, 3], edit), [0, 3])
        self.assertEqual(map_span([3, 7], edit), [7, 11])
        self.assertIsNone(map_span([2, 6], edit))

    def test_deletion_excludes_only_overlapping_units(self):
        edit = Edit(4, 7, "")
        self.assertEqual(map_span([0, 4], edit), [0, 4])
        self.assertEqual(map_span([7, 12], edit), [4, 9])
        self.assertIsNone(map_span([3, 8], edit))

    def test_preservation_checks_structure_and_identity_not_names(self):
        before = [{"span": [0, 3], "shape": "a"}, {"span": [4, 7], "shape": "b"}, {"span": [8, 11], "shape": "b"}]
        after = [{"span": [0, 3], "shape": "wrong"}, {"span": [7, 10], "shape": "b"}, {"span": [11, 14], "shape": "b"}]
        self.assertEqual(preservation(before, after, Edit(3, 3, "xxx")), {"eligible": 3, "preserved": 2})


class GateTests(unittest.TestCase):
    def test_limit_diagnostics_count_toward_the_roslyn_cascade_gate(self):
        failures = quality_failures({"insert": {"coverage_failures":0,
            "paired_native_preserved":1,"paired_native_eligible":1,"paired_roslyn_preserved":1,"paired_roslyn_eligible":1,
            "native_diagnostics":0,"native_total_diagnostics":2,"roslyn_diagnostics":1}})
        self.assertEqual(len(failures),1)
        self.assertIn("2 diagnostics",failures[0])


if __name__ == "__main__":
    unittest.main()
