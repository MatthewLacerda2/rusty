"""What a nextest run said, read from its log, and whose fault a red test is (#3130).

The lines read are nextest's own status lines (`FAIL [ 0.009s] (2/5) nxs::main
gpu_i`, and `PASS` with `--status-level pass`), seen on cargo-nextest 0.9.146. A
test is `(binary, name)`. Pure.
"""

from __future__ import annotations

import re

ANSI = re.compile(r"\x1b\[[0-9;]*m")
# A test's status line. `SLOW`, `TERMINATING` and `LEAK` (a pass) are not a failure.
STATUS = re.compile(r"^\s*(PASS|LEAK|FAIL|LEAK-FAIL|TIMEOUT|ABORT|XFAIL|SIG[A-Z]+|FLAKY[ \d/]*)\s+"
                    r"\[[ >]*[\d.]+s\]\s+(?:\([^)]*\)\s+)?(\S+)\s+(\S+)\s*$")
SUMMARY = re.compile(r"^\s*Summary\s+\[\s*([\d.]+)s\]\s+(.*\btests? run:.*?)\s*$")
ADAPTER = re.compile(r"\[gpu\] adapter: (.+?) \(")
PASSED = ("PASS", "LEAK")


def results(log: str) -> dict[tuple[str, str], bool]:
    """Every test a status line names, `True` if it passed; one failure of it is a failure."""
    found: dict[tuple[str, str], bool] = {}
    for line in ANSI.sub("", log).splitlines():
        match = STATUS.match(line)
        if match:
            status, test = match[1].strip(), (match[2], match[3])
            found[test] = found.get(test, True) and (status in PASSED or status.startswith("FLAKY"))
    return found


def failed(log: str) -> list[tuple[str, str]]:
    return sorted(test for test, passed in results(log).items() if not passed)


def summary(log: str) -> tuple[str, str] | None:
    """`(seconds, counts)` of the last `Summary` line, `None` when the run never got to one."""
    found = None
    for line in ANSI.sub("", log).splitlines():
        match = SUMMARY.match(line)
        found = (match[1], match[2]) if match else found
    return found


def adapter(log: str) -> str | None:
    """The adapter the canary printed."""
    found = ADAPTER.search(ANSI.sub("", log))
    return found[1] if found else None


def filterset(tests: list[tuple[str, str]]) -> str:
    """The nextest filter that runs `tests`. By name alone: a `binary_id()` no tree has is an error."""
    return " | ".join(f"test(={name})" for name in sorted({name for _, name in tests}))


def blame(tests, main: dict | None, alone: dict[int, dict | None]) -> list[str]:
    """One line per failed test. `main` and each of `alone` are [`results`] of a re-run of
    them there, or `None` when that re-run did not run tests (a build that failed, say)."""
    lines = []
    for test in tests:
        name = " ".join(test)
        if main is not None and main.get(test) is False:
            lines.append(f"{name}: fails on main too, so no pull request is blamed")
            continue
        culprits = [f"#{pr}" for pr, ran in alone.items() if ran is not None and ran.get(test) is False]
        unknown = ["main"] if main is None else []
        unknown += [f"#{pr}" for pr, ran in alone.items() if ran is None]
        if culprits:
            said = f"fails on {', '.join(culprits)} alone"
            said += f" (not re-run on {', '.join(unknown)})" if unknown else ""
        elif unknown:
            said = f"not blamed: it could not be re-run on {', '.join(unknown)}"
        else:
            said = "fails only together (or only some of the time): it passed on main and on each pull request alone"
        lines.append(f"{name}: {said}")
    return lines
