"""Whether a change to one of the plan's own scripts changes its code, for the gate plan (`gate_plan.py`).

Those scripts decide what runs, so an edit to one runs every gate. An edit that moves only
words changes nothing they decide: both sides are parsed with `ast`, which holds no comment or
layout, and docstrings are dropped. Equal trees: the file is placed as any other script under
`.github/scripts/` is. A string anywhere else is code, and a side that is missing or does not
parse runs everything. CI asks no plan for a change to these scripts (`ci.yml`'s `planner`
filter), so it runs everything whatever the edit. Stdlib only.
"""

from __future__ import annotations

import ast
from pathlib import Path

import fuzz_gate
import gate_config

#: The plan's own code.
SCRIPTS = (".github/scripts/ci_plan.py", ".github/scripts/gate_*.py", ".github/scripts/fuzz_gate.py")
#: The nodes whose first statement, if a string, is a docstring.
DOCUMENTED = (ast.Module, ast.ClassDef, ast.FunctionDef, ast.AsyncFunctionDef)


def code(text: str) -> str:
    """`text`'s syntax tree without its docstrings, printed with no line or column."""
    tree = ast.parse(text)
    for node in ast.walk(tree):
        if isinstance(node, DOCUMENTED) and node.body:
            first = node.body[0]
            if isinstance(first, ast.Expr) and isinstance(first.value, ast.Constant) and isinstance(first.value.value, str):
                node.body = node.body[1:]
    return ast.dump(tree)


def same_code(old: str | None, new: str | None) -> bool:
    """Whether two versions of a script are the same code. A missing or unparsable one is not."""
    if old is None or new is None:
        return False
    try:
        return code(old) == code(new)
    except (SyntaxError, ValueError, RecursionError):
        return False


def changes(paths: list[str], against: str | None = None, root: Path = fuzz_gate.ROOT) -> set[str]:
    """The changed plan scripts of `paths` whose code is what it was (`gate_config.sides`)."""
    scripts = fuzz_gate.touched(paths, list(SCRIPTS))
    return {p for p in scripts if same_code(*gate_config.sides(p, against, root))}
