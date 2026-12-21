"""The table `make shader-cost` prints: what is flagged, what is only counted."""

from __future__ import annotations

import unittest

import shadercost

K = ("postfx/ssr_rays.wgsl", "fs_main")


class Compare(unittest.TestCase):
    def test_a_row_that_grew_past_ten_percent_is_flagged(self):
        _, flagged = shadercost.compare({K: (1000, 1000)}, {K: (1000, 1111)})
        self.assertEqual(len(flagged), 1)
        self.assertIn("+11%", flagged[0])

    def test_inlining_alone_flags_a_row_the_module_size_hides(self):
        _, flagged = shadercost.compare({K: (1000, 1000)}, {K: (1005, 1900)})
        self.assertEqual(len(flagged), 1)

    def test_ten_percent_exactly_and_shrinking_are_not_flagged(self):
        _, flagged = shadercost.compare({K: (1000, 1000)}, {K: (1100, 1100)})
        self.assertEqual(flagged, [])
        text, flagged = shadercost.compare({K: (1000, 1000)}, {K: (500, 400)})
        self.assertEqual(flagged, [])
        self.assertIn("-60%", text)

    def test_unchanged_rows_are_counted_not_listed(self):
        text, _ = shadercost.compare({K: (5, 5), ("a.wgsl", "x"): (1, 1)}, {K: (5, 5), ("a.wgsl", "x"): (1, 1)})
        self.assertIn("2 entry points unchanged, 0 changed", text)
        self.assertNotIn("postfx", text)

    def test_a_new_entry_point_is_flagged_and_a_gone_one_is_not(self):
        text, flagged = shadercost.compare({("old.wgsl", "x"): (9, 9)}, {K: (4, 4)})
        self.assertEqual(len(flagged), 1)
        self.assertIn("new", flagged[0])
        self.assertIn("gone", text)

    def test_the_binarys_rows_round_trip_and_junk_lines_are_skipped(self):
        rows = shadercost.parse("a.wgsl\tvs\t10\t12\nnot a row\nb.wgsl\tfs\t3\t3\n")
        self.assertEqual(rows, {("a.wgsl", "vs"): (10, 12), ("b.wgsl", "fs"): (3, 3)})
