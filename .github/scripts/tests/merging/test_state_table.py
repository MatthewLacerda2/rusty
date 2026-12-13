"""#2820: the merge tooling's state table: every pull-request state × event is a row, and the code does what it says.

Must find every combination of `world.AXES` in exactly one row of `table.txt`, and fail naming a
combination in none or in two; must find each possible row's outcome (what the quiet watch says,
whether it starts a shepherd, `stage.where`) to be what the code gives; must hold the incidents'
rows: an owed `Needs:` posted with `Verdict: queue` on a head a shepherd was started on is said
(#2796), and an answered `hold` is the shepherd's to reread under the cap (#2800).
"""

from __future__ import annotations

import unittest

from tests.merging import table, world

NAMES = [axis for axis, _ in world.AXES]


def row_for(**c) -> table.Row:
    found, _ = table.index(table.load())
    return found[tuple(c[n] for n in NAMES)]


class Table(unittest.TestCase):
    def test_every_combination_is_in_exactly_one_row(self):
        _, problems = table.index(table.load())
        self.assertFalse(problems, f"{len(problems)} problems, the first:\n" + "\n".join(problems[:20]))

    def test_every_possible_row_is_what_the_code_does(self):
        found, _ = table.index(table.load())
        wrong = []
        for combo, row in found.items():
            got = row.outcome and world.run(dict(zip(NAMES, combo)))
            if got != row.outcome:
                wrong.append(f"table.txt:{row.line}: {table.name(combo)}: the row says {' '.join(row.outcome)},"
                             f" the code gives {' '.join(got)}")
        self.assertFalse(wrong, f"{len(wrong)} combinations differ (fix the code or, if it is right, the row):\n"
                         + "\n".join(wrong[:20]))

    def test_a_missing_row_fails_naming_its_combinations(self):
        rows = table.load()
        dropped = next(r for r in rows if r.match[NAMES.index("event")] == {"rec:needs"})
        _, problems = table.index([r for r in rows if r is not dropped])
        combo = tuple(min(values) for values in dropped.match)
        self.assertIn(f"no row for {table.name(combo)}: add one", "\n".join(problems))

    def test_a_combination_in_two_rows_fails_naming_both(self):
        rows = table.load()
        _, problems = table.index(rows + rows[-1:])
        self.assertIn(f":{rows[-1].line} and :{rows[-1].line}", "\n".join(problems))

    def test_a_malformed_row_names_its_line(self):
        for text, said in (("ready - none\n", "a row is 8 axes"), ("x " * 8 + "| - - stop\n", "pr has no value x"),
                           ("ready - none - 0 no no push | - stop\n", "the outcome is 3 columns"),
                           ("ready - none - 0 no no push | impossible:\n", "says why")):
            with self.assertRaises(ValueError) as caught:
                table.parse(text)
            self.assertIn(said, str(caught.exception))
            self.assertIn("table.txt:1:", str(caught.exception))

    def test_an_owed_needs_on_a_started_head_is_said(self):  # #2796
        row = row_for(pr="ready", label="-", record="none", head="-", earlier="0", owed="no", started="yes",
                      event="rec:needs")
        self.assertEqual(row.outcome, ("owes", "-", "stop"))

    def test_an_answered_hold_is_reread_under_the_cap_and_stops_at_it(self):  # #2800
        base = dict(pr="ready", label="-", record="hold", head="past", owed="no", started="no", event="watch")
        self.assertEqual(row_for(**base, earlier="0").outcome, ("-", "start", "reread"))
        self.assertEqual(row_for(**base, earlier="2").outcome[1:], ("-", "cap"))


if __name__ == "__main__":
    unittest.main()
