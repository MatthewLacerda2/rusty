"""A throwaway repository holding a Rust bug, its fix and the fix's test, and a
`cargo` that answers from the tree it is run in.

`add` subtracts on the merge base. The fake nextest fails a selected test whose
`check(add(a, b), want)` does not hold for the `add` it finds, so a run tells a
test laid over the bug from one that brought the fix along. A test whose file no
`mod` reaches does not run, as under cargo.
"""

from __future__ import annotations

import contextlib
import io
import re
import tempfile
from pathlib import Path
from unittest import mock

import fix_proof
from tests.fix_proof.fixtures import _git

LIB = "pub mod calc;\n"
BUGGY = "pub fn add(a: i32, b: i32) -> i32 {\n    a - b\n}\n"
FIXED = BUGGY.replace("a - b", "a + b")


def a_test(want: str = "5", b: str = "3") -> str:
    return f"#[test]\nfn adds() {{\n    check(add(2, {b}), {want});\n}}\n"


#: Fails on the bug, and passes on it (adding zero).
PROVES, NOTHING = a_test(), a_test("2", "0")


def repo(base: dict[str, str], head: dict[str, str]):
    """`(the directory to keep alive, the repository, merge base, head)`, over a
    crate `crates/a` whose `calc.rs` the head fixes."""
    keep = tempfile.TemporaryDirectory()
    root = Path(keep.name)
    _git(root, "init", "-q", "-b", "main")
    _git(root, "config", "user.email", "t@example.com")
    _git(root, "config", "user.name", "t")
    commits = []
    common = {"Cargo.toml": "[workspace]\n", "crates/a/src/lib.rs": LIB, "crates/a/src/calc.rs": BUGGY}
    for files in ({**common, **base}, {"crates/a/src/calc.rs": FIXED, **head}):
        for at, text in files.items():
            (root / at).parent.mkdir(parents=True, exist_ok=True)
            (root / at).write_text(text)
        _git(root, "add", "-A")
        _git(root, "commit", "-q", "-m", "c")
        commits.append(_git(root, "rev-parse", "HEAD"))
    return keep, root, *commits


def _cargo(cmd: list[str], cwd: Path) -> tuple[int, str]:
    add = 1 if "a + b" in (cwd / "crates/a/src/calc.rs").read_text() else -1
    if "--no-run" in cmd:
        #: `fixed_only()` names something the fix alone has.
        bad = [p.relative_to(cwd) for p in cwd.glob("crates/a/src/**/*.rs") if "fixed_only()" in p.read_text()]
        return (101, "".join(f"  --> {p}:1:1\n" for p in bad)) if bad and add < 0 else (0, "")
    out, code = "", 0
    for path in cwd.glob("crates/a/src/**/*.rs"):
        for a, b, want in re.findall(r"fn adds\(\) \{\n\s*check\(add\((\d), (\d)\), (\d)\)", path.read_text()):
            status = "PASS" if int(a) + add * int(b) == int(want) else "FAIL"
            code = code or (100 if status == "FAIL" else 0)
            out += f"        {status} [   0.001s] a {path.stem}::adds\n"
    return (code, out) if out else (4, "")


def proved(base: dict[str, str], head: dict[str, str]) -> tuple[int, str]:
    real = fix_proof.sh

    def sh(cmd, cwd, echo=False):
        return _cargo(cmd, Path(cwd)) if cmd[0] == "cargo" else real(cmd, cwd, echo)

    keep, root, at_base, at_head = repo(base, head)
    with keep, mock.patch.object(fix_proof, "sh", sh), contextlib.redirect_stdout(io.StringIO()) as out:
        status = fix_proof.prove(root, 7, at_base, at_head)
    return status, out.getvalue()
