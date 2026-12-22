"""`make test`'s `dev` parts add up to the whole `dev` suite, no test twice.

`TEST_PARTS` names the parts the ready hook and `make round-gates` read, and the
`test` recipe has a line per part. nextest's `--partition count:k/n` deals the
suite out in turn, so parts `dev1` to `devN` cover it exactly once when `devK`
runs `count:K/N`, whatever its own stamp and failure note are named after.
"""

from __future__ import annotations

import re
import unittest

import gate_mirror

LINE = re.compile(r"\$\(call test_part,(dev\d+)\).*?--partition count:(\d+)/(\d+) .*?"
                  r'failed="\$\$failed, (dev\d+)".*?lap test-(dev\d+);')


def part_gaps(makefile: str) -> list[str]:
    """What keeps the `dev` parts `TEST_PARTS` lists from running the suite once."""
    listed = re.search(r"^TEST_PARTS := (.*)$", makefile, re.M)[1].split()
    parts = [p for p in listed if p.startswith("dev")]
    n = len(parts)
    runs = [m.groups() for m in map(LINE.search, makefile.splitlines()) if m]
    want = [(f"dev{k}", str(k), str(n), f"dev{k}", f"dev{k}") for k in range(1, n + 1)]
    gaps = [] if parts == [w[0] for w in want] else [f"TEST_PARTS lists {parts}; number them dev1..dev{n}"]
    return gaps + ([] if runs == want else [f"the recipe runs {runs}; write one line per part, `devK` running "
                                            f"count:K/{n}, noting and lapping devK"])


class TestParts(unittest.TestCase):
    def setUp(self):
        self.makefile = (gate_mirror.ROOT / "Makefile").read_text()

    def test_todays_parts_run_the_dev_suite_once(self):
        self.assertEqual(part_gaps(self.makefile), [])

    def test_flags_a_part_listed_without_its_run_or_running_anothers(self):
        for old, new in ((" dev8 doc", " doc"), (" dev8 doc", " dev8 dev9 doc"), ("count:5/8", "count:1/8"),
                         ("lap test-dev5;", "lap test-dev4;"), ('failed, dev5"', 'failed, dev4"')):
            with self.subTest(new=new):
                self.assertIn(old, self.makefile)
                self.assertNotEqual(part_gaps(self.makefile.replace(old, new)), [])


if __name__ == "__main__":
    unittest.main()
