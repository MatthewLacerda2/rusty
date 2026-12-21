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
        rows, failed = shadercost.parse("a.wgsl\tvs\t10\t12\nnot a row\nb.wgsl\tfs\t3\t3\nfailed\tc.wgsl\twhy not\n")
        self.assertEqual(rows, {("a.wgsl", "vs"): (10, 12), ("b.wgsl", "fs"): (3, 3)})
        self.assertEqual(failed, {"c.wgsl": "why not"})

    def test_a_shader_that_failed_in_the_head_is_not_gone(self):
        text, flagged = shadercost.compare({K: (9, 9)}, {}, {}, {K[0]: "no module"})
        self.assertIn("failed (head)", text)
        self.assertNotIn("gone", text)
        self.assertIn("1 failed to measure", text)
        self.assertIn("no module", text)
        self.assertEqual(flagged, [])

    def test_a_shader_that_failed_in_the_base_is_not_new(self):
        text, flagged = shadercost.compare({}, {K: (9, 9)}, {K[0]: "no module"}, {})
        self.assertIn("failed (base)", text)
        self.assertNotIn("new", text)
        self.assertEqual(flagged, [])

    def test_a_failure_with_no_rows_on_either_side_still_has_a_line(self):
        text, _ = shadercost.compare({}, {}, {}, {"x.wgsl": "broken"})
        self.assertIn("| x.wgsl |", text)
        self.assertIn("failed (head)", text)


class AssembledShaders(unittest.TestCase):
    A = ("postfx/composite (assembled)", "fs_composite")

    def test_a_skipped_shader_is_listed_counted_and_never_flagged(self):
        text, flagged = shadercost.compare({self.A: (10, 10)}, {self.A: (90, 90)},
                                           skip=frozenset(shadercost.ASSEMBLED))
        self.assertEqual(flagged, [])
        self.assertIn("not compared (assembled by the head's code)", text)
        self.assertIn("1 not compared", text)
        self.assertIn("0 changed", text)

    def test_an_assembled_shader_unchanged_is_counted_unchanged_when_not_skipped(self):
        text, _ = shadercost.compare({self.A: (10, 10)}, {self.A: (10, 10)})
        self.assertIn("1 entry points unchanged", text)
        self.assertNotIn("not compared", text)


class SkippedAndFailed(unittest.TestCase):
    A = ("postfx/composite (assembled)", "fs_main")

    def test_a_skipped_shader_that_failed_to_compose_is_a_failure(self):
        text, flagged = shadercost.compare({self.A: (10, 10)}, {}, None, {self.A[0]: "boom"}, {self.A[0]})
        self.assertIn("failed (head)", text)
        self.assertNotIn("not compared (", text.split("Failed to measure")[0].split("|---")[1])
        self.assertIn("1 failed to measure", text)
        self.assertEqual(flagged, [])

    def test_a_skipped_shader_that_measured_is_not_compared(self):
        text, _ = shadercost.compare({self.A: (10, 10)}, {self.A: (20, 20)}, None, None, {self.A[0]})
        self.assertIn("not compared", text)
