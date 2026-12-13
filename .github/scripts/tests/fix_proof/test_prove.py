"""The whole check on a throwaway repository: a test that fails without the fix
proves it, one that passes is flagged, and the exception passes with its reason."""

from __future__ import annotations

import contextlib
import io
import unittest

import fix_proof
from fixproof import decide
from tests.fix_proof import fixtures


def proved(test: str) -> tuple[int, str]:
    keep, root, base, head = fixtures.repo(test)
    with keep, contextlib.redirect_stdout(io.StringIO()) as out:
        status = fix_proof.prove(root, 7, base, head)
    return status, out.getvalue()


class Prove(unittest.TestCase):
    def test_a_test_that_fails_without_the_fix_proves_it(self):
        status, out = proved(fixtures.PROVES)
        self.assertEqual(status, 0, out)
        self.assertIn("fails on the merge base: tests.test_calc.Add.test_adds", out)

    def test_a_test_that_passes_without_the_fix_is_flagged(self):
        status, out = proved(fixtures.PROVES_NOTHING)
        self.assertEqual(status, 1, out)
        self.assertIn("these tests pass without the fix, so they do not prove it", out)
        self.assertIn("passes: tests.test_calc.Add.test_adds", out)

    def test_a_test_that_does_not_import_without_the_fix_proves_it(self):
        status, out = proved(fixtures.PROVES.replace("from calc import add", "from calc import add, sub"))
        self.assertEqual(status, 0, out)
        self.assertIn("does not import without the fix", out)

    def test_a_fix_without_a_test_is_flagged(self):
        keep, root, base, _ = fixtures.repo(fixtures.PROVES)
        with keep, contextlib.redirect_stdout(io.StringIO()) as out:
            status = fix_proof.prove(root, 7, base, base)
        self.assertEqual(status, 1)
        self.assertIn("adds or changes no test", out.getvalue())


class Exception_(unittest.TestCase):
    def test_the_exception_line_passes_with_its_reason(self):
        rest = {"number": 7, "body": "Closes #3\n\nFix proof: none: a real-window bug no container shows\n"}
        d = decide.decide(rest, lambda n: ["bug"])
        self.assertFalse(d.prove)
        self.assertIn("Fix proof: none: a real-window bug no container shows", d.why)


if __name__ == "__main__":
    unittest.main()
