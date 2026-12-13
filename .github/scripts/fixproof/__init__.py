"""`make fix-proof`: a bug fix's test must fail without the fix (#2821).

Review rounds kept finding tests that could not fail: about 7 findings in the 125
review re-briefs from 2026-11-22 to 2026-12-12, among them #2603 (an
`os.getenv` check that did nothing if the sandbox regressed) and #2694 (an
exact-arithmetic test that could not fail). A reviewer finds those by reasoning
about the test; a machine finds them by running it where the fix is not.

So, for a pull request that closes an issue labelled `bug` ([`decide`]), the
check checks out the merge base, lays only the pull request's test files over it
([`tree`]: which files are tests is [`select.kind`]), and runs only the tests
those files add or change ([`select`], [`runs`]). It passes when at least one
fails, or when a test file does not compile (or import) there: the test reaches
the fix's code. It fails when every one passes, naming them. A pull request
that changes no test, or whose tests cannot be told, fails too: the fix has no
proof. The exception is the description's `Fix proof: none: <why>`, printed.

The verdict is pure: [`verdict`] reads the outcomes and says the lines and the
exit status (0 proved or nothing owed, 1 not proved, 2 the check could not
decide: a build broken outside the test files, git failing). The command line
(`fix_proof.py`) does the I/O.
"""

from __future__ import annotations

from fixproof.runs import Outcome

NOT_PROVED = "these tests pass without the fix, so they do not prove it: make one fail on the merge base"
NO_TESTS = ("the pull request adds or changes no test this check can run (Rust `*_tests.rs`, `tests.rs` or "
            "`tests/**`; Python under `.github/scripts/tests/`; Lua under `tests/`): add one that fails "
            "without the fix, or write `Fix proof: none: <why>` on a line of the description")


def verdict(outcomes: list[Outcome], selected: int) -> tuple[int, list[str]]:
    """`(exit status, lines)` for the outcomes of the runs over `selected` tests."""
    errors = [o.error for o in outcomes if o.error]
    failed = [t for o in outcomes for t in o.failed]
    unbuilt = list(dict.fromkeys(t for o in outcomes for t in o.unbuilt))
    passed = [t for o in outcomes for t in o.passed]
    if failed or unbuilt:
        lines = ["fix-proof: proved: a test fails without the fix."]
        lines += [f"  fails on the merge base: {t}" for t in failed]
        lines += [f"  {t} (the test reaches the fix's code)" for t in unbuilt]
        return 0, lines
    if errors:
        return 2, [f"fix-proof: cannot decide: {e}" for e in errors]
    if not selected:
        return 1, [f"fix-proof: not proved: {NO_TESTS}"]
    return 1, [f"fix-proof: not proved: {NOT_PROVED}:"] + [f"  passes: {t}" for t in passed or ["(none ran)"]]
