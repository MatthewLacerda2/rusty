"""Running the selected tests on the merge base, and reading what failed.

`run` is the caller's: `run(cmd, cwd) -> (returncode, combined output)`. Rust
runs through nextest in the cargo workspace that builds the test file
([`workspace_of`]): the engine's at the root, with `--features dev`, which builds
every test the default suite builds and the `dev` ones besides; a standalone
crate (`tools/lint`, its own `[workspace]`) in its own directory, as `make
test-lint` runs it. Python runs through `unittest`, from the directory `make
scripts` imports it from.
"""

from __future__ import annotations

import re
from dataclasses import dataclass, field
from pathlib import Path, PurePosixPath
from typing import Callable

Run = Callable[[list[str], Path], tuple[int, str]]

#: nextest's exit codes (`nextest-metadata`'s `NextestExitCode`).
TESTS_FAILED, NO_TESTS_RUN = 100, 4
RUST_LINE = re.compile(r"^\s*(PASS|FAIL|SIGSEGV|SIGABRT|SIGKILL|ABORT|TIMEOUT|LEAK-FAIL)\s+\[[^\]]*\]\s+(?:\(\s*\d+/\d+\)\s+)?\S+\s+(\S+)", re.M)
ERROR_AT = re.compile(r"^\s*-->\s+(\S+?):\d+:\d+")
WORKSPACE = re.compile(r"^\s*\[workspace\]", re.M)
PY_LINE = re.compile(r"^(\w+) \(([\w.]+)\)(?:\n.*?)? \.\.\. (ok|FAIL|ERROR|skipped.*|expected failure|unexpected success)$", re.M)


@dataclass
class Outcome:
    """The tests that failed and passed on the merge base, and why any failure
    counts without running (`unbuilt`: does not compile or import)."""

    failed: list[str] = field(default_factory=list)
    passed: list[str] = field(default_factory=list)
    unbuilt: list[str] = field(default_factory=list)
    error: str = ""


def rust_filter(names: list[str]) -> str:
    """A nextest filterset matching each test by its last path segment."""
    return " | ".join(f"test(/(^|::){re.escape(n)}$/)" for n in names)


def workspace_of(tree: Path, path: str) -> str:
    """The directory under `tree` of the cargo workspace that builds the Rust file
    `path`: the nearest `Cargo.toml` above it that declares a `[workspace]`
    (`""`, the engine's, when none below the root does)."""
    for parent in PurePosixPath(path).parents:
        manifest = tree / parent / "Cargo.toml"
        if str(parent) != "." and manifest.is_file() and WORKSPACE.search(manifest.read_text(errors="replace")):
            return str(parent)
    return ""


def errors_at(out: str) -> set[str]:
    """The files a build's errors point into; a warning's are left out."""
    found, warning = set(), False
    for line in out.splitlines():
        if line.startswith(("error", "warning")):
            warning = line.startswith("warning")
        elif not warning and (at := ERROR_AT.match(line)):
            found.add(at.group(1))
    return found


def rust(run: Run, tree: Path, names: list[str], test_files: list[str], workspace: str = "",
         helpers: tuple[str, ...] = (), take_back: Callable[[list[str]], None] = lambda _: None) -> Outcome:
    """Build the merge base with the test files, then run `names` there, in the
    cargo workspace at `tree / workspace` (`test_files` and `helpers` are under it).

    A `helpers` file proves nothing by not building (it holds no test), and left
    there it keeps the tests from running: `take_back` undoes it and the build is
    tried again."""
    at_dir, features = (tree / workspace, []) if workspace else (tree, ["--features", "dev"])
    prefix = f"{workspace}/" if workspace else ""
    left = set(helpers)
    while True:
        code, out = run(["cargo", "nextest", "run", "--locked", *features, "--no-run"], at_dir)
        if code == 0:
            break
        errors = {prefix + m for m in errors_at(out)}
        if at := sorted(errors & set(test_files)):
            return Outcome(unbuilt=[f"{p}: does not compile without the fix" for p in at])
        if not (back := sorted(errors & left)):
            return Outcome(error="the merge base did not build, and no error points into a test file: "
                                 "not a verdict on the tests (the build's output is above)")
        take_back(back)
        left -= set(back)
    code, out = run(["cargo", "nextest", "run", "--locked", *features, "--no-fail-fast",
                     "--status-level", "pass", "--final-status-level", "none",
                     "--no-tests", "fail", "-E", rust_filter(names)], at_dir)
    seen = RUST_LINE.findall(out)
    o = Outcome(failed=sorted({t for s, t in seen if s != "PASS"}), passed=sorted({t for s, t in seen if s == "PASS"}))
    if code == NO_TESTS_RUN:
        o.error = ("none of the selected tests ran on the merge base (an `#[ignore]`d test, a Blender one, "
                   "or a name the filter cannot reach): if it cannot run here, write `Fix proof: none: <why>`")
    elif code not in (0, TESTS_FAILED) and not o.failed:
        o.error = f"nextest exited {code} with no test failing: not a verdict on the tests (its output is above)"
    return o


def python(run: Run, top: Path, ids: list[str]) -> Outcome:
    """Run the `unittest` ids from `top`. A module that does not import is a
    failure of each id in it: the test reaches the fix's code."""
    code, out = run(["python3", "-m", "unittest", "-v", *ids], top)
    o = Outcome()
    for name, where, verdict in PY_LINE.findall(out):
        test = f"{where}.{name}" if not where.endswith(name) else where
        if verdict == "ok":
            o.passed.append(test)
        elif verdict in ("FAIL", "ERROR", "unexpected success"):
            if "_FailedTest" in where or "loader" in where:
                o.unbuilt.append(f"{name}: does not import without the fix")
            else:
                o.failed.append(test)
    if code != 0 and not (o.failed or o.unbuilt):
        o.error = f"unittest exited {code} and named no failing test: not a verdict (its output is above)"
    return o
