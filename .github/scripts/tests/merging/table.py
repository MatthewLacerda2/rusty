"""Reading the state table (`table.txt`, #2820) and finding each combination's row.

A combination in no row, or in two, is a problem named by its values ([`index`]), so the table
is where a new state or event is decided, once, never a default that a missing row falls to.
"""

from __future__ import annotations

import itertools
from dataclasses import dataclass
from pathlib import Path

from tests.merging.world import AXES, COLUMNS

FILE = Path(__file__).with_name("table.txt")
IMPOSSIBLE = "impossible:"


@dataclass(frozen=True)
class Row:
    line: int
    match: tuple[frozenset[str], ...]  # the values it takes, one set per axis
    outcome: tuple[str, ...] | None  # one value per column; `None` for an impossible row
    why: str = ""  # an impossible row's reason


def parse(text: str) -> list[Row]:
    """The rows of `text`; a malformed one raises `ValueError` naming its line and what is wrong."""
    rows = []
    for n, raw in enumerate(text.splitlines(), 1):
        if not raw.strip() or raw.lstrip().startswith("#"):
            continue
        left, bar, right = raw.partition("|")
        fields, right = left.split(), right.strip()
        if not bar or len(fields) != len(AXES):
            raise ValueError(f"table.txt:{n}: a row is {len(AXES)} axes ({', '.join(a for a, _ in AXES)}), `|`, its outcome")
        match = tuple(frozenset(f.split(",")) for f in fields)
        for values, (axis, known) in zip(match, AXES):
            if values - set(known):
                raise ValueError(f"table.txt:{n}: {axis} has no value {', '.join(sorted(values - set(known)))}; it takes {', '.join(known)}")
        if right.startswith(IMPOSSIBLE):
            if not right[len(IMPOSSIBLE):].strip():
                raise ValueError(f"table.txt:{n}: an impossible row says why")
            rows.append(Row(n, match, None, right[len(IMPOSSIBLE):].strip()))
        elif len(right.split()) == len(COLUMNS):
            rows.append(Row(n, match, tuple(right.split())))
        else:
            raise ValueError(f"table.txt:{n}: the outcome is {len(COLUMNS)} columns ({', '.join(COLUMNS)}) or `{IMPOSSIBLE} <why>`")
    return rows


def load() -> list[Row]:
    return parse(FILE.read_text())


def name(combo: tuple[str, ...]) -> str:
    return " ".join(f"{axis}={value}" for (axis, _), value in zip(AXES, combo))


def index(rows: list[Row]) -> tuple[dict[tuple[str, ...], Row], list[str]]:
    """Each combination's row, and the problems: a combination in two rows, or in none."""
    found, problems = {}, []
    for row in rows:
        for combo in itertools.product(*row.match):
            if combo in found:
                problems.append(f"{name(combo)} is in the rows of table.txt:{found[combo].line} and :{row.line}: keep it in one")
            else:
                found[combo] = row
    for combo in itertools.product(*(values for _, values in AXES)):
        if combo not in found:
            problems.append(f"no row for {name(combo)}: add one to table.txt saying what should happen, or why it cannot")
    return found, problems
